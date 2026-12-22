//! Linked worktrees: the other checkouts of this repository.
//!
//! Every worktree shares one git directory, so `git worktree list` returns the
//! same set no matter which of them it is asked from — including the main
//! worktree, which git always lists first.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use super::{overwrite, run, run_combined, run_combined_in_dir, run_in_dir, with_repo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    /// Absolute path to the checkout.
    pub path: String,
    /// Short branch name, or `None` when the worktree has a detached HEAD.
    pub branch: Option<String>,
    /// Commit HEAD points at. Empty for a bare repository.
    pub head: String,
    /// The worktree the repository was created in, which cannot be removed.
    pub is_main: bool,
    pub bare: bool,
    /// Lock reason when locked; an empty string when locked without one.
    pub locked: Option<String>,
    /// Why git considers the worktree removable, when it does — usually a
    /// checkout whose directory is gone.
    pub prunable: Option<String>,
    pub has_changes: bool,
    /// Commits on this worktree's branch that `main` does not have — what
    /// landing it would move. `None` when the question does not apply: the main
    /// branch itself, a detached head, or a repository without a main.
    pub unmerged: Option<u32>,
}

impl Worktree {
    /// What to call this worktree: its branch, or the directory it lives in
    /// when HEAD is detached.
    pub fn label(&self) -> String {
        match &self.branch {
            Some(branch) => branch.clone(),
            None => self.dir_name(),
        }
    }

    /// Last path component, which is how worktrees are told apart on disk.
    pub fn dir_name(&self) -> String {
        Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.clone())
    }

    /// A worktree whose directory git can no longer find. Switching to one
    /// would fail, so callers offer to prune it instead.
    pub fn is_missing(&self) -> bool {
        self.prunable.is_some() && !Path::new(&self.path).is_dir()
    }
}

/// Worktrees of the repository git commands currently point at, with their
/// dirty state filled in. Worktrees whose directory is gone are reported as
/// clean rather than as an error.
pub fn worktrees() -> Result<Vec<Worktree>> {
    worktrees_knowing(None)
}

/// Every worktree, with whether it has changes and how far its branch has run
/// ahead of `main`. `current` is a checkout whose answer the caller already
/// has — the refresh has just run `git status` there — so it is not asked
/// twice.
pub fn worktrees_knowing(current: Option<(&Path, bool)>) -> Result<Vec<Worktree>> {
    let configured_base = crate::preferences::base_branch();
    let out = run(&["worktree", "list", "--porcelain"])?;
    let mut worktrees = parse_worktree_list(&String::from_utf8_lossy(&out.stdout));
    let base_ref = format!("refs/heads/{configured_base}");
    let has_main = ref_exists(&base_ref);
    // One call for every branch at once, where git can answer that way.
    let counts = has_main
        .then(|| super::branches::ahead_behind_all(&base_ref))
        .flatten();
    for worktree in &mut worktrees {
        let path = Path::new(&worktree.path);
        worktree.has_changes = match current {
            Some((dir, changes)) if same_dir(dir, path) => changes,
            _ => worktree_has_changes(path).unwrap_or(false),
        };
        worktree.unmerged = if !has_main {
            None
        } else if let Some(counts) = &counts {
            worktree
                .branch
                .as_deref()
                .filter(|branch| *branch != configured_base.as_str())
                .and_then(|branch| counts.get(branch))
                .map(|(ahead, _)| *ahead)
        } else {
            unmerged_commits(worktree)
        };
    }
    Ok(worktrees)
}

/// The git directory every worktree of this repository shares. A linked
/// worktree keeps its own state under it, and commits land in it.
pub fn common_git_dir() -> Result<PathBuf> {
    let out = run(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if path.is_empty() {
        anyhow::bail!("git did not report a common git directory");
    }
    Ok(PathBuf::from(path))
}

/// The checkout the repository was created in — where the git directory lives.
pub fn main_worktree() -> Result<PathBuf> {
    let out = run(&["worktree", "list", "--porcelain"])?;
    parse_worktree_list(&String::from_utf8_lossy(&out.stdout))
        .into_iter()
        .find(|worktree| worktree.is_main)
        .map(|worktree| PathBuf::from(worktree.path))
        .context("no main worktree reported")
}

/// How far a worktree's branch has run ahead of `main`. Refs are shared by
/// every checkout, so this is answered from whichever one git is pointed at.
fn unmerged_commits(worktree: &Worktree) -> Option<u32> {
    let configured_base = crate::preferences::base_branch();
    let branch = worktree.branch.as_deref()?;
    if branch == configured_base.as_str() {
        return None;
    }
    let out = run(&[
        "rev-list",
        "--count",
        &format!("refs/heads/{branch}"),
        "--not",
        &format!("refs/heads/{configured_base}"),
    ])
    .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

fn worktree_has_changes(dir: &Path) -> Result<bool> {
    if !dir.is_dir() {
        return Ok(false);
    }
    let out = run_in_dir(dir, &["status", "--porcelain", "--untracked-files=normal"])?;
    Ok(!out.stdout.is_empty())
}

/// Add a worktree at `path`. A branch that already exists locally is checked
/// out there; any other name is created from `base`. Git creates the leaf and
/// any missing parent directories itself.
pub fn worktree_add(path: &Path, branch: &str, base: &str) -> Result<String> {
    let branch = branch.trim();
    if branch.is_empty() {
        anyhow::bail!("branch name cannot be empty");
    }
    if !is_valid_branch_name(branch) {
        anyhow::bail!("invalid branch name: {branch}");
    }
    let path = path.to_string_lossy().into_owned();
    if local_branch_exists(branch) {
        return run_combined(&["worktree", "add", &path, branch]);
    }

    let base = base.trim();
    if base.is_empty() {
        anyhow::bail!("a new branch needs a base to start from");
    }
    if !ref_exists(base) {
        anyhow::bail!("unknown base ref: {base}");
    }
    run_combined(&["worktree", "add", "--no-track", "-b", branch, &path, base])
}

/// Add a worktree at `path` on a detached HEAD, for a caller that will check
/// something out in it straight away.
pub fn worktree_add_detached(path: &Path) -> Result<String> {
    let path = path.to_string_lossy().into_owned();
    run_combined(&["worktree", "add", "--detach", &path])
}

/// Remove a worktree. Git refuses while it holds uncommitted work unless
/// `force` is set, and that refusal is worth surfacing rather than overriding.
pub fn worktree_remove(path: &Path, force: bool) -> Result<String> {
    refuse_stranding_commits(path)?;
    let path = path.to_string_lossy().into_owned();
    // Git asks status whether the worktree is clean, and a user who has it
    // leave out untracked files would lose them.
    let mut args = vec![
        "-c",
        "status.showUntrackedFiles=normal",
        "worktree",
        "remove",
    ];
    if force {
        args.push("--force");
    }
    args.push(&path);
    let out = run_combined(&args)?;
    Ok(if out.trim().is_empty() {
        format!("removed worktree {path}")
    } else {
        out
    })
}

/// Refuse to remove a detached worktree whose commits no branch or tag has:
/// nothing would lead to them any more.
fn refuse_stranding_commits(path: &Path) -> Result<()> {
    if !path.is_dir() || run_in_dir(path, &["symbolic-ref", "-q", "HEAD"]).is_ok() {
        return Ok(());
    }
    let out = run_in_dir(
        path,
        &[
            "rev-list",
            "--count",
            "HEAD",
            "--not",
            "--branches",
            "--tags",
            "--remotes",
        ],
    )?;
    let stranded = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if stranded != "0" {
        anyhow::bail!(
            "{} has {stranded} commit(s) on no branch; create a branch there first",
            path.display()
        );
    }
    Ok(())
}

/// The ignored files and folders in the checkout at `path`, which go with it
/// when it is removed. A folder ignored as a whole is named once.
pub fn ignored_entries(path: &Path) -> Vec<String> {
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    run_in_dir(path, &args)
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .split_terminator('\0')
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Merge a worktree's branch into `main` and clean up after it: push `main`,
/// remove the worktree, and delete the branch here and on the remote.
///
/// The merge runs in whichever checkout already holds `main` — git never lets
/// two worktrees share a branch, so that is never the worktree being landed.
/// Every checkout involved has to be clean before anything moves, and a
/// conflicting merge is aborted rather than left half-done, so a failure never
/// strands work. Running it again after fixing what failed carries on from
/// where it stopped.
pub fn worktree_land(path: &Path, branch: &str) -> Result<String> {
    worktree_land_with_progress(path, branch, &mut |_| {})
}

/// Same, reporting each step as it starts. A land fetches, merges, pushes and
/// then deletes twice, which against a slow remote is long enough that a
/// spinner saying only "landing worktree" reads as a hang.
pub fn worktree_land_with_progress(
    path: &Path,
    branch: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<String> {
    let configured_base = crate::preferences::base_branch();
    let configured_remote = crate::preferences::remote();
    let worktrees = worktrees()?;
    let branch = movable_branch(&worktrees, path, branch)?;
    let host = main_branch_host(&worktrees)?;
    let mut steps = Vec::new();

    // Being offline is no reason to refuse a local merge, so a failed fetch
    // only means `main` is compared against what the last fetch left behind.
    progress("fetching");
    let _ = run_in_dir(&host, &["fetch", configured_remote.as_str(), "--prune"]);
    let remote_main = format!("{configured_remote}/{configured_base}");
    if ref_exists_in(&host, &remote_main) && behind_count(&host, &remote_main)? > 0 {
        with_repo(&host, || overwrite::refuse_merging(&remote_main))?;
        run_in_dir(&host, &["merge", "--ff-only", &remote_main]).with_context(|| {
            format!("{configured_base} has diverged from {remote_main}; reconcile those first")
        })?;
        steps.push(format!("updated {configured_base} from {remote_main}"));
    }

    progress(&format!("merging {branch} into {configured_base}"));
    with_repo(&host, || overwrite::refuse_merging(&branch))?;
    match run_combined_in_dir(&host, &["merge", "--no-edit", &branch]) {
        Ok(out) => steps.push(last_line(&out, &format!("merged {branch}"))),
        Err(err) => {
            // A conflicted `main` sitting in a checkout nobody is looking at is
            // worse than not having merged at all.
            let _ = run_in_dir(&host, &["merge", "--abort"]);
            anyhow::bail!(
                "{err}\nmerge {branch} into {configured_base} by hand in {}",
                host.display()
            );
        }
    }

    if ref_exists_in(&host, &format!("{configured_base}@{{u}}")) {
        progress(&format!("pushing {configured_base}"));
        run_combined_in_dir(
            &host,
            &["push", configured_remote.as_str(), configured_base.as_str()],
        )
        .context("merged, but the push failed; push it and run this again to clean up")?;
        steps.push(format!("pushed {configured_base}"));
    }

    // The worktree has to let go of the branch before git will delete it.
    progress("removing the worktree");
    worktree_remove(path, false)?;
    steps.push(format!("removed {}", path.display()));
    run_in_dir(&host, &["branch", "-d", &branch])?;
    steps.push(format!("deleted {branch}"));

    if ref_exists_in(&host, &format!("refs/remotes/{configured_remote}/{branch}")) {
        progress(&format!("deleting {configured_remote}/{branch}"));
        // The branch is merged and pushed by this point, so a remote that
        // refuses the delete is worth a note rather than failing the whole run.
        match run_combined_in_dir(
            &host,
            &["push", configured_remote.as_str(), "--delete", &branch],
        ) {
            Ok(_) => steps.push(format!("deleted {configured_remote}/{branch}")),
            Err(err) => steps.push(format!("kept {configured_remote}/{branch}: {err}")),
        }
    }

    Ok(steps.join("; "))
}

/// Merge `main` into a worktree's branch, in the worktree itself.
///
/// This is the step before landing when `main` has moved on. Landing merges the
/// other way, so a conflict there lands in `main`; doing it here keeps both the
/// merge and any conflict in the worktree, and leaves `main` untouched whatever
/// happens. A conflict is left in place rather than aborted, because resolving
/// it is the point — finishing it completes the merge and landing is then a
/// fast-forward.
pub fn worktree_sync_main(path: &Path, branch: &str) -> Result<String> {
    worktree_sync_main_with_progress(path, branch, &mut |_| {})
}

/// Same, reporting each step as it starts. A fetch against a slow remote is
/// long enough that a spinner saying only "syncing worktree" reads as a hang.
pub fn worktree_sync_main_with_progress(
    path: &Path,
    branch: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<String> {
    let configured_remote = crate::preferences::remote();
    let worktrees = worktrees()?;
    let branch = movable_branch(&worktrees, path, branch)?;

    // Being offline is no reason to refuse a local merge, so a failed fetch
    // only means `main` is compared against what the last fetch left behind.
    progress("fetching");
    let _ = run_in_dir(path, &["fetch", configured_remote.as_str(), "--prune"]);

    let base = sync_base_ref(path)?;
    if behind_count(path, &base)? == 0 {
        return Ok(format!("{branch} is already up to date with {base}"));
    }

    progress(&format!("merging {base} into {branch}"));
    let out = with_repo(path, || overwrite::merge(&["--no-edit"], &base))?;
    Ok(last_line(&out, &format!("merged {base} into {branch}")))
}

/// Which `main` a worktree merges from. Remote-tracking refs live in the shared
/// git directory, so both candidates are visible from any worktree. The remote
/// one wins unless the local branch carries commits it does not, which is the
/// case where merging the remote would report success while leaving the branch
/// short of what the branch list says it is missing.
fn sync_base_ref(dir: &Path) -> Result<String> {
    let configured_base = crate::preferences::base_branch();
    let configured_remote = crate::preferences::remote();
    let remote_main = format!("{configured_remote}/{configured_base}");
    let local = ref_exists_in(dir, configured_base.as_str());
    let remote = ref_exists_in(dir, &remote_main);
    if !local && !remote {
        anyhow::bail!("could not find {configured_base} or {remote_main}");
    }
    if !remote {
        return Ok(configured_base.as_str().to_string());
    }
    if !local || commits_not_in(dir, &remote_main, configured_base.as_str())? == 0 {
        return Ok(remote_main);
    }
    Ok(configured_base.as_str().to_string())
}

/// How many commits `ahead_of` carries that `base` does not.
fn commits_not_in(dir: &Path, base: &str, ahead_of: &str) -> Result<u32> {
    let out = run_in_dir(dir, &["rev-list", "--count", ahead_of, "--not", base])?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .with_context(|| format!("parsing how far {ahead_of} is ahead of {base}"))
}

/// Move a worktree's branch back to the main checkout: remove the worktree and
/// check the branch out where the repository was cloned. Nothing is merged and
/// the branch keeps living — this is for carrying on with the work in one
/// place, not for finishing it.
pub fn worktree_bring_home(path: &Path, branch: &str) -> Result<String> {
    let worktrees = worktrees()?;
    let branch = movable_branch(&worktrees, path, branch)?;
    let main = worktrees
        .iter()
        .find(|worktree| worktree.is_main)
        .context("no main worktree reported")?;
    if main.has_changes {
        anyhow::bail!("commit or stash the changes in {} first", main.path);
    }
    let home = PathBuf::from(&main.path);
    with_repo(&home, || overwrite::refuse_going_to(&branch))?;

    // Git refuses to check out a branch another worktree still claims, so the
    // worktree goes first. It is clean, so a checkout that then fails costs
    // nothing beyond leaving the branch where it already was.
    worktree_remove(path, false)?;
    run_in_dir(&home, &["checkout", &branch]).with_context(|| {
        format!(
            "removed the worktree, but checking {branch} out in {} failed",
            main.path
        )
    })?;
    Ok(format!(
        "removed {}; checked out {branch} in {}",
        path.display(),
        main.path
    ))
}

/// The branch a worktree can hand over: it has to be a linked checkout, still
/// on the `expected` branch, unlocked, and holding nothing uncommitted. The
/// branch is checked because it is what the user was asked to confirm, and a
/// worktree can be switched to another one in between.
fn movable_branch(worktrees: &[Worktree], path: &Path, expected: &str) -> Result<String> {
    let configured_base = crate::preferences::base_branch();
    let source = worktrees
        .iter()
        .find(|worktree| same_dir(Path::new(&worktree.path), path))
        .with_context(|| format!("{} is not a worktree of this repository", path.display()))?;
    if source.is_main {
        anyhow::bail!("the main checkout has no branch to hand over");
    }
    if source.locked.is_some() {
        anyhow::bail!("{} is locked", source.label());
    }
    let branch = source
        .branch
        .clone()
        .context("a detached worktree has no branch to hand over")?;
    if branch == configured_base.as_str() {
        anyhow::bail!("{configured_base} is not a branch to move off a worktree");
    }
    if branch != expected {
        anyhow::bail!("{} is on {branch} now, not {expected}", source.dir_name());
    }
    if source.has_changes {
        anyhow::bail!("commit or discard the changes in {branch} first");
    }
    Ok(branch)
}

/// The checkout a merge into `main` runs in: whichever worktree already holds
/// it, or the main worktree with `main` checked out into it when none does.
fn main_branch_host(worktrees: &[Worktree]) -> Result<PathBuf> {
    let configured_base = crate::preferences::base_branch();
    if let Some(host) = worktrees
        .iter()
        .find(|worktree| worktree.branch.as_deref() == Some(configured_base.as_str()))
    {
        if host.has_changes {
            anyhow::bail!("commit or stash the changes in {} first", host.path);
        }
        return Ok(PathBuf::from(&host.path));
    }

    let main = worktrees
        .iter()
        .find(|worktree| worktree.is_main)
        .context("no main worktree reported")?;
    if main.has_changes {
        anyhow::bail!("commit or stash the changes in {} first", main.path);
    }
    let dir = PathBuf::from(&main.path);
    let args = [
        "checkout",
        "--no-overwrite-ignore",
        configured_base.as_str(),
    ];
    run_in_dir(&dir, &args).with_context(|| format!("no checkout holds {configured_base}"))?;
    Ok(dir)
}

/// Forget worktrees whose directories are gone.
pub fn worktree_prune() -> Result<String> {
    let out = run_combined(&["worktree", "prune", "-v"])?;
    Ok(if out.trim().is_empty() {
        "nothing to prune".to_string()
    } else {
        out
    })
}

/// Where a worktree for `branch` goes by default: a sibling of the main
/// worktree, named after it, so the repository never contains a checkout of
/// itself and one terrarium profile per worktree stays possible.
pub fn default_worktree_path(main_worktree: &Path, branch: &str) -> PathBuf {
    let name = main_worktree
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "repo".to_string());
    let parent = main_worktree
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    parent
        .join(format!("{name}.worktrees"))
        .join(worktree_slug(branch))
}

/// Directory name for a branch: `feat/x` becomes `feat-x`, and anything a path
/// component should not carry is folded into a dash.
pub fn worktree_slug(branch: &str) -> String {
    let mut slug = String::with_capacity(branch.len());
    for ch in branch.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
            slug.push(ch);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches(['-', '.']).to_string();
    if slug.is_empty() {
        "worktree".to_string()
    } else {
        slug
    }
}

/// The ref a new branch should start from: the remote's main branch when it is
/// known, which is what the branch flows already assume.
pub fn preferred_base_ref() -> String {
    let configured_base = crate::preferences::base_branch();
    let configured_remote = crate::preferences::remote();
    let remote_main = format!("{configured_remote}/{configured_base}");
    if ref_exists(&remote_main) {
        remote_main
    } else {
        configured_base.as_str().to_string()
    }
}

/// Compare two directories, allowing for one side being reached through a
/// symlink — a workspace of symlinked repositories is the normal case.
///
/// Each directory is resolved once and remembered: the workspace tree compares
/// every checkout with every session and worktree several times a frame, and a
/// `canonicalize` per comparison was a stack of system calls each time. What
/// is remembered is forgotten by [`forget_resolved_dirs`] whenever the
/// checkouts are listed again.
pub fn same_dir(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (resolved_dir(a), resolved_dir(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Directories resolved so far, by how they were spelled.
static RESOLVED_DIRS: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, PathBuf>>> =
    std::sync::Mutex::new(None);

/// More than this many spellings remembered, and the memory starts over.
const MAX_RESOLVED_DIRS: usize = 1024;

/// `path` with its symlinks resolved, from memory when it has been resolved
/// before. A path that does not resolve is not remembered: it may exist by the
/// next time it is asked about.
fn resolved_dir(path: &Path) -> Option<PathBuf> {
    let mut memory = RESOLVED_DIRS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = memory.get_or_insert_with(Default::default);
    if let Some(resolved) = known.get(path) {
        return Some(resolved.clone());
    }
    let resolved = path.canonicalize().ok()?;
    if known.len() >= MAX_RESOLVED_DIRS {
        known.clear();
    }
    known.insert(path.to_path_buf(), resolved.clone());
    Some(resolved)
}

/// Forget every directory [`same_dir`] has resolved, for when checkouts may
/// have come, gone or moved: after a refresh lists them again.
pub fn forget_resolved_dirs() {
    let mut memory = RESOLVED_DIRS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *memory = None;
}

fn ref_exists_in(dir: &Path, name: &str) -> bool {
    run_in_dir(dir, &["rev-parse", "--verify", "--quiet", name]).is_ok()
}

/// How many commits `ahead_of` carries that this checkout's HEAD does not.
fn behind_count(dir: &Path, ahead_of: &str) -> Result<u32> {
    let out = run_in_dir(dir, &["rev-list", "--count", ahead_of, "--not", "HEAD"])?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .context("parsing how far behind its remote main is")
}

/// Git's own last word on what it did, for a status line with room for one
/// short phrase per step.
fn last_line(output: &str, fallback: &str) -> String {
    output
        .lines()
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or(fallback)
        .trim()
        .to_string()
}

fn local_branch_exists(branch: &str) -> bool {
    ref_exists(&format!("refs/heads/{branch}"))
}

fn ref_exists(name: &str) -> bool {
    run(&["rev-parse", "--verify", "--quiet", name]).is_ok()
}

fn is_valid_branch_name(branch: &str) -> bool {
    run(&["check-ref-format", "--branch", branch]).is_ok()
}

/// Parse `git worktree list --porcelain`: blank-line separated records, each
/// starting with `worktree <path>`. The first record is the main worktree.
pub fn parse_worktree_list(porcelain: &str) -> Vec<Worktree> {
    let mut worktrees: Vec<Worktree> = Vec::new();
    for line in porcelain.lines() {
        let line = line.trim_end();
        let (key, value) = match line.split_once(' ') {
            Some((key, value)) => (key, value.trim()),
            None => (line, ""),
        };
        match key {
            "worktree" => {
                if value.is_empty() {
                    continue;
                }
                worktrees.push(Worktree {
                    path: value.to_string(),
                    branch: None,
                    head: String::new(),
                    is_main: worktrees.is_empty(),
                    bare: false,
                    locked: None,
                    prunable: None,
                    has_changes: false,
                    unmerged: None,
                });
            }
            "HEAD" => {
                if let Some(current) = worktrees.last_mut() {
                    current.head = value.to_string();
                }
            }
            "branch" => {
                if let Some(current) = worktrees.last_mut() {
                    current.branch = Some(short_branch_name(value));
                }
            }
            "detached" => {
                if let Some(current) = worktrees.last_mut() {
                    current.branch = None;
                }
            }
            "bare" => {
                if let Some(current) = worktrees.last_mut() {
                    current.bare = true;
                }
            }
            "locked" => {
                if let Some(current) = worktrees.last_mut() {
                    current.locked = Some(value.to_string());
                }
            }
            "prunable" => {
                if let Some(current) = worktrees.last_mut() {
                    current.prunable = Some(value.to_string());
                }
            }
            _ => {}
        }
    }
    worktrees
}

fn short_branch_name(refname: &str) -> String {
    refname
        .strip_prefix("refs/heads/")
        .unwrap_or(refname)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
worktree /repo
HEAD e6b8e0af7c208f06fafa41ec712a0bd4dd8a8045
branch refs/heads/main

worktree /repo.worktrees/detached
HEAD e6b8e0af7c208f06fafa41ec712a0bd4dd8a8045
detached

worktree /repo.worktrees/feature
HEAD abc1230000000000000000000000000000000000
branch refs/heads/feat/x

worktree /repo.worktrees/held
HEAD abc1230000000000000000000000000000000000
branch refs/heads/held
locked busy building

worktree /repo.worktrees/gone
HEAD abc1230000000000000000000000000000000000
branch refs/heads/gone
prunable gitdir file points to non-existent location
";

    #[test]
    fn parses_every_record_in_order() {
        let worktrees = parse_worktree_list(SAMPLE);
        let paths: Vec<_> = worktrees.iter().map(|w| w.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/repo",
                "/repo.worktrees/detached",
                "/repo.worktrees/feature",
                "/repo.worktrees/held",
                "/repo.worktrees/gone",
            ]
        );
    }

    #[test]
    fn only_the_first_record_is_the_main_worktree() {
        let worktrees = parse_worktree_list(SAMPLE);
        assert!(worktrees[0].is_main);
        assert!(worktrees[1..].iter().all(|worktree| !worktree.is_main));
    }

    #[test]
    fn branch_names_lose_their_ref_prefix() {
        let worktrees = parse_worktree_list(SAMPLE);
        assert_eq!(worktrees[0].branch.as_deref(), Some("main"));
        assert_eq!(worktrees[2].branch.as_deref(), Some("feat/x"));
    }

    #[test]
    fn a_detached_worktree_has_no_branch_and_falls_back_to_its_directory() {
        let worktrees = parse_worktree_list(SAMPLE);
        assert_eq!(worktrees[1].branch, None);
        assert_eq!(worktrees[1].label(), "detached");
    }

    #[test]
    fn lock_and_prune_reasons_are_kept() {
        let worktrees = parse_worktree_list(SAMPLE);
        assert_eq!(worktrees[3].locked.as_deref(), Some("busy building"));
        assert_eq!(
            worktrees[4].prunable.as_deref(),
            Some("gitdir file points to non-existent location")
        );
        assert!(worktrees[2].locked.is_none());
        assert!(worktrees[2].prunable.is_none());
    }

    #[test]
    fn a_lock_without_a_reason_still_reads_as_locked() {
        let worktrees =
            parse_worktree_list("worktree /repo\nHEAD abc\nbranch refs/heads/x\nlocked");
        assert_eq!(worktrees[0].locked.as_deref(), Some(""));
    }

    #[test]
    fn a_bare_repository_record_is_marked_bare() {
        let worktrees = parse_worktree_list("worktree /repo.git\nbare");
        assert!(worktrees[0].bare);
        assert!(worktrees[0].head.is_empty());
        assert_eq!(worktrees[0].branch, None);
    }

    #[test]
    fn empty_output_is_no_worktrees() {
        assert!(parse_worktree_list("").is_empty());
        assert!(parse_worktree_list("\n\n").is_empty());
    }

    #[test]
    fn slugs_are_path_safe_and_readable() {
        assert_eq!(worktree_slug("feat/x"), "feat-x");
        assert_eq!(
            worktree_slug("feature/JIRA-42_thing"),
            "feature-JIRA-42_thing"
        );
        assert_eq!(worktree_slug("release/1.2.3"), "release-1.2.3");
        assert_eq!(worktree_slug("a//b"), "a-b", "runs collapse to one dash");
        assert_eq!(worktree_slug("/leading/"), "leading");
        assert_eq!(worktree_slug("..."), "worktree", "never an empty component");
        assert_eq!(worktree_slug("with space"), "with-space");
    }

    #[test]
    fn the_default_path_is_a_sibling_of_the_main_worktree() {
        assert_eq!(
            default_worktree_path(Path::new("/Users/me/dev/lg"), "feat/x"),
            Path::new("/Users/me/dev/lg.worktrees/feat-x")
        );
    }

    #[test]
    fn the_default_path_survives_a_repository_at_the_filesystem_root() {
        assert_eq!(
            default_worktree_path(Path::new("/repo"), "main"),
            Path::new("/repo.worktrees/main")
        );
    }

    #[test]
    fn a_missing_directory_is_only_reported_when_git_calls_it_prunable() {
        let present = Worktree {
            path: "/repo".into(),
            branch: Some("main".into()),
            head: "abc".into(),
            is_main: true,
            bare: false,
            locked: None,
            prunable: None,
            has_changes: false,
            unmerged: None,
        };
        assert!(!present.is_missing());

        let gone = Worktree {
            path: "/repo.worktrees/gone".into(),
            prunable: Some("gitdir file points to non-existent location".into()),
            ..present
        };
        assert!(gone.is_missing());
    }
}
