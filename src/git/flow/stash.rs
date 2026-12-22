//! The stash lg takes on the way into a flow, and puts back on the way out.

use anyhow::Result;
use std::path::PathBuf;

use super::super::{head_branch, run};
use super::*;

/// What lg calls the stashes it takes on the way into a flow. A flow that
/// fails puts its own stash back and a conflict says where it is, so the
/// message has to still be recognisable long after it was written.
pub(super) const AUTO_STASH_MERGE_MAIN: &str = "lg flow: auto-stash before merging main";

pub(super) const AUTO_STASH_RELEASE: &str = "lg flow: auto-stash before release";

pub(super) const AUTO_STASH_NEW_BRANCH: &str = "lg flow: auto-stash before branch creation";

pub(super) fn stash_before_branch_change(target: &str, message: &str) -> Result<AutoStash> {
    if head_branch().is_ok_and(|current| current == target) {
        return Ok(AutoStash::default());
    }
    AutoStash::take(message)
}

/// Undo the auto-stash a failed flow took, and say in the error what became
/// of it. Leaving it stashed empties the checkout the user was working in and
/// nothing on screen says why, which is how a flow that stopped half-way looks
/// like lost work.
///
/// A conflicted merge is the one case the stash cannot come back on top of, so
/// that error carries where the work is instead; the conflict modal is showing
/// the whole message by then.
pub(super) fn restore_auto_stash_after_failure(
    err: anyhow::Error,
    stash: &AutoStash,
    message: &str,
    branch: &str,
) -> anyhow::Error {
    // The flow may have popped it already and failed on a later step.
    if !stash.is_still_stashed() {
        return err;
    }
    if merge_or_rebase_in_progress() {
        stash.leave_for_conflict();
        return anyhow::anyhow!(
            "{err:#}\nyour uncommitted changes are stashed as \"{message}\"; finishing with v brings them back, and after an abort git stash pop does"
        );
    }
    // The flow may have stopped on another branch, and the stash belongs to
    // the one it started on.
    if head_branch().map(|head| head != branch).unwrap_or(true)
        && let Err(back) = run(&["checkout", "--no-overwrite-ignore", branch])
    {
        return anyhow::anyhow!(
            "your uncommitted changes are stashed as \"{message}\" and {branch} could not be checked out again: {back:#}\n{err:#}"
        );
    }
    match stash.pop() {
        Ok(()) => anyhow::anyhow!("{err:#}\nrestored your uncommitted changes"),
        Err(pop) => anyhow::anyhow!(
            "your uncommitted changes are stashed as \"{message}\" and could not be restored: {pop:#}\n{err:#}"
        ),
    }
}

/// Where a stopped flow notes its stash, in the checkout's own git directory:
/// the stash commit and the operation it waits for. The conflict can
/// outlive this run of lg, and other stashes of lg's may be lying around.
const CONFLICT_STASH_FILE: &str = "lg-conflict-stash";

fn conflict_stash_file() -> Option<PathBuf> {
    let out = run(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        CONFLICT_STASH_FILE,
    ])
    .ok()?;
    Some(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// Note that the stash with commit `stash` belongs to the conflict the
/// checkout is stopped on now, for finishing that conflict to bring it back.
pub(crate) fn remember_stash_for_conflict(stash: &str) {
    if let (Some(file), Some(on)) = (conflict_stash_file(), operation_in_progress()) {
        // Without the note the stash is still in the list, as the error says.
        let _ = std::fs::write(file, format!("{stash} {on}\n"));
    }
}

/// The stash taken by the flow that ran into the conflict now being settled.
/// One noted for another conflict, given up on since, is not it.
pub(super) fn stash_of_this_conflict() -> Option<String> {
    let note = std::fs::read_to_string(conflict_stash_file()?).ok()?;
    let (stash, on) = note.trim().split_once(' ')?;
    // Nothing in progress is a resolution committed by hand.
    let is_this_one = operation_in_progress().is_none_or(|now| now == on);
    is_this_one.then(|| stash.to_string())
}

pub(super) fn restore_stash_of_conflict(stash: &str) -> String {
    forget_stash_of_conflict();
    if let Some(branch) = stashed_on(stash)
        && head_branch().ok().as_ref() != Some(&branch)
    {
        return format!(
            "your uncommitted changes were made on {branch} and are still in the stash; check it out and pop them there"
        );
    }
    match crate::git::stash_pop(stash) {
        Ok(done) => format!("restored your uncommitted changes ({done})"),
        Err(err) => format!("could not restore your uncommitted changes: {err:#}"),
    }
}

/// The note is about a conflict that is over, however it ended.
pub(super) fn forget_stash_of_conflict() {
    if let Some(file) = conflict_stash_file() {
        let _ = std::fs::remove_file(file);
    }
}

/// The branch a stash was made on, which git writes into its message.
fn stashed_on(stash: &str) -> Option<String> {
    let out = run(&["log", "-1", "--format=%s", stash]).ok()?;
    let subject = String::from_utf8_lossy(&out.stdout);
    let (branch, _) = subject.strip_prefix("On ")?.split_once(": ")?;
    (branch != "(no branch)").then(|| branch.to_string())
}
