//! What the workspace keys do to the selected row.

use crate::{
    git::Worktree,
    state::{
        AppState, BranchView, CommitDraft, NestedDetailJob, NestedDetailMsg, Poll, poll_once,
        stopped_unexpectedly,
    },
};

use super::tree::{
    NestedRepoTreeRow, restore_selection, selected_tree_row, selection_anchor,
    tree_idx_for_repo_path,
};

pub(crate) fn activate_selected_repository_row(state: &mut AppState) -> bool {
    match selected_tree_row(state) {
        Some(NestedRepoTreeRow::Worktree { wt_idx }) => activate_worktree_row(state, wt_idx),
        Some(NestedRepoTreeRow::Root) => {
            state.pending_action = Some(crate::state::PendingAction::SwitchRepository {
                target: crate::state::RepoTarget::Workspace,
            });
            true
        }
        Some(NestedRepoTreeRow::Repo { repo_idx }) => {
            let Some(path) = state
                .nested_repositories
                .get(repo_idx)
                .map(|repo| repo.path.clone())
            else {
                return false;
            };
            state.pending_action = Some(crate::state::PendingAction::SwitchRepository {
                target: crate::state::RepoTarget::Nested(path.clone()),
            });
            if state.nested_repo_detail_path.as_deref() == Some(path.as_str()) {
                state.nested_repo_tree_idx = tree_idx_for_repo_path(state, &path).unwrap_or(0);
            } else {
                open_nested_repo_detail(state, path);
            }
            true
        }
        Some(NestedRepoTreeRow::CommitDraft { draft_idx }) => {
            open_commit_draft(state, draft_idx);
            true
        }
        _ => false,
    }
}

/// Bring the commit modal back over the message being written, or written,
/// in the background. A draft belonging to another checkout brings lg over
/// to that checkout first: the modal commits where it is pointed, so opening
/// a message must move the repository under it too.
pub(super) fn open_commit_draft(state: &mut AppState, draft_idx: usize) {
    let Some(draft) = state.commit_drafts.get(draft_idx) else {
        return;
    };
    let dir = draft.dir.clone();
    if crate::session::same_dir(
        std::path::Path::new(&dir),
        std::path::Path::new(&state.commit_dir()),
    ) {
        state.open_commit_modal();
        return;
    }
    state.pending_action = Some(crate::state::PendingAction::SwitchRepository {
        target: crate::state::RepoTarget::Path(std::path::PathBuf::from(dir)),
    });
    // The switch lands before the next draw, and with it the draft becomes
    // this checkout's. The editor is emptied on the way: whatever was typed
    // belonged to the checkout being left, and carrying it over is the very
    // mix-up the per-checkout drafts are there to prevent. A draft that has
    // finished puts its message in; one still being written leaves the
    // editor to the generation.
    state.modal = crate::state::Modal::Commit;
    let finished = (!state.commit_drafts[draft_idx].generating())
        .then(|| state.drop_draft(draft_idx))
        .flatten();
    state.commit_message = finished.map(|draft| draft.text).unwrap_or_default();
    state.commit_cursor = state.commit_message.chars().count();
    state.commit_scroll_offset = 0;
    state.commit_files_scroll = 0;
}

/// Start a session of `kind` in the selected checkout, or show the agent
/// already running there. One agent of each kind per checkout, so this is also
/// how you get back to an agent you left. A terminal is started every time it
/// is asked for: a checkout can hold as many shells as there is work to run in
/// them, and the one already open is a row away in the tree.
pub(crate) fn start_session_for_selection(
    state: &mut AppState,
    kind: crate::session::SessionKind,
    sandboxed: bool,
) {
    let Some((path, label)) = selected_checkout(state) else {
        state.set_status("select a repository or worktree first", false);
        return;
    };
    if let Some(id) = kind
        .is_agent()
        .then(|| {
            state
                .sessions
                .for_dir_kind(std::path::Path::new(&path), kind)
        })
        .flatten()
    {
        state.show_session(id);
        state.session_capture = true;
        return;
    }
    state.pending_action = Some(crate::state::PendingAction::StartSession {
        path,
        label,
        sandboxed,
        kind,
        prompt: None,
    });
}

/// What to call the checkout the tree has selected, for a prompt that has to
/// say where a session is about to land.
pub(crate) fn selected_checkout_label(state: &AppState) -> Option<String> {
    selected_checkout(state).map(|(_, label)| label)
}

/// The checkout a row stands for: where it is, and what to call it.
pub(crate) fn selected_checkout(state: &AppState) -> Option<(String, String)> {
    match selected_tree_row(state)? {
        NestedRepoTreeRow::Session { id } => {
            let session = state.sessions.get(id)?;
            Some((
                session.cwd.to_string_lossy().into_owned(),
                session.label.clone(),
            ))
        }
        NestedRepoTreeRow::CommitDraft { draft_idx } => {
            let dir = state.commit_drafts.get(draft_idx)?.dir.clone();
            let label = dir_name(&dir).to_string();
            Some((dir, label))
        }
        NestedRepoTreeRow::Worktree { wt_idx } => {
            let worktree = state.worktrees.get(wt_idx)?;
            Some((worktree.path.clone(), worktree.label()))
        }
        NestedRepoTreeRow::Root => {
            let path = state
                .workspace_root
                .clone()
                .or_else(|| state.repo_root.clone())?;
            let label = state
                .branch
                .clone()
                .unwrap_or_else(|| dir_name(&path).to_string());
            Some((path, label))
        }
        NestedRepoTreeRow::Repo { repo_idx }
        | NestedRepoTreeRow::Branch { repo_idx, .. }
        | NestedRepoTreeRow::Remote { repo_idx, .. } => {
            let root = state.workspace_root.as_ref().or(state.repo_root.as_ref())?;
            let repo = state.nested_repositories.get(repo_idx)?;
            let path = std::path::Path::new(root)
                .join(&repo.path)
                .to_string_lossy()
                .into_owned();
            let label = repo
                .branch
                .clone()
                .unwrap_or_else(|| dir_name(&repo.path).to_string());
            Some((path, label))
        }
    }
}

fn dir_name(path: &str) -> &str {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
}

/// Whether the selected row stands for a folder that is not a repository yet
/// — the only thing `git init` has to work on.
pub(crate) fn init_available(state: &AppState) -> bool {
    selected_checkout(state)
        .is_some_and(|(path, _)| !inside_a_work_tree(std::path::Path::new(&path)))
}

/// Looks for the `.git` that git itself would find, rather than asking git:
/// the menu checks this on every frame it is drawn.
fn inside_a_work_tree(path: &std::path::Path) -> bool {
    path.ancestors().any(|dir| dir.join(".git").exists())
}

/// Make the selected folder a repository. In practice that is the workspace
/// row of a plain directory: every other row already stands for a checkout.
pub(super) fn init_selected_checkout(state: &mut AppState) {
    let Some((path, label)) = selected_checkout(state) else {
        state.set_status("select a folder to initialize", false);
        return;
    };
    if crate::git::repo_root_at(std::path::Path::new(&path)).is_some() {
        state.set_status(format!("{label} is already a git repository"), false);
        return;
    }
    state.pending_action = Some(crate::state::PendingAction::InitRepository { path });
}

/// Open the new-worktree form for the active repository.
pub(crate) fn open_new_worktree_form(state: &mut AppState) {
    if state.repo_root.is_none() && state.worktrees.is_empty() {
        state.set_status("no repository to add a worktree to", true);
        return;
    }
    state.open_worktree_modal(crate::git::preferred_base_ref());
}

/// Remove the selected worktree, or forget one whose directory is already
/// gone. The main worktree cannot be removed — git refuses that. Removing the
/// checkout lg is showing is fine: the removal moves lg to the main checkout
/// first, the same way landing does.
pub(super) fn remove_selected_worktree(state: &mut AppState) {
    let Some(NestedRepoTreeRow::Worktree { wt_idx }) = selected_tree_row(state) else {
        state.set_status("select a worktree row to remove it", false);
        return;
    };
    let Some(worktree) = state.worktrees.get(wt_idx) else {
        return;
    };
    if worktree.is_missing() {
        state.pending_action = Some(crate::state::PendingAction::PruneWorktrees);
        return;
    }
    if worktree.is_main {
        state.set_status("the main checkout cannot be removed", true);
        return;
    }
    if worktree.locked.is_some() {
        state.set_status(format!("{} is locked", worktree.label()), true);
        return;
    }

    let label = worktree.label();
    let path = worktree.path.clone();
    let dirty = worktree.has_changes;
    if let Some(reason) = session_in_the_way(state, &path, &label) {
        state.set_status(reason, true);
        return;
    }
    let detail = if dirty {
        format!("{path} has uncommitted changes, which will be discarded.")
    } else {
        path.clone()
    };
    let detail = with_ignored_entries(detail, &path);
    state.confirm_action(
        "Remove Worktree",
        format!("Remove the worktree for {label}?"),
        detail,
        crate::state::PendingAction::RemoveWorktree { path, force: dirty },
    );
}

/// `detail`, and the ignored files that go with the worktree: git counts it as
/// clean with them there, and they may be the only copy.
fn with_ignored_entries(detail: String, path: &str) -> String {
    const NAMED: usize = 6;
    let ignored = crate::git::ignored_entries(std::path::Path::new(path));
    if ignored.is_empty() {
        return detail;
    }
    let more = match ignored.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let named = ignored[..ignored.len().min(NAMED)].join(", ");
    format!("{detail}\nignored files deleted with it: {named}{more}")
}

/// The session the repository tree has selected, if the selection is one.
pub(crate) fn selected_session(state: &AppState) -> Option<crate::session::SessionId> {
    match selected_tree_row(state)? {
        NestedRepoTreeRow::Session { id } => Some(id),
        _ => None,
    }
}

/// Stop the selected session and forget it. A session that ends on its own is
/// dropped as soon as that is noticed, so this is for the ones still running:
/// closing one from the row it is shown on, rather than only from inside the
/// session pane.
pub(super) fn close_selected_session(state: &mut AppState) {
    if let Some(NestedRepoTreeRow::CommitDraft { draft_idx }) = selected_tree_row(state) {
        let was_running = state
            .commit_drafts
            .get(draft_idx)
            .is_some_and(CommitDraft::generating);
        let elsewhere = state.commit_drafts.get(draft_idx).and_then(|draft| {
            let here = state.commit_dir();
            (!crate::session::same_dir(
                std::path::Path::new(&draft.dir),
                std::path::Path::new(&here),
            ))
            .then(|| dir_name(&draft.dir).to_string())
        });
        if was_running {
            state.drop_draft(draft_idx);
            state.set_status("commit message generation cancelled", false);
        } else {
            state.set_aside_draft(draft_idx);
            let status = match elsewhere {
                Some(name) => format!("commit message set aside \u{b7} c in {name} reopens it"),
                None => "commit message set aside \u{b7} c reopens it".to_string(),
            };
            state.set_status(status, false);
        }
        state.clamp();
        return;
    }
    let Some(NestedRepoTreeRow::Session { id }) = selected_tree_row(state) else {
        state.set_status("select a session row to close it", false);
        return;
    };
    request_close_session(state, id, false);
}

/// Close a session, asking first when that would stop work: an agent that is
/// still running, or a shell with a command going. A shell sitting at its
/// prompt, or a session that has already ended, loses nothing and just goes.
pub(crate) fn request_close_session(
    state: &mut AppState,
    id: crate::session::SessionId,
    follow: bool,
) {
    let Some(session) = state.sessions.get(id) else {
        return;
    };
    let action = crate::state::PendingAction::CloseSession { id, follow };
    let busy = session.is_running()
        && (session.kind.is_agent() || session.activity() != crate::session::SessionActivity::Idle);
    if !busy {
        close_session(state, id, follow);
        return;
    }
    let what = format!("{} in {}", session.kind_label(), session.label);
    let detail = if session.kind.is_agent() {
        format!(
            "The {} is stopped mid-conversation; whatever it was doing ends here.",
            session.kind_label()
        )
    } else {
        "A command is still running in it, and it is stopped.".to_string()
    };
    state.confirm_action("Close Session", format!("Stop the {what}?"), detail, action);
}

/// Stop a session and forget it, saying so.
pub fn close_session(state: &mut AppState, id: crate::session::SessionId, follow: bool) {
    let closed = state
        .sessions
        .get(id)
        .map(|session| format!("{} in {}", session.kind_label(), session.label))
        .unwrap_or_else(|| "session".to_string());
    let was_shown = state.session_view() == Some(id);
    state.sessions.close(id);
    if follow && was_shown {
        match state.sessions.focused() {
            Some(next) => state.show_session(next),
            None => state.show_diff(),
        }
    } else if state.session_view().is_none() {
        state.show_diff();
    }
    state.clamp();
    state.set_status(format!("closed the {closed}"), false);
}

/// Merge the selected worktree's branch into main and clean up after it. The
/// merge itself runs in whichever checkout holds main, so it works from here
/// no matter which checkout lg is currently showing.
pub(super) fn land_selected_worktree(state: &mut AppState) {
    let configured_remote = crate::preferences::remote();
    let Some((path, branch)) = handover_candidate(state, "land") else {
        return;
    };
    let remote = format!("{}/{branch}", configured_remote.as_str());
    let detail = with_ignored_entries(
        [
            format!("merge {branch} into main"),
            "push main".to_string(),
            format!("remove {path}"),
            format!("delete {branch} and {remote}"),
        ]
        .join("\n"),
        &path,
    );
    state.confirm_action(
        "Land Worktree",
        format!("Merge {branch} into main and clean up?"),
        detail,
        crate::state::PendingAction::LandWorktree { path, branch },
    );
}

/// Merge main into the selected worktree's branch, in the worktree. This is
/// what unblocks a land that main has moved out from under: the merge conflict
/// belongs to the branch, not to main.
pub(super) fn sync_selected_worktree(state: &mut AppState) {
    let Some((path, branch)) = handover_candidate(state, "sync") else {
        return;
    };
    state.confirm_reversible_action(
        "Sync Worktree",
        format!("Merge main into {branch}?"),
        [
            format!("merge main into {branch} in {path}"),
            "main is not touched".to_string(),
            "conflicts are resolved here, then landing is a fast-forward".to_string(),
        ]
        .join("\n"),
        crate::state::PendingAction::SyncWorktree { path, branch },
    );
}

/// Move the selected worktree's branch back to the main checkout, so the work
/// carries on there. Nothing is merged and the branch stays as it is.
pub(super) fn bring_selected_worktree_home(state: &mut AppState) {
    let Some((path, branch)) = handover_candidate(state, "bring home") else {
        return;
    };
    let detail = with_ignored_entries(
        [
            format!("remove {path}"),
            format!("check {branch} out in the main checkout"),
            "nothing is merged; the branch keeps living".to_string(),
        ]
        .join("\n"),
        &path,
    );
    state.confirm_reversible_action(
        "Bring Branch Home",
        format!("Move {branch} to the main checkout?"),
        detail,
        crate::state::PendingAction::BringWorktreeHome { path, branch },
    );
}

/// The linked worktree the repository tree has selected, if the selection is
/// one at all. The footer offers the handover keys only where they apply.
pub(crate) fn selected_linked_worktree(state: &AppState) -> Option<&Worktree> {
    let NestedRepoTreeRow::Worktree { wt_idx } = selected_tree_row(state)? else {
        return None;
    };
    state
        .worktrees
        .get(wt_idx)
        .filter(|worktree| !worktree.is_main)
}

/// The worktree and branch a handover would move, once the reasons it cannot
/// happen are out of the way. `verb` names the action in those refusals.
fn handover_candidate(state: &mut AppState, verb: &str) -> Option<(String, String)> {
    let Some(worktree) = selected_linked_worktree(state) else {
        state.set_status(format!("select a worktree row to {verb} it"), false);
        return None;
    };
    let label = worktree.label();
    let path = worktree.path.clone();
    let branch = worktree.branch.clone();
    let (missing, locked, dirty) = (
        worktree.is_missing(),
        worktree.locked.is_some(),
        worktree.has_changes,
    );

    if missing {
        state.set_status(format!("{label} is missing on disk; prune it"), true);
        return None;
    }
    if locked {
        state.set_status(format!("{label} is locked"), true);
        return None;
    }
    if dirty {
        state.set_status(
            format!("commit or discard the changes in {label} first"),
            true,
        );
        return None;
    }
    if let Some(reason) = session_in_the_way(state, &path, &label) {
        state.set_status(reason, true);
        return None;
    }
    let Some(branch) = branch else {
        state.set_status("a detached worktree has no branch to hand over", true);
        return None;
    };
    Some((path, branch))
}

/// A live session keeps its checkout in use: removing the directory would pull
/// it out from under a running process. The refusal names the keys, because a
/// session holding the keyboard is exactly when they are hardest to go looking
/// for.
fn session_in_the_way(state: &AppState, path: &str, label: &str) -> Option<String> {
    state
        .sessions
        .any_in_dir(std::path::Path::new(path))
        .then(|| format!("close the sessions in {label} first \u{2014} Ctrl-] then x"))
}

/// Switch to the selected worktree. A worktree git still knows about but whose
/// directory is gone cannot be entered, so say that instead of failing later.
pub(super) fn activate_worktree_row(state: &mut AppState, wt_idx: usize) -> bool {
    let Some(worktree) = state.worktrees.get(wt_idx) else {
        return false;
    };
    if worktree.is_missing() {
        let label = worktree.label();
        state.set_status(format!("{label} is missing on disk; prune it"), true);
        return false;
    }
    state.pending_action = Some(crate::state::PendingAction::SwitchRepository {
        target: crate::state::RepoTarget::Path(std::path::PathBuf::from(&worktree.path)),
    });
    true
}

pub(super) fn selected_repository_project_path(state: &AppState) -> Option<String> {
    let root = state.workspace_root.as_ref().or(state.repo_root.as_ref())?;
    match selected_tree_row(state)? {
        NestedRepoTreeRow::Root => Some(root.clone()),
        NestedRepoTreeRow::Session { id } => state
            .sessions
            .get(id)
            .map(|session| session.cwd.to_string_lossy().into_owned()),
        NestedRepoTreeRow::CommitDraft { draft_idx } => state
            .commit_drafts
            .get(draft_idx)
            .map(|draft| draft.dir.clone()),
        NestedRepoTreeRow::Worktree { wt_idx } => state
            .worktrees
            .get(wt_idx)
            .map(|worktree| worktree.path.clone()),
        NestedRepoTreeRow::Repo { repo_idx }
        | NestedRepoTreeRow::Branch { repo_idx, .. }
        | NestedRepoTreeRow::Remote { repo_idx, .. } => state
            .nested_repositories
            .get(repo_idx)
            .map(|repo| std::path::Path::new(root).join(&repo.path))
            .map(|path| path.to_string_lossy().into_owned()),
    }
}

/// Expand a nested repository to its branches. They are read in the
/// background and land through [`poll_nested_repo_detail`]; until then the
/// repository shows expanded with nothing under it.
pub(crate) fn open_nested_repo_detail(state: &mut AppState, path: String) {
    state.nested_repo_detail_path = Some(path.clone());
    state.nested_repo_branches.clear();
    state.nested_repo_remote_branches.clear();
    state.nested_repo_branch_view = BranchView::Local;
    state.nested_repo_branches_list.idx = 0;
    state.nested_repo_remote_branches_list.idx = 0;
    state.nested_repo_tree_idx = tree_idx_for_repo_path(state, &path).unwrap_or(0);
    start_nested_repo_detail(state, path.clone(), true);
    state.set_status(format!("loading {path} branches\u{2026}"), false);
}

/// Read the expanded repository's branches again, after a push say. What is
/// on screen stays until the new lists land.
pub(crate) fn reload_nested_repo_detail(state: &mut AppState) {
    if let Some(path) = state.nested_repo_detail_path.clone() {
        start_nested_repo_detail(state, path, false);
    }
}

fn start_nested_repo_detail(state: &mut AppState, path: String, opening: bool) {
    // A read already under way is for a repository no longer wanted, or for
    // this one as it was a moment ago; either way its answer is not needed.
    if let Some(mut job) = state.nested_detail_job.take() {
        crate::state::let_reader_go(job.handle.take());
    }
    let root = state.workspace_root.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let read = path.clone();
    let handle = crate::git::spawn_pinned(move || {
        let _ = tx.send(match read_nested_repo_detail(root.as_deref(), &read) {
            Ok((branches, remote_branches)) => NestedDetailMsg::Done {
                branches,
                remote_branches,
            },
            Err(err) => NestedDetailMsg::Error(format!("{err:#}")),
        });
    });
    state.nested_detail_job = Some(NestedDetailJob {
        rx,
        handle: Some(handle),
        spinner: 0,
        path,
        opening,
    });
}

type NestedBranches = (Vec<crate::git::Branch>, Vec<crate::git::RemoteBranch>);

fn read_nested_repo_detail(root: Option<&str>, path: &str) -> anyhow::Result<NestedBranches> {
    Ok(match root {
        Some(root) => {
            let root = std::path::Path::new(root);
            (
                crate::git::nested_repo_branches_at(root, path)?,
                crate::git::nested_repo_remote_branches_at(root, path)?,
            )
        }
        None => (
            crate::git::nested_repo_branches(path)?,
            crate::git::nested_repo_remote_branches(path)?,
        ),
    })
}

/// Take in the branches of the expanded repository once they have been read.
///
/// The rows under the repository change when they land, and the selection is
/// a row number, so it is put back on the row it was on — the user may well
/// have moved while the read ran — rather than left on whatever row now has
/// that number.
pub fn poll_nested_repo_detail(state: &mut AppState) {
    let Some(job) = state.nested_detail_job.as_ref() else {
        return;
    };
    let msg = match poll_once(&job.rx) {
        Poll::Pending => return,
        Poll::Message(msg) => msg,
        Poll::Disconnected => NestedDetailMsg::Error(stopped_unexpectedly("nested branches")),
    };
    let Some(mut job) = state.nested_detail_job.take() else {
        return;
    };
    crate::state::let_reader_go(job.handle.take());
    // Collapsed, or another repository expanded, while this was read.
    if state.nested_repo_detail_path.as_deref() != Some(job.path.as_str()) {
        return;
    }
    match msg {
        NestedDetailMsg::Done {
            branches,
            remote_branches,
        } => {
            let anchor = selection_anchor(state);
            state.nested_repo_branches = branches;
            state.nested_repo_remote_branches = remote_branches;
            if job.opening {
                state.nested_repo_branches_list.idx = state
                    .nested_repo_branches
                    .iter()
                    .position(|branch| branch.is_current)
                    .unwrap_or(0);
                state.nested_repo_remote_branches_list.idx = 0;
                state.set_status(format!("opened {} branches", job.path), false);
            }
            restore_selection(state, anchor);
            state.clamp();
        }
        NestedDetailMsg::Error(err) => {
            if job.opening {
                close_nested_repo_detail(state);
            }
            state.set_status(format!("load nested branches failed: {err}"), true);
        }
    }
}

pub(crate) fn close_nested_repo_detail(state: &mut AppState) {
    if let Some(path) = state.nested_repo_detail_path.take() {
        state.nested_repo_branches.clear();
        state.nested_repo_remote_branches.clear();
        state.nested_repo_branch_view = BranchView::Local;
        state.nested_repo_branches_list.idx = 0;
        state.nested_repo_remote_branches_list.idx = 0;
        state.nested_repo_tree_idx = tree_idx_for_repo_path(state, &path).unwrap_or(0);
    }
}

/// Show a session in the main pane and give it the keyboard.
pub(super) fn show_session_row(state: &mut AppState, id: crate::session::SessionId) {
    if state.sessions.get(id).is_none() {
        return;
    }
    state.show_session(id);
    state.session_capture = true;
}
