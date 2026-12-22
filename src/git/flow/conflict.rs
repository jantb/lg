//! A flow that stopped on a conflict: what is unresolved, and how to get out.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use super::super::{head_branch, parse_porcelain_xy, run, run_combined, run_in_dir, stage};
use super::*;

mod hunks;

pub use hunks::{ConflictHunk, ConflictedFile, FilePart, holds_conflict_marker, marker_line};

pub fn conflicted_files() -> Result<Vec<String>> {
    let out = run(&["status", "-z", "--porcelain=v1"])?;
    Ok(parse_porcelain_xy(&out.stdout)
        .into_iter()
        .filter(|entry| {
            matches!(
                (entry.x, entry.y),
                ('D', 'D')
                    | ('A', 'U')
                    | ('U', 'D')
                    | ('U', 'A')
                    | ('D', 'U')
                    | ('A', 'A')
                    | ('U', 'U')
            )
        })
        .map(|entry| entry.path)
        .collect())
}

/// The commit one side of a conflict last touched a file in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictSideCommit {
    pub hash: String,
    pub author: String,
    /// Committer date, ISO 8601, so two sides can be put in order.
    pub date: String,
    pub subject: String,
}

impl ConflictSideCommit {
    /// One line a reader or a model can take in at a glance.
    pub fn describe(&self) -> String {
        format!(
            "{} ({}, {}): {}",
            self.hash, self.author, self.date, self.subject
        )
    }
}

/// Where each side of a conflicted file came from: the last commit on each head
/// that touched it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictSides {
    pub ours: Option<ConflictSideCommit>,
    pub theirs: Option<ConflictSideCommit>,
}

/// The head of the other side, for the operation in progress. Git leaves
/// `REBASE_HEAD` lying around when a rebase is over, so it only counts during
/// one; and a rebase picks commits, so it is asked about before a cherry-pick.
fn their_head() -> Option<&'static str> {
    if rebase_dir().is_some() {
        return Some("REBASE_HEAD");
    }
    ["CHERRY_PICK_HEAD", "MERGE_HEAD", "REVERT_HEAD"]
        .into_iter()
        .find(|head| git_path_exists(head).unwrap_or(false))
}

fn rebase_dir() -> Option<&'static str> {
    ["rebase-merge", "rebase-apply"]
        .into_iter()
        .find(|dir| git_path_exists(dir).unwrap_or(false))
}

/// What tells the operation in progress from any other: the commit it brings
/// in, or for a rebase, which stops on one commit after another, the commit
/// the branch was at when it began.
pub(super) fn operation_in_progress() -> Option<String> {
    if let Some(dir) = rebase_dir() {
        let file = git_path(&format!("{dir}/orig-head")).ok()?;
        return Some(std::fs::read_to_string(file).ok()?.trim().to_string());
    }
    crate::git::full_sha(their_head()?).ok()
}

/// Look up which commit each side of a conflict brought `path` from.
///
/// Both sides of a hunk are often the same kind of change — a version, a tag,
/// a generated value — and the text alone cannot say which one to keep. The
/// commits can: who made them, when, and what they said they were doing. This
/// is read from `root` rather than the process working directory because the
/// resolver runs on its own thread against a repository it was handed.
pub fn conflict_sides(root: &Path, path: &str) -> ConflictSides {
    let theirs = crate::git::with_repo(root, their_head)
        .and_then(|head| last_commit_touching(root, head, path));
    ConflictSides {
        ours: last_commit_touching(root, "HEAD", path),
        theirs,
    }
}

fn last_commit_touching(root: &Path, head: &str, path: &str) -> Option<ConflictSideCommit> {
    let out = run_in_dir(
        root,
        &[
            "log",
            "-1",
            "--format=%h%x1f%an%x1f%cI%x1f%s",
            head,
            "--",
            path,
        ],
    )
    .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut fields = text.trim_end_matches('\n').split('\x1f');
    let commit = ConflictSideCommit {
        hash: fields.next()?.to_string(),
        author: fields.next()?.to_string(),
        date: fields.next()?.to_string(),
        subject: fields.next()?.to_string(),
    };
    (!commit.hash.is_empty()).then_some(commit)
}

pub fn stage_resolved_conflicts() -> Result<Vec<String>> {
    // git reports conflicted paths relative to the repository, and lg never
    // changes the process working directory — so reading them relative to it
    // finds nothing, and a file full of markers would read as resolved.
    let root = crate::git::repo_root().unwrap_or_default();
    let root = Path::new(&root);
    let mut staged = Vec::new();
    for path in conflicted_files()? {
        if holds_a_conflict(&root.join(&path))? || awaits_a_side(root, &path)? {
            continue;
        }
        stage(&path)?;
        staged.push(path);
    }
    Ok(staged)
}

/// A side of a conflict, as git names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSide {
    Ours,
    Theirs,
}

/// What each side has at a conflicted path, as (mode, object); `None` for a
/// side that has no such file.
struct Sides {
    ours: Option<(String, String)>,
    theirs: Option<(String, String)>,
}

impl Sides {
    fn read(root: &Path, path: &str) -> Result<Self> {
        let args = ["--literal-pathspecs", "ls-files", "-u", "-z", "--", path];
        let out = run_in_dir(root, &args)?;
        let mut sides = Self {
            ours: None,
            theirs: None,
        };
        for entry in String::from_utf8_lossy(&out.stdout).split_terminator('\0') {
            let mut fields = entry.split_whitespace();
            let (Some(mode), Some(object), Some(stage)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let side = Some((mode.to_string(), object.to_string()));
            match stage {
                "2" => sides.ours = side,
                "3" => sides.theirs = side,
                _ => {}
            }
        }
        Ok(sides)
    }

    fn present(&self) -> impl Iterator<Item = &(String, String)> {
        self.ours.iter().chain(&self.theirs)
    }

    /// Whether the conflict is over the file as a whole, so that git had
    /// nowhere to write markers: a side deleted it, or it is binary or a link.
    fn is_all_or_nothing(&self, root: &Path, path: &str) -> Result<bool> {
        let file = root.join(path);
        if self
            .present()
            .any(|(mode, _)| mode == "120000" || mode == SUBMODULE)
            || std::fs::read(&file).is_ok_and(|bytes| bytes.contains(&0))
            || is_never_merged(root, path)?
        {
            return Ok(true);
        }
        if self.ours.is_some() && self.theirs.is_some() {
            return Ok(false);
        }
        // Renamed apart by both sides, a file can be missing a side and have
        // been merged all the same. Markers in a text one side committed just
        // so are part of the text.
        Ok(!holds_a_conflict(&file)? || self.is_as_committed(root, path))
    }

    /// Whether the only side there is has the file as its own commit has it.
    fn is_as_committed(&self, root: &Path, path: &str) -> bool {
        let (head, side) = match (&self.ours, &self.theirs) {
            (Some(ours), None) => (Some("HEAD"), ours),
            (None, Some(theirs)) => (crate::git::with_repo(root, their_head), theirs),
            _ => return false,
        };
        head.and_then(|head| {
            run_in_dir(
                root,
                &["rev-parse", "-q", "--verify", &format!("{head}:{path}")],
            )
            .ok()
        })
        .is_some_and(|out| String::from_utf8_lossy(&out.stdout).trim() == side.1)
    }
}

/// The mode git gives a submodule.
const SUBMODULE: &str = "160000";

/// Whether the attributes keep git from merging inside the file, as a lock
/// file marked `-merge` or `binary` has them.
fn is_never_merged(root: &Path, path: &str) -> Result<bool> {
    let out = run_in_dir(root, &["check-attr", "-z", "merge", "--", path])?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(matches!(
        text.split_terminator('\0').nth(2),
        Some("unset" | "binary")
    ))
}

/// The commit checked out in the submodule at `dir`. `None` when there is no
/// checkout, where git would answer for the repository around it.
fn submodule_head(dir: &Path) -> Option<String> {
    if !dir.join(".git").exists() {
        return None;
    }
    let out = run_in_dir(dir, &["rev-parse", "HEAD"]).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Whether `path` is still just as git left it, in a conflict git cannot mark
/// in the file. Nothing there says that a side was ever chosen.
fn awaits_a_side(root: &Path, path: &str) -> Result<bool> {
    let file = root.join(path);
    if std::fs::symlink_metadata(&file).is_err() {
        return Ok(false);
    }
    let sides = Sides::read(root, path)?;
    if !sides.is_all_or_nothing(root, path)? {
        return Ok(false);
    }
    // Git leaves our side, or the only one there is.
    let Some((mode, object)) = sides.present().next() else {
        return Ok(false);
    };
    if mode == SUBMODULE {
        return Ok(submodule_head(&file).is_none_or(|head| head == *object));
    }
    crate::git::overwrite::is_object(root, path, mode, object)
}

/// Settle a conflict over a whole file by taking one side of it, its deletion
/// included.
pub fn take_conflict_side(path: &str, side: ConflictSide) -> Result<String> {
    let root = crate::git::repo_root()?;
    let root = Path::new(&root);
    let file = root.join(path);
    let sides = Sides::read(root, path)?;
    if sides.present().next().is_none() {
        anyhow::bail!("{path} is already settled; v continues");
    }
    if !sides.is_all_or_nothing(root, path)? {
        anyhow::bail!("{path} has conflicts inside it; settle those, or press o to open it");
    }
    let (chosen, flag, name) = match side {
        ConflictSide::Ours => (&sides.ours, "--ours", "ours"),
        ConflictSide::Theirs => (&sides.theirs, "--theirs", "theirs"),
    };
    let Some((mode, object)) = chosen else {
        run_in_dir(root, &["--literal-pathspecs", "rm", "-f", "-q", "--", path])?;
        return Ok(format!("took {name}: {path} is deleted"));
    };
    if mode == SUBMODULE {
        take_submodule(root, path, object)?;
        return Ok(format!("took {name}: {path} is kept"));
    }
    // With the other side deleted, what is on disk is this one, and any edits
    // made to it since are meant to stay.
    let only_side = sides.present().count() == 1;
    if !only_side || std::fs::symlink_metadata(&file).is_err() {
        run_in_dir(root, &["--literal-pathspecs", "checkout", flag, "--", path])?;
    }
    run_in_dir(root, &["--literal-pathspecs", "add", "--", path])?;
    Ok(format!("took {name}: {path} is kept"))
}

/// Settle a submodule on `commit`, checked out there too: what is checked out
/// is what the next `git add` would record.
fn take_submodule(root: &Path, path: &str, commit: &str) -> Result<()> {
    let dir = root.join(path);
    if submodule_head(&dir).is_some_and(|head| head != commit) {
        run_in_dir(&dir, &["checkout", "--detach", "-q", commit])
            .with_context(|| format!("{path} cannot be moved to {commit}; fetch it there first"))?;
    }
    let entry = format!("{SUBMODULE},{commit},{path}");
    run_in_dir(root, &["update-index", "--add", "--cacheinfo", &entry])?;
    Ok(())
}

/// Whether what is at `path` is a file with a conflict still in it. A link, a
/// submodule or a file that is gone has nowhere for git to write one.
fn holds_a_conflict(path: &Path) -> Result<bool> {
    if !std::fs::symlink_metadata(path).is_ok_and(|found| found.is_file()) {
        return Ok(false);
    }
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(has_conflict_markers(&String::from_utf8_lossy(&bytes)))
}

/// Whether the file still holds a conflict git wrote into it.
///
/// A start marker and an end marker together are what a conflict looks like;
/// either alone is somebody's document. Matching on `=======` anywhere in the
/// text — as this once did — leaves a resolved file that happens to contain a
/// row of equals signs permanently unresolvable, with no way to finish the flow
/// but to edit content lg has no business touching.
fn has_conflict_markers(text: &str) -> bool {
    let mut opened = Vec::new();
    for line in text.lines() {
        if let Some(width) = marker_width(line, '<') {
            opened.push(width);
        } else if marker_width(line, '>').is_some_and(|width| opened.contains(&width)) {
            return true;
        }
    }
    false
}

/// How wide a marker `line` is. Git widens them for a conflict within a
/// conflict; those always name their side, which a rule across a page of text
/// does not.
fn marker_width(line: &str, marker: char) -> Option<usize> {
    if is_marker(line, marker) {
        return Some(CONFLICT_MARKER_WIDTH);
    }
    let rest = line.trim_start_matches(marker);
    let width = line.len() - rest.len();
    let named = rest
        .strip_prefix(' ')
        .is_some_and(|label| !label.trim().is_empty());
    (width > CONFLICT_MARKER_WIDTH && named).then_some(width)
}

/// The side label on one of git's seven-character conflict markers, or `None`
/// when `line` is not one. Git writes exactly seven characters, followed by end
/// of line or a space and the side's label, so a longer run of the same
/// character is a heading rule rather than a marker.
fn marker_label(line: &str, marker: char) -> Option<&str> {
    let rest = line.strip_prefix(&marker.to_string().repeat(CONFLICT_MARKER_WIDTH))?;
    if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix(' ').map(str::trim)
    }
}

/// Whether `line` is one of git's conflict markers, whatever it labels.
fn is_marker(line: &str, marker: char) -> bool {
    marker_label(line, marker).is_some()
}

/// How many characters git repeats in a conflict marker.
const CONFLICT_MARKER_WIDTH: usize = 7;

/// What a flow still owes once its conflict has been settled.
///
/// A conflict stops a flow part-way, and continuing means doing the rest of it
/// — not a fixed pair of steps. Which steps are left depends on where it
/// stopped, so each one is derived from the repository rather than assumed:
/// nothing here happens twice if it has already happened.
#[derive(Debug, Clone, Copy, Default)]
pub struct Followup<'a> {
    /// A branch whose remote head still has to be merged into `push_branch`
    /// before it is pushed. This is the half of a release the conflict
    /// interrupted; it is skipped when it is already in.
    pub merge_branch: Option<&'a str>,
    /// The branch to push once the flow's work is complete.
    pub push_branch: Option<&'a str>,
    /// The branch to leave the checkout on.
    pub return_branch: Option<&'a str>,
    /// The safety backup to drop, as (label, branch).
    pub safety_cleanup: Option<(&'a str, &'a str)>,
}

impl<'a> Followup<'a> {
    /// A flow whose only remaining work is to push and come back.
    pub fn new(push_branch: Option<&'a str>, return_branch: Option<&'a str>) -> Self {
        Self {
            push_branch,
            return_branch,
            ..Self::default()
        }
    }
}

pub fn validate_conflict_resolution(followup: Followup<'_>) -> Result<String> {
    let stash = stash_of_this_conflict();
    match finish_conflict(followup) {
        Ok(mut out) => {
            // The conflict is settled, so the changes the flow stashed on the
            // way in can come back. Leaving them there is how a checkout ends
            // up looking empty long after the flow that emptied it finished.
            if let Some(stash) = stash {
                out.push_str("\n\nStash:\n");
                out.push_str(&restore_stash_of_conflict(&stash));
            }
            Ok(out)
        }
        Err(err) => {
            // The rest of the flow may have stopped on a conflict of its own,
            // and the stash waits for that one now.
            if let Some(stash) = stash {
                remember_stash_for_conflict(&stash);
            }
            Err(err)
        }
    }
}

fn finish_conflict(followup: Followup<'_>) -> Result<String> {
    let staged = stage_resolved_conflicts()?;
    let conflicts = conflicted_files()?;
    if !conflicts.is_empty() {
        let root = crate::git::repo_root()?;
        let mut waiting = Vec::new();
        for path in &conflicts {
            if awaits_a_side(Path::new(&root), path)? {
                waiting.push(path.as_str());
            }
        }
        let choose = if waiting.is_empty() {
            String::new()
        } else {
            format!(
                "\nDeleted on one side, or binary: {}. Select it and press 1 for ours or 2 for theirs.",
                waiting.join(", ")
            )
        };
        anyhow::bail!(
            "unresolved conflicts remain: {}{choose}\nResolve them, then press v to validate again.",
            conflicts.join(", ")
        );
    }

    let mut out;
    if git_path_exists("rebase-merge")? || git_path_exists("rebase-apply")? {
        commit_rebase_step_with_comment_lines()?;
        out = run_combined(&["rebase", "--continue"])?;
    } else if git_path_exists("CHERRY_PICK_HEAD")? {
        out = finish_cherry_pick()?;
    } else if git_path_exists("REVERT_HEAD")? {
        out = run_combined(&["revert", "--continue"])?;
    } else if git_path_exists("MERGE_HEAD")? {
        // Edits the resolution needed elsewhere belong to the merge. A file
        // git was never told about is not its to publish.
        run(&["add", "-u"])?;
        out = run_combined(&["commit", "--no-edit"])?;
        if !staged.is_empty() {
            out.push_str(&format!(
                "\nauto-staged resolved conflicts: {}",
                staged.join(", ")
            ));
        }
    } else if git_path_exists("sequencer")? {
        // Going on from here is not safe to guess at: git takes the commit it
        // could not start on for done, and leaves it out.
        anyhow::bail!(
            "a cherry-pick or revert of several commits stopped before one it could not start on; git status says where, and git cherry-pick --abort gives it up"
        );
    } else {
        out = "no merge, rebase, cherry-pick or revert operation is in progress; assuming the conflict was completed manually".to_string();
    }

    if let Some(note) = merge_outstanding_branch(followup.merge_branch, followup.push_branch)? {
        out.push_str("\n\nMerge:\n");
        out.push_str(note.trim());
    }

    if let Some(branch) = followup.push_branch {
        let push = push_followup_branch(branch)?;
        out.push_str("\n\nPush:\n");
        out.push_str(push.trim());
    }

    if let Some(branch) = followup.return_branch
        && head_branch()
            .map(|current| current != branch)
            .unwrap_or(true)
    {
        let checkout = run_combined(&["checkout", "--no-overwrite-ignore", branch])?;
        out.push_str("\n\nCheckout:\n");
        out.push_str(checkout.trim());
    }

    if let Some((label, branch)) = followup.safety_cleanup
        && let Some(backup) = delete_latest_safety_ref(label, branch)?
    {
        out.push_str("\n\nBackup:\nremoved ");
        out.push_str(&backup);
    }

    Ok(out)
}

/// Whether the message of `head` has lines git would take for comments: going
/// on with a rebase or a cherry-pick drops those, and a subject like `#12 fix`
/// with them.
fn message_has_comment_lines(head: &str) -> Result<bool> {
    Ok(message_of(head)?.lines().any(|line| line.starts_with('#')))
}

fn message_of(head: &str) -> Result<String> {
    let out = run(&["log", "-1", "--format=%B", head])?;
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

/// The message git has ready for a cherry-pick, `-x` line included, without
/// what it puts below: a scissors line when so configured, and the list of
/// conflicts, commented out with whichever character is configured.
fn cherry_pick_message(prepared: &str) -> Option<String> {
    let lines: Vec<&str> = prepared.lines().collect();
    let is_list_of_conflicts = |at: usize| {
        lines[at].strip_suffix(" Conflicts:").is_some_and(|mark| {
            !mark.is_empty()
                && lines[at + 1..]
                    .iter()
                    .all(|line| line.strip_prefix(mark).is_some_and(|l| l.starts_with('\t')))
        })
    };
    let end = (0..lines.len())
        .rfind(|at| is_list_of_conflicts(*at))
        .unwrap_or(lines.len());
    let end = (0..end)
        .rfind(|at| lines[*at].contains("--- >8 ---"))
        .unwrap_or(end);
    let message = lines[..end].join("\n").trim_end().to_string();
    (!message.is_empty()).then_some(message)
}

/// Commit what is staged for the rebase step in progress, when its message has
/// lines git would drop on going on.
fn commit_rebase_step_with_comment_lines() -> Result<()> {
    // With edits left unstaged git refuses to go on, and a commit made before
    // it does would be followed by another for the same step.
    if has_unstaged_changes()? || !crate::git::has_staged_changes()? {
        return Ok(());
    }
    // A rebase does not ask the hooks about a commit it only moves.
    let commit = ["commit", "--no-verify", "--cleanup=verbatim"];
    let amended = std::fs::read_to_string(git_path("rebase-merge/amend")?).ok();
    if let Some(amended) = amended {
        // Stopped to edit a commit already made, which takes in what is staged.
        if crate::git::full_sha("HEAD")? == amended.trim() && message_has_comment_lines("HEAD")? {
            run(&[&commit[..], &["--amend", "-C", "HEAD"]].concat())?;
        }
    } else if rebase_stopped_on_a_commit_of_its_own()? && message_has_comment_lines("REBASE_HEAD")?
    {
        run(&[&commit[..], &["-C", "REBASE_HEAD"]].concat())?;
    }
    Ok(())
}

/// Where git keeps `name` for this checkout.
fn git_path(name: &str) -> Result<PathBuf> {
    let out = run(&["rev-parse", "--path-format=absolute", "--git-path", name])?;
    Ok(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

fn finish_cherry_pick() -> Result<String> {
    const COMMENT: char = '\u{1}';

    if message_has_comment_lines("CHERRY_PICK_HEAD")? && crate::git::has_staged_changes()? {
        // Comments start with a character no message has, for this one commit.
        // The empty one at the end, which git takes away again, keeps what a
        // commit-msg hook adds from running into the subject.
        let file = git_path("MERGE_MSG")?;
        let prepared = std::fs::read_to_string(&file).unwrap_or_default();
        let message =
            cherry_pick_message(&prepared).map_or_else(|| message_of("CHERRY_PICK_HEAD"), Ok)?;
        std::fs::write(&file, format!("{message}\n\n{COMMENT}\n"))?;
        let comment = format!("core.commentChar={COMMENT}");
        let done = run(&["-c", &comment, "commit", "--no-edit", "--cleanup=strip"]);
        if done.is_err() {
            // Whoever finishes it next, here or by hand, needs git's own.
            std::fs::write(&file, prepared)?;
        }
        let done = done?;
        if !git_path_exists("sequencer")? {
            return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
        }
    }
    let before = crate::git::full_sha("HEAD")?;
    run_combined(&["cherry-pick", "--continue"]).or_else(|err| {
        // Git also fails when a hook staged something while it committed, with
        // the commit made and nothing left to pick.
        let is_over = !merge_or_rebase_in_progress()
            && !git_path_exists("sequencer")?
            && crate::git::full_sha("HEAD")? != before;
        if is_over {
            Ok("cherry-picked".to_string())
        } else {
            Err(err)
        }
    })
}

/// Whether a tracked file differs from what is staged, submodules aside, as
/// git asks before it goes on with a rebase.
fn has_unstaged_changes() -> Result<bool> {
    let out = run(&["diff", "--name-only", "--ignore-submodules"])?;
    Ok(!out.stdout.is_empty())
}

/// Whether the rebase in progress stopped on a commit that stays one of its
/// own, with its own message. One folded into another gets theirs.
fn rebase_stopped_on_a_commit_of_its_own() -> Result<bool> {
    let done = git_path("rebase-merge/done")?;
    let steps = std::fs::read_to_string(done).unwrap_or_default();
    let last = steps.lines().rfind(|line| !line.trim().is_empty());
    let step = last.and_then(|step| step.split_whitespace().next());
    Ok(matches!(
        step,
        Some("pick" | "p" | "reword" | "r" | "edit" | "e")
    ))
}

/// Merge `origin/<merge_branch>` into `push_branch`, when the flow got no
/// further than the merge before it.
///
/// A release merges twice — origin/main into the deploy branch, then the
/// feature into it — and stops at whichever conflicts first. If that was the
/// first, the feature has not been merged at all, and continuing by pushing
/// would release nothing while reporting success.
///
/// What is left is measured against the deploy branch rather than HEAD, because
/// by the time this runs the checkout may be anywhere: a session that committed
/// the resolution and went back to the feature branch is the ordinary way to
/// arrive here, not an odd one. So it checks the branch out when it has to, and
/// the return leg puts the checkout back afterwards. Nothing happens at all when
/// the merge is already in, which is the case where the conflict *was* the
/// feature merge.
fn merge_outstanding_branch(
    merge_branch: Option<&str>,
    push_branch: Option<&str>,
) -> Result<Option<String>> {
    let configured_remote = crate::preferences::remote();
    let (Some(merge_branch), Some(push_branch)) = (merge_branch, push_branch) else {
        return Ok(None);
    };
    let remote_ref = format!("{configured_remote}/{merge_branch}");
    if !ref_exists(&remote_ref)
        || !ref_exists(push_branch)
        || commits_missing_from(push_branch, &remote_ref)? == 0
    {
        return Ok(None);
    }

    let mut out = String::new();
    if head_branch()
        .map(|head| head != push_branch)
        .unwrap_or(true)
    {
        out.push_str(run_combined(&["checkout", "--no-overwrite-ignore", push_branch])?.trim());
        out.push('\n');
    }
    out.push_str(crate::git::overwrite::merge(&["--no-edit"], &remote_ref)?.trim());
    Ok(Some(out))
}

fn push_followup_branch(branch: &str) -> Result<String> {
    let configured_remote = crate::preferences::remote();
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    match run_combined(&["push", configured_remote.as_str(), &refspec]) {
        Ok(out) => Ok(out),
        Err(err) => {
            if is_non_fast_forward_error(&err.to_string()) {
                let current = head_branch().ok();
                let remote_ref = format!("{configured_remote}/{branch}");
                let fetch_refspec = format!("refs/heads/{branch}:refs/remotes/{remote_ref}");
                let mut out = format!("initial push was rejected because {remote_ref} advanced\n");
                out.push_str(&run_combined(&[
                    "fetch",
                    configured_remote.as_str(),
                    &fetch_refspec,
                ])?);
                if current.as_deref() != Some(branch) {
                    out.push_str(&run_combined(&[
                        "checkout",
                        "--no-overwrite-ignore",
                        branch,
                    ])?);
                }
                out.push_str(&crate::git::overwrite::merge(&[], &remote_ref)?);
                out.push_str(&run_combined(&[
                    "push",
                    configured_remote.as_str(),
                    &refspec,
                ])?);
                Ok(out)
            } else {
                Err(err)
            }
        }
    }
}

fn is_non_fast_forward_error(message: &str) -> bool {
    message.contains("non-fast-forward")
        || message.contains("fetch first")
        || message
            .contains("Updates were rejected because the tip of your current branch is behind")
}

pub fn abort_in_progress_operation() -> Result<String> {
    abort_in_progress_operation_with_return(None)
}

pub fn abort_in_progress_operation_with_return(return_branch: Option<&str>) -> Result<String> {
    abort_in_progress_operation_with_cleanup(return_branch, None)
}

pub fn abort_in_progress_operation_with_cleanup(
    return_branch: Option<&str>,
    safety_cleanup: Option<(&str, &str)>,
) -> Result<String> {
    let mut out;
    if git_path_exists("rebase-merge")? || git_path_exists("rebase-apply")? {
        out = run_combined(&["rebase", "--abort"])?;
    } else if git_path_exists("CHERRY_PICK_HEAD")? {
        out = run_combined(&["cherry-pick", "--abort"])?;
    } else if git_path_exists("REVERT_HEAD")? {
        out = run_combined(&["revert", "--abort"])?;
    } else if git_path_exists("MERGE_HEAD")? {
        out = run_combined(&["merge", "--abort"])?;
    } else {
        out = "no merge, rebase, or cherry-pick operation is in progress".to_string();
    }

    forget_stash_of_conflict();

    if let Some(branch) = return_branch
        && head_branch()
            .map(|current| current != branch)
            .unwrap_or(true)
    {
        let checkout = run_combined(&["checkout", "--no-overwrite-ignore", branch])?;
        out.push_str("\n\nCheckout:\n");
        out.push_str(checkout.trim());
    }

    if let Some((label, branch)) = safety_cleanup
        && let Some(backup) = delete_latest_safety_ref(label, branch)?
    {
        out.push_str("\n\nBackup:\nremoved ");
        out.push_str(&backup);
    }

    Ok(out)
}

/// Whether git is part-way through something a stash cannot be applied over.
pub(super) fn merge_or_rebase_in_progress() -> bool {
    [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
    ]
    .iter()
    .any(|name| git_path_exists(name).unwrap_or(false))
        || !conflicted_files().unwrap_or_default().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What git actually writes into a file it could not merge.
    const CONFLICTED: &str = "one\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> origin/main\ntwo\n";

    #[test]
    fn a_file_git_left_conflicted_is_not_treated_as_resolved() {
        assert!(has_conflict_markers(CONFLICTED));
    }

    #[test]
    fn a_diff3_conflict_is_recognised_by_its_outer_markers() {
        let text = "<<<<<<< ours\na\n||||||| base\nb\n=======\nc\n>>>>>>> theirs\n";
        assert!(has_conflict_markers(text));
    }

    /// The reason `v` could get stuck: a resolved file whose content happens to
    /// look like half a marker. A row of equals signs is a heading rule in half
    /// the documentation ever written, and it used to make a file permanently
    /// unresolvable.
    #[test]
    fn ordinary_text_that_looks_like_half_a_marker_reads_as_resolved() {
        for text in [
            "Heading\n=======\nbody\n",
            "Section\n=========================\nbody\n",
            "let width = a<<<<<<<b;\n",
            "printf('>>>>>>> done');\n",
            "banner\n<<<<<<<<<<<<<<<\n",
        ] {
            assert!(
                !has_conflict_markers(text),
                "this is somebody's file, not a conflict: {text:?}"
            );
        }
    }

    /// An opening marker with nothing closing it is not a conflict either —
    /// git writes both or neither.
    #[test]
    fn an_unpaired_marker_reads_as_resolved() {
        assert!(!has_conflict_markers("<<<<<<< HEAD\nours\n"));
        assert!(!has_conflict_markers("theirs\n>>>>>>> origin/main\n"));
    }

    #[test]
    fn the_resolved_version_of_a_conflicted_file_reads_as_resolved() {
        assert!(!has_conflict_markers("one\nresolved\ntwo\n"));
    }
}
