//! Files git does not track that an operation would write over. Git itself
//! only looks out for those that are not ignored, and an ignored `.env` is
//! often the only copy there is.

use anyhow::Result;

use super::{checked_output, git_command, run, run_combined};

/// Refuse when moving the checkout to `sha` would write over such a file.
pub(super) fn refuse_going_to(sha: &str) -> Result<()> {
    refuse(in_the_way(sha, |_| true)?)
}

/// Refuse when rebasing onto `upstream` would. A rebase goes there first,
/// unless it has nothing to do.
pub(super) fn refuse_rebasing_onto(upstream: &str) -> Result<()> {
    if run(&["merge-base", "--is-ancestor", upstream, "HEAD"]).is_ok() {
        return Ok(());
    }
    refuse_going_to(upstream)
}

/// The same as [`refuse_going_to`] for a move that is meant to throw away whatever git lists as
/// untracked: only an ignored file, which it never listed, is in the way.
pub(super) fn refuse_discarding_to(sha: &str) -> Result<()> {
    refuse(in_the_way(sha, |path| {
        // Asked of what is in it, for a folder that is itself not ignored.
        run(&[
            "--literal-pathspecs",
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "-z",
            "--",
            path,
        ])
        .is_ok_and(|out| !out.stdout.is_empty())
    })?)
}

/// Refuse when putting the change `sha` made on top of HEAD would.
pub(super) fn refuse_cherry_picking(sha: &str) -> Result<()> {
    match super::full_sha(&format!("{sha}^")) {
        Ok(parent) => refuse_result_of(&[&format!("--merge-base={parent}"), "HEAD", sha]),
        // The first commit brings in everything it has.
        Err(_) => refuse_going_to(sha),
    }
}

/// Refuse when taking the change `sha` made back out of HEAD would.
pub(super) fn refuse_reverting(sha: &str) -> Result<()> {
    match super::full_sha(&format!("{sha}^")) {
        Ok(parent) => refuse_result_of(&[&format!("--merge-base={sha}"), "HEAD", &parent]),
        // Without the first commit's change there is only less.
        Err(_) => Ok(()),
    }
}

/// Merge `reference` into what is checked out, unless that would.
pub(super) fn merge(flags: &[&str], reference: &str) -> Result<String> {
    refuse_merging(reference)?;
    let mut args = vec!["merge"];
    args.extend_from_slice(flags);
    args.push(reference);
    run_combined(&args)
}

/// Refuse when merging `reference` would.
pub(super) fn refuse_merging(reference: &str) -> Result<()> {
    if super::full_sha("HEAD").is_err() {
        return refuse_going_to(reference);
    }
    if run(&["merge-base", "HEAD", reference]).is_err() {
        // Nothing in common: git turns the merge down, and says why.
        return Ok(());
    }
    refuse_result_of(&["HEAD", reference])
}

/// Refuse when a merge that comes out as `git merge-tree` says would. Asking
/// for the result takes in what only it shows: a file the other side changed
/// that is no longer tracked here, or one that follows a renamed folder.
fn refuse_result_of(merge: &[&str]) -> Result<()> {
    let mut args = vec!["merge-tree", "--write-tree", "--name-only", "--no-messages"];
    args.extend_from_slice(merge);
    let out = git_command(&args).output()?;
    // One is a result with conflicts in it.
    let out = if out.status.code() == Some(1) {
        out
    } else {
        checked_output(out, "git merge-tree")?
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let tree = text.lines().next().unwrap_or_default().trim();
    refuse_going_to(tree)
}

fn refuse(found: Option<String>) -> Result<()> {
    if let Some(path) = found {
        anyhow::bail!("{path} is not tracked now and would be overwritten; move it away first");
    }
    Ok(())
}

/// The first file git does not track that `target` has something else for.
fn in_the_way(target: &str, counts: impl Fn(&str) -> bool) -> Result<Option<String>> {
    let root = super::repo_root()?;
    let root = std::path::Path::new(&root);
    let here = match super::full_sha("HEAD") {
        Ok(head) => head,
        Err(_) => {
            let empty = super::run_with_input(&["hash-object", "-t", "tree", "--stdin"], "")?;
            String::from_utf8_lossy(&empty.stdout).trim().to_string()
        }
    };
    let out = run(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=A",
        "-z",
        &here,
        target,
        "--",
    ])?;
    for path in out.stdout.split(|byte| *byte == 0) {
        let path = String::from_utf8_lossy(path);
        // The file itself, or one standing where a folder on the way to it goes.
        let taken = std::path::Path::new(&*path)
            .ancestors()
            .filter(|at| !at.as_os_str().is_empty())
            .find(|at| {
                std::fs::symlink_metadata(root.join(at))
                    .is_ok_and(|found| at.as_os_str() == &*path || !found.is_dir())
            });
        let Some(taken) = taken.and_then(|at| at.to_str()) else {
            continue;
        };
        if !is_tracked_only(root, taken)? && !is_the_same(root, taken, target)? && counts(taken) {
            return Ok(Some(taken.to_string()));
        }
    }
    Ok(None)
}

/// Whether git has all of what is at `path`, which it then looks after itself.
/// Asked whatever the case of the name: the disk may take `env` and `Env` for
/// one file where git's own ignore rules and index do not.
fn is_tracked_only(root: &std::path::Path, path: &str) -> Result<bool> {
    let pathspec = format!(":(top,literal,icase){path}");
    let is_folder = std::fs::symlink_metadata(root.join(path))?.is_dir();
    let which = if is_folder { "--others" } else { "--cached" };
    let out = run(&["ls-files", which, "-z", "--", &pathspec])?;
    if is_folder {
        return Ok(out.stdout.is_empty());
    }
    // The pathspec takes in what is tracked below a folder of that name too,
    // which says nothing about a file standing where the folder was.
    let depth = |path: &[u8]| path.iter().filter(|byte| **byte == b'/').count();
    Ok(out
        .stdout
        .split(|byte| *byte == 0)
        .any(|entry| !entry.is_empty() && depth(entry) == depth(path.as_bytes())))
}

/// Whether what is at `path` already is what `sha` has there, so that nothing
/// is lost by putting it there.
fn is_the_same(root: &std::path::Path, path: &str, sha: &str) -> Result<bool> {
    let out = run(&["ls-tree", "--full-tree", sha, "--", path])?;
    let entry = String::from_utf8_lossy(&out.stdout);
    let mut fields = entry.split_whitespace();
    let (Some(mode), Some(_), Some(object)) = (fields.next(), fields.next(), fields.next()) else {
        return Ok(false);
    };
    is_object(root, path, mode, object)
}

/// Whether what is at `path` is the file, link or submodule git calls `object`.
pub(super) fn is_object(
    root: &std::path::Path,
    path: &str,
    mode: &str,
    object: &str,
) -> Result<bool> {
    let file = root.join(path);
    let found = std::fs::symlink_metadata(&file)?;
    let hash = match mode {
        // Git leaves a submodule's folder alone.
        "160000" => return Ok(found.is_dir()),
        "120000" if found.is_symlink() => {
            let target = std::fs::read_link(&file)?;
            super::run_with_input(&["hash-object", "--stdin"], &target.to_string_lossy())?
        }
        _ if found.is_file() => run(&["hash-object", "--", &file.to_string_lossy()])?,
        _ => return Ok(false),
    };
    Ok(String::from_utf8_lossy(&hash.stdout).trim() == object)
}
