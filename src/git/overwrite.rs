//! Files git does not track that an operation would write over. Git itself
//! only looks out for those that are not ignored, and an ignored `.env` is
//! often the only copy there is.

use anyhow::Result;

use super::{run, run_combined};

/// Refuse when moving the checkout to `sha` would write over such a file.
pub(super) fn refuse_going_to(sha: &str) -> Result<()> {
    refuse(&["HEAD", sha], sha)
}

/// Refuse when replaying the change from `before` to `after` would.
pub(super) fn refuse_replaying(before: &str, after: &str) -> Result<()> {
    refuse(&[before, after], after)
}

/// Merge `reference` into what is checked out, unless that would.
pub(super) fn merge(flags: &[&str], reference: &str) -> Result<String> {
    refuse_merging(reference)?;
    let mut args = vec!["merge"];
    args.extend_from_slice(flags);
    args.push(reference);
    run_combined(&args)
}

/// Refuse when merging `reference` would. What both sides had where they
/// parted is not brought in, whatever has become of it here since.
pub(super) fn refuse_merging(reference: &str) -> Result<()> {
    let Ok(base) = run(&["merge-base", "HEAD", reference]) else {
        return Ok(());
    };
    let base = String::from_utf8_lossy(&base.stdout).trim().to_string();
    refuse(&[&base, reference], reference)
}

fn refuse(range: &[&str; 2], sha: &str) -> Result<()> {
    if let Some(path) = in_the_way(range, sha)? {
        anyhow::bail!("{path} is not tracked now and would be overwritten; move it away first");
    }
    Ok(())
}

fn in_the_way(range: &[&str; 2], sha: &str) -> Result<Option<String>> {
    let root = super::repo_root()?;
    let root = std::path::Path::new(&root);
    let out = run(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=A",
        "-z",
        range[0],
        range[1],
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
        if !is_tracked_only(root, taken)? && !is_the_same(root, taken, sha)? {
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
