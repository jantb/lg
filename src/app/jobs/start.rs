//! Starting a background job, and deferring the ones that can wait.

use std::time::{Duration, Instant};

use crate::{
    config::{BACKGROUND_FETCH_INTERVAL_SECS, COMMIT_LIST_LIMIT, is_protected_branch_name},
    state::{
        AppState, CommitLogJob, CommitLogMsg, DiffJob, DiffMsg, DiffSource, FetchJob, FetchMsg,
        ReadsCheckout, RefreshJob, RefreshMsg, RefreshScope, ReleaseStatusJob, ReleaseStatusMsg,
        let_reader_go,
    },
};

use super::super::{
    App, git_job_running, load_diff_text, refresh_snapshot, selected_commit_ref,
    selected_diff_source,
};

impl App {
    /// Point lg at `dir`: git commands, the file watcher and every per-checkout
    /// piece of state follow it. Used for nested repositories and worktrees
    /// alike, so switching between them is one code path.
    pub(in crate::app) fn switch_to_repository(&mut self, dir: &std::path::Path, label: &str) {
        crate::git::set_active_repo(dir);

        // A failed watcher only costs automatic refreshes, so the switch still
        // goes through — but say so, because staleness is otherwise silent.
        let watch_error = match crate::app::refresh::watch_repo(dir) {
            Ok((watcher, events, roots)) => {
                self.file_watcher = watcher;
                self.file_events = events;
                self.watch_roots = roots;
                // Whatever was waiting was about the checkout being left.
                self.file_batch = Default::default();
                None
            }
            Err(err) => Some(err.to_string()),
        };

        // Only a checkout becomes the repository lg is showing. The workspace
        // row can be a plain folder, and claiming that as a checkout would
        // have the panels — and the periodic fetch — question a directory git
        // knows nothing about until the next refresh corrected it.
        self.state.repo_root = crate::git::repo_root_at(dir);
        self.clear_release_status(None);
        self.state.nested_repo_detail_path = None;
        self.state.nested_repo_branches.clear();
        self.state.nested_repo_remote_branches.clear();
        // The commit list is still the old checkout's; a branch of the same
        // name here must not pass for it already being loaded.
        self.state.commits_ref = None;
        match watch_error {
            Some(err) => self
                .state
                .set_status(format!("selected {label}; file watch failed: {err}"), true),
            None => self.state.set_status(format!("selected {label}"), false),
        }
        self.start_refresh(true);
    }

    pub(in crate::app) fn start_refresh(&mut self, refresh_diff: bool) {
        self.start_refresh_with_status(refresh_diff, true);
    }

    /// Read again what `scope` covers, and the diff beside it, after a job
    /// that can have changed that much.
    pub(in crate::app) fn start_refresh_reading(&mut self, scope: RefreshScope) {
        self.start_scoped_refresh(scope, Vec::new(), true, true);
    }

    pub(in crate::app) fn start_refresh_with_status(
        &mut self,
        refresh_diff: bool,
        show_status: bool,
    ) {
        self.start_scoped_refresh(
            RefreshScope::Workspace,
            Vec::new(),
            refresh_diff,
            show_status,
        );
    }

    /// Start a refresh that reads what `scope` covers. One already running
    /// gets another queued behind it, as wide as the widest asked for since.
    /// `changed` are the files a [`RefreshScope::Files`] refresh is for.
    pub(in crate::app) fn start_scoped_refresh(
        &mut self,
        scope: RefreshScope,
        changed: Vec<std::path::PathBuf>,
        refresh_diff: bool,
        show_status: bool,
    ) {
        if let Some(mut stale) = self
            .state
            .refresh_job
            .take_if(|job| !job.is_for_current_checkout())
        {
            // It reads the checkout lg has just left, and so does whatever was
            // queued behind it; neither is worth waiting for.
            let_reader_go(stale.handle.take());
            self.state.refresh_pending = None;
            self.state.refresh_pending_diff = false;
            self.state.refresh_pending_changed.clear();
        }
        if let Some(job) = self.state.refresh_job.as_mut() {
            job.refresh_diff |= refresh_diff;
            self.state.refresh_pending_changed = match self.state.refresh_pending {
                None => changed,
                Some(_) => changed_together(
                    std::mem::take(&mut self.state.refresh_pending_changed),
                    changed,
                ),
            };
            self.state.refresh_pending = self.state.refresh_pending.max(Some(scope));
            self.state.refresh_pending_diff |= refresh_diff;
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let workspace_root = self.state.workspace_root.clone();
        let handle = crate::git::spawn_pinned(move || {
            let _ = tx.send(RefreshMsg::Done(Box::new(refresh_snapshot(
                workspace_root,
                scope,
                &changed,
            ))));
        });
        self.state.refresh_job = Some(RefreshJob {
            rx,
            handle: Some(handle),
            spinner: 0,
            refresh_diff,
            scope,
            checkout: crate::git::repo_dir(),
        });
        if show_status {
            self.state.set_status("refreshing\u{2026}", false);
        }
    }

    pub(in crate::app) fn start_fetch(&mut self) {
        // A plain directory has nothing to fetch, and the periodic fetch would
        // turn that into a failure banner every few minutes.
        if self.state.repo_root.is_none() {
            return;
        }
        if git_job_running(&self.state) {
            return;
        }
        self.last_fetch_started = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = crate::git::spawn_pinned(move || {
            let _ = tx.send(match crate::git::fetch_updates() {
                Ok(crate::git::FetchOutcome::Fetched(s)) => FetchMsg::Done(s),
                Ok(crate::git::FetchOutcome::NoRemotes) => FetchMsg::NoRemotes,
                Err(e) => FetchMsg::Error(e.to_string()),
            });
        });
        self.state.fetch_job = Some(FetchJob {
            rx,
            handle: Some(handle),
            spinner: 0,
        });
    }

    pub(in crate::app) fn maybe_start_periodic_fetch(&mut self) {
        if self.last_fetch_started.elapsed() >= Duration::from_secs(BACKGROUND_FETCH_INTERVAL_SECS)
        {
            self.start_fetch();
        }
    }

    pub(in crate::app) fn defer_release_status_job(&mut self) {
        if let Some(mut job) = self.state.release_status_job.take() {
            let_reader_go(job.handle.take());
        }
    }

    pub(in crate::app) fn start_diff_job(&mut self, force: bool) {
        load_selected_diff(&mut self.state, force);
    }

    pub(in crate::app) fn sync_commit_log_to_selection(&mut self) {
        let Some(branch) = selected_commit_ref(&self.state) else {
            return;
        };
        self.start_commit_log_job(branch);
    }

    fn start_commit_log_job(&mut self, branch: String) {
        if self.state.commits_ref.as_deref() == Some(branch.as_str()) {
            return;
        }
        if self
            .state
            .commit_log_job
            .as_ref()
            .is_some_and(|job| job.branch == branch && job.is_for_current_checkout())
        {
            return;
        }

        let (tx, rx) = std::sync::mpsc::channel();
        let thread_branch = branch.clone();
        let handle = crate::git::spawn_pinned(move || {
            match crate::git::list_commits_for_ref(&thread_branch, COMMIT_LIST_LIMIT) {
                Ok(commits) => {
                    let _ = tx.send(CommitLogMsg::Done {
                        branch: thread_branch,
                        commits,
                    });
                }
                Err(e) => {
                    let _ = tx.send(CommitLogMsg::Error {
                        branch: thread_branch,
                        message: e.to_string(),
                    });
                }
            }
        });

        self.state.commits_ref = Some(branch.clone());
        self.state.commits.clear();
        self.state.commits_list.idx = 0;
        self.state.commit_log_job = Some(CommitLogJob {
            rx,
            handle: Some(handle),
            spinner: 0,
            branch,
            checkout: crate::git::repo_dir(),
        });
    }

    /// Drop any deployment status and stop the job that was producing it.
    /// `checked` is the branch the now-empty status stands for, so a later sync
    /// can tell "nothing to report for this branch" from "not looked at yet".
    pub(in crate::app) fn clear_release_status(&mut self, checked: Option<String>) {
        self.state.current_branch_releases = Default::default();
        self.state.current_branch_releases_ref = checked;
        self.defer_release_status_job();
    }

    pub(in crate::app) fn sync_release_status_to_branch(&mut self) {
        let Some(branch) = self.state.branch.clone() else {
            self.clear_release_status(None);
            return;
        };
        if !self.state.flow_available() {
            self.clear_release_status(None);
            return;
        }
        if is_protected_branch_name(&branch) {
            self.clear_release_status(Some(branch));
            return;
        }
        if self.state.current_branch_releases_ref.as_deref() == Some(branch.as_str()) {
            return;
        }
        if self
            .state
            .release_status_job
            .as_ref()
            .is_some_and(|job| job.branch == branch)
        {
            return;
        }

        self.state.current_branch_releases = Default::default();
        self.state.current_branch_releases_ref = None;
        let (tx, rx) = std::sync::mpsc::channel();
        let thread_branch = branch.clone();
        let handle = crate::git::spawn_pinned(move || {
            match crate::git::branch_release_status(&thread_branch) {
                Ok(status) => {
                    let _ = tx.send(ReleaseStatusMsg::Done {
                        branch: thread_branch,
                        status,
                    });
                }
                Err(e) => {
                    let _ = tx.send(ReleaseStatusMsg::Error {
                        branch: thread_branch,
                        message: e.to_string(),
                    });
                }
            }
        });
        self.state.release_status_job = Some(ReleaseStatusJob {
            rx,
            handle: Some(handle),
            spinner: 0,
            branch,
        });
    }
}

/// Read the diff for what is selected, unless it is already shown or being
/// read; `force` reads it again even then, for a change since.
pub(super) fn load_selected_diff(state: &mut AppState, force: bool) {
    let source = selected_diff_source(state);
    if source != state.diff_source {
        state.diff_trail.clear();
        state.diff_arrival = None;
    }
    load_diff(state, source, force);
}

/// Show `place` in the main pane, and give the pane the keys.
pub(in crate::app) fn show_in_main(state: &mut AppState, place: crate::state::DiffPlace) {
    state.focus = crate::state::Pane::Main;
    let source = place.source.clone();
    state.diff_arrival = Some(place);
    load_diff(state, source, false);
}

fn load_diff(state: &mut AppState, source: DiffSource, force: bool) {
    let same_source = source == state.diff_source;
    if !force && same_source {
        return;
    }
    if let Some(job) = state
        .diff_job
        .as_mut()
        .filter(|job| job.source == source && job.is_for_current_checkout())
    {
        job.read_again |= force;
        return;
    }
    state.diff_source = source.clone();
    // Reloading what is already on screen leaves it there until the new
    // text arrives. The pane holds the last answer for this selection, and
    // blanking it would flash a placeholder and throw the scroll position
    // away on every refresh — which is once per file event, and a busy
    // worktree produces those all day.
    if !same_source {
        state.diff_offset = 0;
        state.diff_hunk = crate::state::HunkCursor::default();
        state.line_pick = None;
        state.log_commit = 0;
        state.set_diff_text(if matches!(source, DiffSource::None) {
            String::new()
        } else if source.lists_commits() {
            "loading log...".to_string()
        } else {
            "loading diff...".to_string()
        });
    }
    if matches!(source, DiffSource::None) {
        if let Some(mut job) = state.diff_job.take() {
            let_reader_go(job.handle.take());
        }
        return;
    }
    // Cap in-flight diff workers to one. When the running job finishes,
    // drain_diff_job re-triggers for the latest selection. Without this
    // bound, fast scrolling spawns one OS thread + git subprocess per key
    // press; if scrolling outpaces git show, threads pile up and an
    // eventual std::thread::spawn failure aborts the process.
    if state.diff_job.is_some() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let thread_source = source.clone();
    let checkout = state.repo_root.is_some();
    let spawn_result = std::thread::Builder::new()
        .name("lg-diff".into())
        .spawn(move || {
            let text = load_diff_text(&thread_source, checkout);
            let _ = tx.send(DiffMsg::Done {
                source: thread_source,
                text,
            });
        });
    match spawn_result {
        Ok(handle) => {
            state.diff_job = Some(DiffJob {
                rx,
                handle: Some(handle),
                spinner: 0,
                source,
                checkout: crate::git::repo_dir(),
                read_again: false,
            });
        }
        Err(err) => {
            state.set_status(format!("diff worker spawn failed: {err}"), true);
        }
    }
}

/// The files two refresh requests are for, taken together. Either one not
/// saying which means the whole status is read, and so does a list too long
/// to be worth checking.
fn changed_together(
    mut queued: Vec<std::path::PathBuf>,
    more: Vec<std::path::PathBuf>,
) -> Vec<std::path::PathBuf> {
    if queued.is_empty() || more.is_empty() {
        return Vec::new();
    }
    queued.extend(more);
    if queued.len() > crate::app::watch::MAX_CHECKED_PATHS {
        queued.clear();
    }
    queued
}
