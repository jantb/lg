//! Keeping the Commits pane's list the one that is wanted: the selected
//! branch's, as far back as it has been scrolled, or what a filter finds.

use super::take_finished_here;
use crate::app::selected_commit_ref;
use crate::state::{AppState, CommitLogJob, CommitLogMsg, let_reader_go};

/// Read the commits the pane should show, unless it has them already or they
/// are being read.
pub(in crate::app) fn sync_commit_log(state: &mut AppState) {
    let Some(reference) = selected_commit_ref(state) else {
        return;
    };
    let query = state.wanted_commits(&reference);
    let other_branch = state.commits_ref.as_deref() != Some(reference.as_str());
    if !other_branch
        && (state.commits_read.as_ref() == Some(&query)
            // One search or longer list at a time: what is wanted is looked at
            // again when the one running is done.
            || state
                .commit_log_job
                .as_ref()
                .is_some_and(crate::state::ReadsCheckout::is_for_current_checkout))
    {
        return;
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let thread_query = query.clone();
    let handle = crate::git::spawn_pinned(move || {
        let _ = tx.send(match crate::git::find_commits(&thread_query) {
            Ok(commits) => CommitLogMsg::Done(commits),
            Err(err) => CommitLogMsg::Error(err.to_string()),
        });
    });

    if other_branch {
        state.commits_ref = Some(reference);
        state.commits_read = None;
        state.commits.clear();
        state.commits_list.idx = 0;
    }
    state.commit_log_job = Some(CommitLogJob {
        rx,
        handle: Some(handle),
        spinner: 0,
        query,
        checkout: crate::git::repo_dir(),
    });
}

pub(in crate::app) fn take_in_commit_log(state: &mut AppState) {
    let Some((mut job, read)) = take_finished_here(&mut state.commit_log_job) else {
        return;
    };
    let_reader_go(job.handle.take());
    let reference = job.query.reference.clone();
    if state.commits_ref.as_deref() != Some(reference.as_str()) {
        return;
    }
    let Some(msg) = read else {
        // The log of a branch in the checkout lg has left; read the one shown
        // here instead.
        state.commits_ref = None;
        sync_commit_log(state);
        return;
    };
    match msg {
        Err(stopped) => {
            state.commits_read = Some(job.query);
            state.set_status(stopped, true);
        }
        Ok(CommitLogMsg::Done(commits)) => {
            let selected = state.selected_items();
            state.commits = commits;
            state.commits_read = Some(job.query);
            state.reselect(&selected);
            sync_commit_log(state);
        }
        Ok(CommitLogMsg::Error(message)) => {
            state.commits.clear();
            state.commits_list.idx = 0;
            state.commits_read = Some(job.query);
            state.set_status(format!("git log {reference} failed: {message}"), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Pane;
    use std::process::Command;

    /// A repository with more commits than lg reads at first.
    fn long_history(count: usize) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str], input: &str| {
            use std::io::Write;
            let mut child = Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .stdin(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            assert!(child.wait().unwrap().success());
        };
        git(&["init", "-q", "-b", "main"], "");
        let commits: String = (1..=count)
            .map(|n| {
                let message = format!("change number {n}.");
                format!(
                    "commit refs/heads/main\ncommitter Ada <ada@example.com> {} +0000\ndata {}\n{message}\n",
                    1_700_000_000 + n,
                    message.len()
                )
            })
            .collect();
        git(&["fast-import", "--quiet"], &commits);
        dir
    }

    fn read_commits(state: &mut AppState) {
        sync_commit_log(state);
        while state.commit_log_job.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(2));
            take_in_commit_log(state);
        }
    }

    fn shown(state: &AppState) -> Vec<&str> {
        state
            .filtered_rows(Pane::Commits)
            .unwrap_or_else(|| (0..state.commits.len()).collect())
            .into_iter()
            .map(|at| state.commits[at].subject.as_str())
            .collect()
    }

    #[test]
    fn going_down_the_list_reads_all_of_a_long_history() {
        let dir = long_history(950);
        crate::git::with_repo(dir.path(), || {
            let mut state = AppState::new();
            state.branch = Some("main".into());
            state.focus = Pane::Commits;
            read_commits(&mut state);
            assert_ne!(shown(&state).last(), Some(&"change number 1."));

            let mut rounds = 0;
            loop {
                state.commits_list.idx = state.commits.len() - 1;
                let selected = state.commits[state.commits_list.idx].sha.clone();
                if !state.want_older_commits() {
                    break;
                }
                read_commits(&mut state);
                assert_eq!(
                    state.commits[state.commits_list.idx].sha, selected,
                    "the selection stays on its commit"
                );
                rounds += 1;
                assert!(rounds < 20, "reading older commits comes to an end");
            }
            assert_eq!(shown(&state).last(), Some(&"change number 1."));
        });
    }

    #[test]
    fn a_filter_finds_commits_far_behind_the_ones_read() {
        let dir = long_history(950);
        crate::git::with_repo(dir.path(), || {
            let mut state = AppState::new();
            state.branch = Some("main".into());
            state.focus = Pane::Commits;
            read_commits(&mut state);
            let newest = state.commits[0].sha.clone();

            state.commits_filter.text.set("NUMBER 7.");
            read_commits(&mut state);
            assert_eq!(shown(&state), ["change number 7."]);

            let full = crate::git::full_sha(&state.commits[0].sha).unwrap();
            state.commits_filter.text.set(full);
            read_commits(&mut state);
            assert_eq!(shown(&state), ["change number 7."]);

            state.commits_filter.clear();
            read_commits(&mut state);
            assert_eq!(state.commits[0].sha, newest);
            assert!(state.commits.len() > 100);
        });
    }
}
