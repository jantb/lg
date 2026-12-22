//! The stash as the user sees it: listing it, adding to it, and applying,
//! popping or dropping one entry.
//!
//! Entries are named by their commit rather than by `stash@{n}`: lg stashes on
//! its own before a pull or a flow, and an index read a moment ago can point at
//! a different entry by the time it is acted on.

use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::Output;

use super::{repo_dir, run, run_combined, run_in_dir, with_repo};

/// What lg's own stashes start with, so the list can tell them apart from the
/// user's. A flow that stopped on a conflict, or a pull that failed, can leave
/// one behind.
const LG_STASH_TAGS: [&str; 2] = ["lg flow: auto-stash", "lg: auto-stash"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashEntry {
    /// Where it sits in `git stash list` right now.
    pub index: usize,
    pub sha: String,
    /// The reflog subject: `On main: message`, or `WIP on main: ...`.
    pub subject: String,
    /// How long ago it was made, as git words it.
    pub age: String,
    /// lg took this one itself, on the way into a pull or a flow.
    pub auto: bool,
}

impl StashEntry {
    pub fn short_sha(&self) -> &str {
        self.sha.get(..7).unwrap_or(&self.sha)
    }
}

pub fn stash_list() -> Result<Vec<StashEntry>> {
    let out = run(&["stash", "list", "--format=%H%x1f%gs%x1f%cr"])?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .filter_map(|(index, line)| {
            let mut parts = line.splitn(3, '\x1f');
            let sha = parts.next()?.trim().to_string();
            let subject = parts.next().unwrap_or_default().trim().to_string();
            let age = parts.next().unwrap_or_default().trim().to_string();
            let auto = LG_STASH_TAGS.iter().any(|tag| subject.contains(tag));
            Some(StashEntry {
                index,
                sha,
                subject,
                age,
                auto,
            })
        })
        .collect())
}

/// Stash every change, untracked files included, under `message` when one is
/// given.
pub fn stash_push(message: &str) -> Result<String> {
    // A stash takes the merge's files and forgets that there was a merge.
    super::flow::ensure_no_conflict_in_progress()?;
    let message = message.trim();
    let mut args = vec!["stash", "push", "--include-untracked"];
    if !message.is_empty() {
        args.extend(["-m", message]);
    }
    let out = run_combined(&args)?;
    Ok(last_line(&out, "stashed"))
}

/// `stash@{n}` for the entry whose commit is `sha`, as the list stands now.
fn stash_ref(sha: &str) -> Result<String> {
    stash_list()?
        .into_iter()
        .find(|entry| entry.sha == sha)
        .map(|entry| format!("stash@{{{}}}", entry.index))
        .ok_or_else(|| anyhow::anyhow!("that stash is gone; the list was read again"))
}

/// Put an entry's changes back in the working tree and keep the entry.
pub fn stash_apply(sha: &str) -> Result<String> {
    let reference = stash_ref(sha)?;
    let staged = apply_entry(&reference)?;
    Ok(match staged {
        Staged::Restored => format!("applied {reference}"),
        Staged::OnlyInTheStash => format!("applied {reference}; {STAGED_LEFT_BEHIND}"),
    })
}

/// Put an entry's changes back and drop it. The entry stays when applying it
/// conflicts, and when it holds staged changes that could not come back.
pub fn stash_pop(sha: &str) -> Result<String> {
    let reference = stash_ref(sha)?;
    if apply_entry(&reference)? == Staged::OnlyInTheStash {
        return Ok(format!("applied {reference}; {STAGED_LEFT_BEHIND}"));
    }
    run(&["stash", "drop", &reference])?;
    Ok(format!("popped {reference}"))
}

const STAGED_LEFT_BEHIND: &str =
    "what was staged no longer fits and differs from the files, so the stash is kept";

/// What became of the changes that were staged when an entry was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Staged {
    Restored,
    /// Some of them differ from the files and no longer fit.
    OnlyInTheStash,
}

/// Put an entry's changes back, staged ones staged again where they still
/// fit. Without `--index` git drops a staged change its file no longer has,
/// and says nothing.
fn apply_entry(reference: &str) -> Result<Staged> {
    let Err(err) = run_combined(&["stash", "apply", "--index", reference]) else {
        return Ok(Staged::Restored);
    };
    // Git's advice when the staged part does not fit, given before it has
    // touched anything. Any other failure is one plain apply has as well.
    if !err.to_string().contains("without --index") || !super::conflicted_files()?.is_empty() {
        return Err(err);
    }
    run_combined(&["stash", "apply", reference])?;
    let index = format!("{reference}^2");
    let staged = changed_paths(&format!("{reference}^1"), &index)?;
    let edited_after = changed_paths(&index, reference)?;
    let (lost, in_the_files): (Vec<_>, Vec<_>) = staged
        .into_iter()
        .partition(|path| edited_after.contains(path));
    stage_as_in_the_files(&in_the_files)?;
    Ok(if lost.is_empty() {
        Staged::Restored
    } else {
        Staged::OnlyInTheStash
    })
}

/// Stage `paths` as they are on disk, deletions included.
fn stage_as_in_the_files(paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["update-index", "--add", "--remove", "--"];
    args.extend(paths.iter().map(String::as_str));
    run_in_dir(Path::new(&super::repo_root()?), &args)?;
    Ok(())
}

fn changed_paths(from: &str, to: &str) -> Result<Vec<String>> {
    let out = run(&["diff", "--name-only", "--no-renames", "-z", from, to, "--"])?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_terminator('\0')
        .map(str::to_string)
        .collect())
}

/// Throw an entry away.
pub fn stash_drop(sha: &str) -> Result<String> {
    let reference = stash_ref(sha)?;
    run_combined(&["stash", "drop", &reference])?;
    Ok(format!("dropped {reference}"))
}

fn last_line(out: &str, fallback: &str) -> String {
    out.lines()
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or(fallback)
        .trim()
        .to_string()
}

/// A stash lg takes on its own before an operation that needs a clean
/// checkout, and puts back afterwards.
///
/// It remembers the stash commit git actually made rather than assuming one
/// was made because `git status` showed changes: dirty content inside a
/// submodule shows there, yet `git stash` has nothing to save, and popping
/// `stash@{0}` then would take the user's own stash instead.
#[derive(Debug, Default)]
pub(crate) struct AutoStash {
    dir: Option<PathBuf>,
    commit: Option<String>,
}

impl AutoStash {
    /// Stash every uncommitted change in the selected repository.
    pub(crate) fn take(message: &str) -> Result<Self> {
        Self::take_at(None, message)
    }

    /// Stash every uncommitted change in the repository at `dir`.
    pub(crate) fn take_in(dir: &Path, message: &str) -> Result<Self> {
        Self::take_at(Some(dir), message)
    }

    fn take_at(dir: Option<&Path>, message: &str) -> Result<Self> {
        let mut stash = Self {
            dir: dir.map(Path::to_path_buf),
            commit: None,
        };
        stash.in_its_repo(super::flow::ensure_no_conflict_in_progress)?;
        if stash.git(&["status", "--porcelain"])?.stdout.is_empty() {
            return Ok(stash);
        }
        let before = stash.newest_stash_commit();
        stash.git(&["stash", "push", "-u", "-m", message])?;
        let after = stash.newest_stash_commit();
        stash.commit = after.filter(|after| before.as_ref() != Some(after));
        Ok(stash)
    }

    /// Whether there was anything to stash.
    pub(crate) fn is_taken(&self) -> bool {
        self.commit.is_some()
    }

    /// Whether this stash is still in the list, not yet popped.
    pub(crate) fn is_still_stashed(&self) -> bool {
        self.stash_ref().is_some()
    }

    /// Put the stashed changes back, staged ones staged again, and drop the
    /// stash.
    pub(crate) fn pop(&self) -> Result<()> {
        if !self.is_taken() {
            return Ok(());
        }
        let reference = self
            .stash_ref()
            .ok_or_else(|| anyhow::anyhow!("the auto-stash is no longer in the stash list"))?;
        if self.in_its_repo(|| apply_entry(&reference))? == Staged::OnlyInTheStash {
            anyhow::bail!("your changes are back, but {STAGED_LEFT_BEHIND}");
        }
        self.git(&["stash", "drop", &reference])?;
        Ok(())
    }

    /// Leave the changes stashed until the conflict that stands in their way
    /// is settled.
    pub(crate) fn leave_for_conflict(&self) {
        if let Some(commit) = &self.commit {
            self.in_its_repo(|| super::flow::remember_stash_for_conflict(commit));
        }
    }

    fn in_its_repo<T>(&self, f: impl FnOnce() -> T) -> T {
        match self.dir.clone().or_else(repo_dir) {
            Some(dir) => with_repo(dir, f),
            None => f(),
        }
    }

    /// `stash@{n}` for this stash, as the list stands now.
    fn stash_ref(&self) -> Option<String> {
        let commit = self.commit.as_deref()?;
        let out = self.git(&["stash", "list", "--format=%H"]).ok()?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .position(|line| line.trim() == commit)
            .map(|index| format!("stash@{{{index}}}"))
    }

    fn newest_stash_commit(&self) -> Option<String> {
        let out = self
            .git(&["rev-parse", "--quiet", "--verify", "refs/stash"])
            .ok()?;
        let commit = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!commit.is_empty()).then_some(commit)
    }

    fn git(&self, args: &[&str]) -> Result<Output> {
        match &self.dir {
            Some(dir) => run_in_dir(dir, args),
            None => run(args),
        }
    }
}
