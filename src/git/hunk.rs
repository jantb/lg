//! The hunks the diff pane shows, and staging, unstaging or discarding one of
//! them on its own.
//!
//! The pane's text for a file, a folder or every change is two diffs one after
//! the other: what is staged, under `== staged (--cached) ==`, and what is in
//! the working tree, under `== worktree ==`. A hunk's section says what can be
//! done with it: a staged hunk can be unstaged, a worktree hunk staged or
//! thrown away. A commit's hunks are history and can be neither.
//!
//! The text on screen is only what the hunk *was* when the pane was last read.
//! Applying one reads the file's diff again, finds the same hunk in it and
//! applies that, so a file edited since is refused with a reason rather than
//! patched with a hunk that no longer describes it.
//!
//! Some lines of a hunk can be picked and the rest left; see [`apply_lines`].

use std::collections::BTreeSet;

use anyhow::Result;

use super::patch::{self, Base, FilePatch, Hunk};
use super::run;

/// Which of the pane's diffs a hunk was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HunkSide {
    /// In the index: `git diff --cached`.
    Staged,
    /// In the working tree, not yet staged: `git diff`, and untracked files.
    #[default]
    Worktree,
    /// Part of a commit, which is history.
    Committed,
}

impl HunkSide {
    pub fn label(self) -> &'static str {
        match self {
            Self::Staged => "staged",
            Self::Worktree => "unstaged",
            Self::Committed => "committed",
        }
    }
}

/// One hunk as the pane shows it, with enough of its file to find it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownHunk {
    pub side: HunkSide,
    /// Where the file was before the change; the same as `path` unless renamed.
    pub old_path: String,
    pub path: String,
    /// The hunk adds the whole file: an untracked file, or a new one staged.
    pub is_new: bool,
    pub hunk: Hunk,
}

/// What to do with one hunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkOp {
    /// Add a worktree hunk to the index.
    Stage,
    /// Take a staged hunk back out of the index; the working tree keeps it.
    Unstage,
    /// Undo a worktree hunk in the file itself.
    Discard,
}

impl HunkOp {
    /// Whether this can be done to a hunk read from `side`.
    pub fn applies_to(self, side: HunkSide) -> bool {
        matches!(
            (self, side),
            (Self::Stage | Self::Discard, HunkSide::Worktree) | (Self::Unstage, HunkSide::Staged)
        )
    }

    fn done(self) -> &'static str {
        match self {
            Self::Stage => "staged",
            Self::Unstage => "unstaged",
            Self::Discard => "discarded",
        }
    }
}

/// Which diff a line of the pane's text opens, when it is one of the section
/// headings lg writes between them.
fn section_heading(line: &str) -> Option<HunkSide> {
    let line = line.trim_end();
    if !line.ends_with("==") {
        return None;
    }
    if line.starts_with("== staged (--cached)") {
        Some(HunkSide::Staged)
    } else if line.starts_with("== worktree") {
        Some(HunkSide::Worktree)
    } else {
        None
    }
}

/// Every hunk in the pane's text, in the order it shows them.
///
/// `sections` is whether the text is lg's staged-then-worktree view; without
/// it every hunk is [`HunkSide::Committed`], as in a commit, whose message may
/// say anything at all.
pub fn shown_hunks(text: &str, sections: bool) -> Vec<ShownHunk> {
    if !sections {
        return hunks_of(text, HunkSide::Committed);
    }
    let mut out = Vec::new();
    let mut side = None;
    let mut segment = String::new();
    for line in text.split('\n') {
        if let Some(next) = section_heading(line) {
            if let Some(side) = side {
                out.extend(hunks_of(&segment, side));
            }
            segment.clear();
            side = Some(next);
            continue;
        }
        segment.push_str(line);
        segment.push('\n');
    }
    if let Some(side) = side {
        out.extend(hunks_of(&segment, side));
    }
    out
}

fn hunks_of(text: &str, side: HunkSide) -> Vec<ShownHunk> {
    patch::parse_patch(text)
        .into_iter()
        .filter(|file| !file.is_binary)
        .flat_map(|file| {
            let path = file.path().to_string();
            let old_path = if file.old_path.is_empty() {
                path.clone()
            } else {
                file.old_path.clone()
            };
            let is_new = file.is_new;
            file.hunks.into_iter().map(move |hunk| ShownHunk {
                side,
                old_path: old_path.clone(),
                path: path.clone(),
                is_new,
                hunk,
            })
        })
        .collect()
}

/// Do `op` to `shown`, against the file as it is now. Returns what to tell
/// the user.
pub fn apply_hunk(op: HunkOp, shown: &ShownHunk) -> Result<String> {
    ensure_applies(op, shown)?;
    let path = shown.path.as_str();
    if shown.side == HunkSide::Worktree && is_untracked(path)? {
        // An untracked file is one hunk that adds all of it, and git has no
        // index entry to apply that hunk to; staging it is adding the file.
        return match op {
            HunkOp::Stage => {
                super::stage(path)?;
                Ok(format!("staged new file {path}"))
            }
            _ => Err(untracked_discard(path)),
        };
    }
    let (current, index) = current_hunk(shown)?;
    let hunk = &current.hunks[index];
    let patch = if current.is_new || current.is_deleted {
        current.patch_of(&hunk.placed_on(op.base()))
    } else {
        patch_within(op, &current, hunk)
    };
    run_patch(op, path, &patch)?;
    let at = shown.hunk.new_start.max(shown.hunk.old_start);
    Ok(format!("{} hunk at {path}:{at}", op.done()))
}

/// Do `op` to the lines of `shown` at the positions `picked`, and leave the
/// rest of the hunk as it is.
pub fn apply_lines(op: HunkOp, shown: &ShownHunk, picked: &BTreeSet<usize>) -> Result<String> {
    if shown.hunk.changed_lines().all(|at| picked.contains(&at)) {
        return apply_hunk(op, shown);
    }
    ensure_applies(op, shown)?;
    let path = shown.path.as_str();
    let untracked = shown.side == HunkSide::Worktree && is_untracked(path)?;
    if untracked && op != HunkOp::Stage {
        return Err(untracked_discard(path));
    }
    if untracked {
        // An empty entry in the index gives the lines something to go into.
        run(&["--literal-pathspecs", "add", "--intent-to-add", "--", path])?;
    }
    let applied = apply_picked(op, shown, picked);
    if applied.is_err() && untracked {
        let _ = run(&[
            "--literal-pathspecs",
            "rm",
            "--cached",
            "--quiet",
            "--",
            path,
        ]);
    }
    applied?;
    let count = picked.len();
    let lines = if count == 1 { "line" } else { "lines" };
    Ok(format!("{} {count} {lines} of {path}", op.done()))
}

fn apply_picked(op: HunkOp, shown: &ShownHunk, picked: &BTreeSet<usize>) -> Result<()> {
    let (current, index) = current_hunk(shown)?;
    let hunk = current.hunks[index].only(picked, op.base()).ok_or_else(|| {
        anyhow::anyhow!(
            "those lines cannot be taken on their own: the file has no newline at its end \u{2014} take the whole hunk"
        )
    })?;
    run_patch(op, &shown.path, &patch_within(op, &current, &hunk))
}

/// The patch for `hunk` in a file that stays. A rename or a new mode is a
/// change of its own, which the hunk leaves be; but until a rename is staged
/// the index has the text under the old name only, and staging takes it along.
fn patch_within(op: HunkOp, file: &FilePatch, hunk: &patch::Hunk) -> String {
    if op == HunkOp::Stage && file.old_path != file.path() && !file.is_new {
        file.patch_of(&hunk.placed_on(op.base()))
    } else {
        file.partial_patch(hunk, op.base())
    }
}

impl HunkOp {
    /// The side of the hunk the file is on, which its patch is applied to.
    fn base(self) -> Base {
        match self {
            Self::Stage => Base::Old,
            Self::Unstage | Self::Discard => Base::New,
        }
    }
}

fn untracked_discard(path: &str) -> anyhow::Error {
    anyhow::anyhow!("{path} is untracked: delete it from the Files pane (d) to throw it away")
}

fn ensure_applies(op: HunkOp, shown: &ShownHunk) -> Result<()> {
    if !op.applies_to(shown.side) {
        anyhow::bail!("a {} hunk cannot be {}", shown.side.label(), op.done());
    }
    Ok(())
}

/// The file's diff as it is now, and where in it the hunk shown is.
fn current_hunk(shown: &ShownHunk) -> Result<(FilePatch, usize)> {
    let (current, is_text) = current_file_patch(shown)?;
    let index = find_hunk(&current, &shown.hunk).ok_or_else(|| {
        anyhow::anyhow!(
            "{} changed since the diff was read; the hunk is no longer there as shown \u{2014} look again and retry",
            shown.path
        )
    })?;
    // What stands in for bytes that are not UTF-8 would be written to the file
    // in their place.
    let replaced = |line: &patch::PatchLine| line.text.contains(char::REPLACEMENT_CHARACTER);
    if !is_text && current.hunks[index].lines.iter().any(replaced) {
        anyhow::bail!(
            "this hunk of {} is not in UTF-8, so it cannot be taken on its own \u{2014} stage the whole file from the Files pane",
            shown.path
        );
    }
    Ok((current, index))
}

fn run_patch(op: HunkOp, path: &str, patch: &str) -> Result<()> {
    // Without `--unidiff-zero` a hunk with no context after its change, as a
    // `diff.context` of 0 leaves every one, is taken to end the file.
    let mut args = vec!["apply", "--unidiff-zero", "--whitespace=nowarn"];
    args.extend_from_slice(match op {
        HunkOp::Stage => &["--cached"],
        HunkOp::Unstage => &["--cached", "--reverse"],
        HunkOp::Discard => &["--reverse"],
    });
    args.push("-");
    super::run_with_input(&args, patch).map_err(|err| {
        anyhow::anyhow!("the hunk in {path} no longer applies (the file changed since): {err}")
    })?;
    Ok(())
}

fn is_untracked(path: &str) -> Result<bool> {
    let out = run(&[
        "--literal-pathspecs",
        "ls-files",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        path,
    ])?;
    Ok(out
        .stdout
        .split(|byte| *byte == 0)
        .any(|entry| entry == path.as_bytes()))
}

/// The file's diff on the hunk's side as git reads it now, written with the
/// plain `a/` and `b/` prefixes `git apply` expects whatever the user's diff
/// settings are, and whether all of it could be read as UTF-8.
fn current_file_patch(shown: &ShownHunk) -> Result<(FilePatch, bool)> {
    let mut args = super::diff::PLAIN_DIFF.to_vec();
    if shown.side == HunkSide::Staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(&shown.path);
    if shown.old_path != shown.path {
        args.push(&shown.old_path);
    }
    let out = run(&args)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let is_text = std::str::from_utf8(&out.stdout).is_ok();
    patch::parse_patch(&text)
        .into_iter()
        .find(|file| file.path() == shown.path)
        .map(|file| (file, is_text))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "{} has no {} changes any more",
                shown.path,
                shown.side.label()
            )
        })
}

/// The hunk of `file` that is `wanted`: the one with the same lines, at the
/// same place when several have them.
fn find_hunk(file: &FilePatch, wanted: &Hunk) -> Option<usize> {
    let same_lines = |hunk: &Hunk| {
        hunk.lines.len() == wanted.lines.len()
            && hunk
                .lines
                .iter()
                .zip(&wanted.lines)
                .all(|(a, b)| a.kind == b.kind && a.text == b.text)
    };
    let candidates: Vec<usize> = file
        .hunks
        .iter()
        .enumerate()
        .filter(|(_, hunk)| same_lines(hunk))
        .map(|(index, _)| index)
        .collect();
    candidates
        .iter()
        .copied()
        .find(|index| {
            let hunk = &file.hunks[*index];
            hunk.old_start == wanted.old_start && hunk.new_start == wanted.new_start
        })
        .or_else(|| (candidates.len() == 1).then(|| candidates[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMBINED: &str = r#"== staged (--cached) ==
diff --git a/a.txt b/a.txt
index 1111111..2222222 100644
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,2 @@
-one
+ONE
 two

== worktree ==
diff --git a/a.txt b/a.txt
index 2222222..3333333 100644
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,3 @@
 ONE
 two
+three
diff --git a/new.txt b/new.txt
new file mode 100644
index 0000000..4444444
--- /dev/null
+++ b/new.txt
@@ -0,0 +1 @@
+fresh
"#;

    #[test]
    fn hunks_are_told_apart_by_the_section_they_sit_under() {
        let hunks = shown_hunks(COMBINED, true);
        let sides: Vec<_> = hunks.iter().map(|h| (h.side, h.path.as_str())).collect();
        assert_eq!(
            sides,
            [
                (HunkSide::Staged, "a.txt"),
                (HunkSide::Worktree, "a.txt"),
                (HunkSide::Worktree, "new.txt"),
            ]
        );
        assert!(hunks[2].is_new);
    }

    #[test]
    fn a_commit_has_no_sections_and_nothing_to_stage() {
        let hunks = shown_hunks(COMBINED, false);
        assert!(hunks.iter().all(|h| h.side == HunkSide::Committed));
        assert!(!HunkOp::Stage.applies_to(HunkSide::Committed));
        assert!(!HunkOp::Unstage.applies_to(HunkSide::Worktree));
        assert!(!HunkOp::Discard.applies_to(HunkSide::Staged));
    }
}
