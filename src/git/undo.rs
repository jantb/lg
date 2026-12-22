//! Going back to where the branch was before a commit, an amend, a merge, a
//! reset or a rewrite, by the log git keeps of every place it has been.

use anyhow::Result;

use super::{checked_output, git_command, head_branch, run};

/// How many steps back are offered.
const STEPS: &str = "100";

/// Somewhere the branch has been.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoPoint {
    pub sha: String,
    pub subject: String,
    /// What going back here undoes first: the step that led away from it.
    pub undoes: String,
    /// How long ago that step was, as git words it.
    pub age: String,
}

/// Where the checked-out branch has been, latest first, and where it is now.
pub fn undo_points() -> Result<(String, Vec<UndoPoint>)> {
    let head = super::full_sha("HEAD")?;
    // The branch's own log rather than HEAD's: switching branches is no step
    // of either branch, and going back over it would move the wrong one.
    let reference = head_branch()
        .ok()
        .filter(|name| !name.is_empty() && name != "HEAD")
        .map_or_else(|| "HEAD".to_string(), |name| format!("refs/heads/{name}"));
    let out = run(&[
        "reflog",
        "show",
        "--date=relative",
        "--format=%H%x1f%gd%x1f%gs%x1f%s",
        "-n",
        STEPS,
        &reference,
        "--",
    ])?;
    Ok((
        head.clone(),
        points(&head, &String::from_utf8_lossy(&out.stdout)),
    ))
}

fn points(head: &str, reflog: &str) -> Vec<UndoPoint> {
    let steps: Vec<Vec<&str>> = reflog
        .lines()
        .map(|line| line.splitn(4, '\x1f').collect::<Vec<_>>())
        .filter(|fields| fields.len() == 4)
        .collect();
    let mut points: Vec<UndoPoint> = Vec::new();
    for pair in steps.windows(2) {
        let (after, before) = (&pair[0], &pair[1]);
        let last = points.last().map_or(head, |point| point.sha.as_str());
        if before[0] == last {
            continue;
        }
        points.push(UndoPoint {
            sha: before[0].to_string(),
            subject: before[3].to_string(),
            undoes: after[2].to_string(),
            age: after[1]
                .split_once("@{")
                .and_then(|(_, age)| age.strip_suffix('}'))
                .unwrap_or_default()
                .to_string(),
        });
    }
    points
}

/// What becomes of the files when the branch goes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoFiles {
    /// They go back too. Edits that are not committed stay, and git refuses
    /// when one is in a file that has to change.
    GoBack,
    /// They stay as they are, and what they differ by is staged.
    Stay,
}

/// Move the branch from `head` back to `sha`.
pub fn go_back(head: &str, sha: &str, files: UndoFiles) -> Result<String> {
    super::flow::ensure_no_conflict_in_progress()?;
    if super::full_sha("HEAD")? != head {
        anyhow::bail!("the branch has moved since the list was read; look again and retry");
    }
    if files == UndoFiles::GoBack && super::has_staged_changes()? {
        anyhow::bail!(
            "commit or unstage what is staged first, or use s in the undo list, which keeps it"
        );
    }
    match files {
        UndoFiles::GoBack => reset_keeping_edits(sha, "undo").map_err(|err| {
            anyhow::anyhow!(
                "an uncommitted edit is in the way; s in the undo list goes back without touching files: {err:#}"
            )
        })?,
        UndoFiles::Stay => reset("--soft", sha, "undo")?,
    }
    Ok(format!("back at {}", sha.get(..7).unwrap_or(sha)))
}

/// Move the branch and the files to `sha`, keeping uncommitted edits; git
/// refuses, with nothing changed, when it cannot. What is staged does not
/// survive it, so callers refuse that first.
pub(super) fn reset_keeping_edits(sha: &str, what: &str) -> Result<()> {
    if let Some(path) = untracked_in_the_way(sha)? {
        anyhow::bail!("{path} is not tracked now and would be overwritten; move it away first");
    }
    let announced = announced_files()?;
    reset("--keep", sha, what)?;
    announce_again(&announced)
}

/// The files `git add -N` has told git to expect, which a reset forgets.
fn announced_files() -> Result<Vec<String>> {
    let out = run(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=A",
        "-z",
    ])?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_terminator('\0')
        .map(|path| format!(":(top,literal){path}"))
        .collect())
}

fn announce_again(pathspecs: &[String]) -> Result<()> {
    if pathspecs.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "--intent-to-add", "--force", "--"];
    args.extend(pathspecs.iter().map(String::as_str));
    run(&args)?;
    Ok(())
}

/// A file git does not track that going to `sha` would write over. Git itself
/// only looks out for those that are not ignored.
fn untracked_in_the_way(sha: &str) -> Result<Option<String>> {
    let root = super::repo_root()?;
    let root = std::path::Path::new(&root);
    let out = run(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=A",
        "-z",
        "HEAD",
        sha,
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

fn reset(mode: &str, sha: &str, what: &str) -> Result<()> {
    let out = git_command(&["reset", mode, sha])
        .env("GIT_REFLOG_ACTION", format!("lg: {what}"))
        .output()?;
    checked_output(out, "git reset")?;
    Ok(())
}
