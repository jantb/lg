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
    super::overwrite::refuse_going_to(sha)?;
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

fn reset(mode: &str, sha: &str, what: &str) -> Result<()> {
    let out = git_command(&["reset", mode, sha])
        .env("GIT_REFLOG_ACTION", format!("lg: {what}"))
        .output()?;
    checked_output(out, "git reset")?;
    Ok(())
}
