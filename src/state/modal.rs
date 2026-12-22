//! The modal forms, the prompts they raise, and what confirming one will do.

use std::path::Path;

use crate::git::{Branch, RemoteBranch};

use super::{AppState, FlowAction};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictFollowup {
    /// A branch whose remote head the flow still has to merge into
    /// `push_branch` — the half of a release its conflict interrupted.
    pub merge_branch: Option<String>,
    pub push_branch: Option<String>,
    pub return_branch: Option<String>,
    pub safety_ref_cleanup: Option<SafetyRefCleanup>,
    /// What to run again once the conflict is settled, for a flow whose
    /// remaining work is more than a push and a checkout. Syncing every branch
    /// stops at the first one that will not merge, leaving that branch unpushed
    /// and the branches after it untouched; committing the merge is the start
    /// of finishing that, not the end.
    pub resume: Option<Box<PendingAction>>,
}

impl ConflictFollowup {
    /// What a sync of every branch still owes when it stops on a conflict.
    ///
    /// The sync stops at the first branch that will not merge, and that branch
    /// is then unpushed with every branch after it untouched, so continuing
    /// runs the sync again. `started_on` is the branch the sync was launched
    /// from: it is where the auto-stash was taken and where the work belongs,
    /// and the conflict left the checkout on another branch entirely.
    pub fn for_branch_sync(started_on: Option<String>) -> Self {
        Self {
            return_branch: started_on,
            resume: Some(Box::new(PendingAction::MergeMainAllBranches)),
            ..Self::default()
        }
    }
}

impl AppState {
    /// Put a conflict to rest once it has been validated or aborted, and queue
    /// whatever flow it was holding up.
    ///
    /// Only a validation picks the flow back up. Aborting is giving up on it,
    /// and starting it again would be the opposite of what was asked for.
    pub fn settle_conflict(&mut self, validated: bool) {
        let followup = self.conflict.followup.take();
        self.conflict.files.clear();
        self.conflict.preview = None;
        self.conflict.resolved.clear();
        self.conflict.model_notes.clear();
        self.modal = Modal::None;
        if validated && let Some(resume) = followup.and_then(|followup| followup.resume) {
            self.pending_action = Some(*resume);
        }
    }

    /// Put the conflicted files git reports on screen, forgetting what an
    /// earlier conflict's local pass had settled. A file resolved during the
    /// last conflict says nothing about a file of the same name in this one.
    pub fn set_conflicts(&mut self, conflicts: Vec<String>) {
        let unsaved = self.conflict.preview.take().filter(|preview| {
            conflicts.contains(&preview.path)
                && preview.editor.as_ref().is_ok_and(|editor| editor.dirty())
        });
        self.conflict.idx = unsaved
            .as_ref()
            .and_then(|preview| conflicts.iter().position(|path| *path == preview.path))
            .unwrap_or(0);
        self.conflict.files = conflicts;
        self.conflict.preview = unsaved;
        self.conflict.scroll_offset = 0;
        self.conflict.resolved.clear();
        self.conflict.model_notes.clear();
    }

    /// Open the picker that says which agent to start in the selected checkout.
    ///
    /// `sandboxed` is carried on the state rather than asked again on the way
    /// out: `s` and `S` differ only in that, and having chosen it once the
    /// picker is about the agent and nothing else.
    pub fn open_agent_picker(&mut self, sandboxed: bool) {
        self.agent_profiles = crate::panel::environments::selected_checkout(self)
            .map(|(path, _)| {
                crate::git::with_repo(path, || crate::preferences::load().config.agents)
            })
            .unwrap_or_else(|| crate::preferences::load().config.agents);
        self.agent_pick_sandboxed = sandboxed;
        self.agent_pick_idx = agent_pick_on_open(&self.agent_profiles, self.preferred_agent);
        for profile in &mut self.agent_profiles {
            if !sandboxed || profile.adapter == crate::preferences::Adapter::Terminal {
                profile.confinement = crate::preferences::default_confinement(profile.adapter);
            }
        }
        self.modal = Modal::Agent;
    }

    /// The agent the picker has landed on.
    pub fn picked_agent(&self) -> crate::session::SessionKind {
        let agents = crate::session::SessionKind::AGENTS;
        agents[self.agent_pick_idx.min(agents.len() - 1)]
    }

    /// The conflicted files the model has not settled — what is left for
    /// somebody to read.
    pub fn unresolved_conflicts(&self) -> Vec<String> {
        self.conflict
            .files
            .iter()
            .filter(|path| !self.conflict.resolved.contains(*path))
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyRefCleanup {
    pub label: String,
    pub branch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    None,
    Commit,
    StageAllBeforeCommit,
    Push,
    Author,
    Model,
    Settings,
    Environments,
    Commands,
    Help,
    Flow,
    /// Which coding agent to start in the selected checkout.
    Agent,
    /// What can be done to the selected row of the repository tree.
    RepoActions,
    Conflict,
    DeleteBranch,
    Worktree,
    ConfirmDestructive,
    /// The stash: its entries, and a new one being named.
    Stash,
    /// The places the branch has been, to go back to.
    Undo,
    /// The whole of the last error, which the status bar had to cut short.
    StatusDetails,
}

/// Rows of the new-worktree form. The path derives from the branch until the
/// user edits it, so it is a field rather than a preview line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeField {
    Branch,
    Base,
    Path,
}

impl WorktreeField {
    pub const ALL: [Self; 3] = [Self::Branch, Self::Base, Self::Path];

    pub fn next(self, forward: bool) -> Self {
        let idx = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        let len = Self::ALL.len();
        Self::ALL[if forward {
            (idx + 1) % len
        } else {
            (idx + len - 1) % len
        }]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteBranchField {
    Local,
    Remote,
    Force,
}

/// Focused row in the settings modal. Model lives here too so one Tab cycle
/// walks every editable setting, and `Save` is a row so Enter on it commits the
/// whole form the same way Enter opens a value list on the rows above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    Model,
    PrLanguage,
    CommentStyle,
    Save,
}

impl SettingsField {
    pub const ALL: [Self; 4] = [
        Self::Model,
        Self::PrLanguage,
        Self::CommentStyle,
        Self::Save,
    ];

    pub fn next(self, forward: bool) -> Self {
        let idx = Self::ALL
            .iter()
            .position(|field| *field == self)
            .unwrap_or(0);
        let len = Self::ALL.len();
        let idx = if forward {
            (idx + 1) % len
        } else {
            (idx + len - 1) % len
        };
        Self::ALL[idx]
    }

    /// Rows whose value is chosen from a list; the rest are typed into.
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::PrLanguage => crate::config::PR_LANGUAGE_CHOICES,
            _ => &[],
        }
    }
}

/// Whether the settings modal is moving between rows or editing one row's
/// value. Editing is entered with Enter and confirmed with Enter, so arrow keys
/// mean "next row" in one mode and "next value" in the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsMode {
    Browse,
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorField {
    Path,
    Name,
    Email,
}

/// A destructive action parked behind an explicit y/n confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmPrompt {
    pub title: String,
    pub question: String,
    pub detail: String,
    pub action: PendingAction,
    /// Whether the action can be walked back afterwards. A prompt that warns
    /// about everything gets skimmed, and then the warning is missing from the
    /// one that needed it.
    pub reversible: bool,
}

/// Which checkout to point lg at. A worktree can live outside the workspace, so
/// it carries an absolute path rather than a workspace-relative one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoTarget {
    /// The checkout lg was started in.
    Workspace,
    /// A repository found inside the workspace, by workspace-relative path.
    Nested(String),
    /// Any checkout, by absolute path.
    Path(std::path::PathBuf),
}

impl RepoTarget {
    /// Resolve to a directory. `workspace_root` is where relative targets are
    /// anchored; it is the workspace root, or the current repository when lg
    /// has not established one yet.
    pub fn resolve(&self, workspace_root: &Path) -> std::path::PathBuf {
        match self {
            Self::Workspace => workspace_root.to_path_buf(),
            Self::Nested(path) => workspace_root.join(path),
            Self::Path(path) => path.clone(),
        }
    }

    /// How to name this target in a status message.
    pub fn label(&self) -> String {
        match self {
            Self::Workspace => "workspace".to_string(),
            Self::Nested(path) => path.clone(),
            Self::Path(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingAction {
    StartAgent {
        path: String,
        label: String,
        profile: crate::preferences::Agent,
    },
    Promote(crate::git::environments::PromotionPreview),
    GenerateMessage,
    /// Start the Claude chat beside a pull request's conversations, handed
    /// the one selected.
    ThreadsChat,
    CopyToClipboard {
        label: String,
        text: String,
    },
    Commit,
    StageAllAndCommit,
    Push,
    Pull,
    MergeUpstream,
    MergeMainAllBranches,
    Flow(FlowAction),
    SaveAuthor {
        name: String,
        email: String,
    },
    ClearAuthor,
    SaveSubtreeAuthor {
        path: String,
        name: String,
        email: String,
    },
    ClearSubtreeAuthor {
        path: String,
    },
    SaveSettings {
        model: String,
        pr_language: String,
        comment_style: String,
    },
    ClearSettings,
    EditCommitPrompt,
    /// Commit what is staged as a replacement for the last commit.
    AmendCommit,
    /// Stage, unstage or discard one hunk of the diff pane.
    ApplyHunk {
        op: crate::git::hunk::HunkOp,
        hunk: Box<crate::git::hunk::ShownHunk>,
    },
    /// The same for some of its lines, by their positions in the hunk.
    ApplyLines {
        op: crate::git::hunk::HunkOp,
        hunk: Box<crate::git::hunk::ShownHunk>,
        lines: std::collections::BTreeSet<usize>,
    },
    /// Show this in the main pane, to come back from with Backspace.
    ShowInMain(crate::state::DiffPlace),
    /// Add a commit undoing this one.
    RevertCommit {
        sha: String,
    },
    /// Fold what is staged into this commit.
    FixupInto {
        sha: String,
    },
    /// Give this commit the message in the commit modal.
    RewordCommit {
        sha: String,
        message: String,
    },
    DropCommit {
        sha: String,
    },
    MoveCommit {
        sha: String,
        way: crate::git::Move,
    },
    /// Move the branch from `head` back to somewhere it has been.
    GoBack {
        head: String,
        sha: String,
        files: crate::git::UndoFiles,
    },
    /// Replay this commit, from another branch, onto the current one.
    CherryPick {
        sha: String,
    },
    /// Stash every change, untracked files too.
    StashPush {
        message: String,
    },
    StashApply {
        sha: String,
    },
    StashPop {
        sha: String,
    },
    StashDrop {
        sha: String,
    },
    /// Push over a diverged upstream, only while it is where it was when the
    /// prompt showed what it would overwrite.
    ForcePushWithLease(Box<crate::git::ForcePushPlan>),
    StageAll,
    UnstageAll,
    StagePath(String),
    UnstagePath(String),
    RollbackPath {
        path: String,
        is_dir: bool,
    },
    DeletePath {
        path: String,
        is_dir: bool,
    },
    IgnorePath {
        path: String,
        is_dir: bool,
    },
    OpenProject,
    OpenProjectAt(String),
    OpenFile(String),
    OpenSessionLink(String),
    /// Open a file in the IDE at a given line.
    OpenFileAt {
        path: String,
        line: usize,
    },
    /// Open a file at a line in the terminal editor, with lg suspended until
    /// it exits.
    EditFile {
        path: String,
        line: usize,
    },
    DeleteBranch {
        name: String,
        delete_local: bool,
        delete_remote: Option<RemoteBranch>,
        force: bool,
    },
    SetBranchUpstream {
        branch: String,
        upstream: String,
    },
    SwitchRepository {
        target: RepoTarget,
    },
    /// Turn a plain folder into a repository.
    InitRepository {
        path: String,
    },
    CreateWorktree {
        path: String,
        branch: String,
        base: String,
    },
    RemoveWorktree {
        path: String,
        force: bool,
    },
    /// Merge a worktree's branch into main, then remove both.
    LandWorktree {
        path: String,
        branch: String,
    },
    /// Merge main into a worktree's branch, in the worktree.
    SyncWorktree {
        path: String,
        branch: String,
    },
    /// Remove a worktree and check its branch out in the main checkout.
    BringWorktreeHome {
        path: String,
        branch: String,
    },
    PruneWorktrees,
    StartSession {
        path: String,
        label: String,
        sandboxed: bool,
        kind: crate::session::SessionKind,
        /// What the session opens on, when it is started to deal with something
        /// lg already knows about.
        prompt: Option<String>,
    },
    GitHub(GitHubAction),
    Quit,
    /// Stop a session and forget it. `follow` puts the next session on
    /// screen, as closing one from the session pane does; the tree leaves the
    /// view alone.
    CloseSession {
        id: crate::session::SessionId,
        follow: bool,
    },
}

/// Something to do on GitHub, through `gh`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubAction {
    /// Check a pull request out in the checkout on screen.
    Checkout {
        number: u64,
    },
    /// Check a pull request out in a new worktree at `path`.
    CheckoutWorktree {
        number: u64,
        path: String,
    },
    Review {
        number: u64,
        verdict: crate::github::Verdict,
        body: String,
    },
    Comment {
        number: u64,
        body: String,
    },
    Merge {
        number: u64,
        method: crate::github::MergeMethod,
        delete_branch: bool,
        auto: bool,
    },
    /// Turn a pull request into a draft, or mark a draft ready for review.
    SetDraft {
        number: u64,
        draft: bool,
    },
    Close {
        number: u64,
    },
    Reopen {
        number: u64,
    },
    Create(crate::github::NewPullRequest),
    /// Answer an issue with a comment.
    IssueComment {
        number: u64,
        body: String,
    },
    CloseIssue {
        number: u64,
    },
    ReopenIssue {
        number: u64,
    },
    /// Clone a repository into `dir` and point lg at it.
    Clone {
        repo: String,
        dir: String,
    },
    OpenInBrowser {
        url: String,
    },
    /// Point lg at `dir`, when it is not already, and show the conversations of
    /// pull request `number` there.
    ShowInCheckout {
        dir: std::path::PathBuf,
        number: u64,
    },
}

impl AppState {
    /// Quit, or ask first: leaving stops every running session, and that is not
    /// something to discover afterwards.
    pub fn request_quit(&mut self) {
        if self
            .conflict
            .preview
            .as_ref()
            .is_some_and(|preview| preview.editor.as_ref().is_ok_and(|editor| editor.dirty()))
        {
            self.modal = Modal::Conflict;
            self.set_status(
                "unsaved merge edits: Ctrl-s saves; Ctrl-r reloads and discards the draft",
                true,
            );
            return;
        }
        let running: Vec<&str> = self
            .sessions
            .iter()
            .filter(|session| session.is_running())
            .map(|session| session.label.as_str())
            .collect();
        if running.is_empty() {
            self.should_quit = true;
            return;
        }
        let count = running.len();
        let plural = if count == 1 { "session" } else { "sessions" };
        let detail = running.join(", ");
        self.confirm_action(
            "Quit lg",
            format!("Quit and stop {count} running {plural}?"),
            detail,
            PendingAction::Quit,
        );
    }

    /// Park a destructive action behind a y/n confirmation modal.
    pub fn confirm_action(
        &mut self,
        title: impl Into<String>,
        question: impl Into<String>,
        detail: impl Into<String>,
        action: PendingAction,
    ) {
        self.confirm = Some(ConfirmPrompt {
            title: title.into(),
            question: question.into(),
            detail: detail.into(),
            action,
            reversible: false,
        });
        self.modal = Modal::ConfirmDestructive;
    }

    /// Park an action behind the same y/n prompt, without the warning: this one
    /// can be undone by hand afterwards.
    pub fn confirm_reversible_action(
        &mut self,
        title: impl Into<String>,
        question: impl Into<String>,
        detail: impl Into<String>,
        action: PendingAction,
    ) {
        self.confirm_action(title, question, detail, action);
        if let Some(prompt) = self.confirm.as_mut() {
            prompt.reversible = true;
        }
    }

    /// Open the new-worktree form for the active repository. The path follows
    /// the branch name until the user edits it.
    pub fn open_worktree_modal(&mut self, base_ref: String) {
        self.worktree_form.repo_dir = self
            .worktrees
            .iter()
            .find(|worktree| worktree.is_main)
            .map(|worktree| worktree.path.clone())
            .or_else(|| self.repo_root.clone())
            .unwrap_or_default();
        self.worktree_form.branch.clear();
        self.worktree_form.base.set(base_ref);
        self.worktree_form.path_edited = false;
        self.worktree_form.field = WorktreeField::Branch;
        self.sync_worktree_path();
        self.modal = Modal::Worktree;
    }

    /// Re-derive the path from the branch name, unless the user took it over.
    pub fn sync_worktree_path(&mut self) {
        if self.worktree_form.path_edited {
            return;
        }
        let repo_dir = Path::new(&self.worktree_form.repo_dir);
        let branch = self.worktree_form.branch.as_str().trim();
        let path = if branch.is_empty() {
            String::new()
        } else {
            crate::git::default_worktree_path(repo_dir, branch)
                .to_string_lossy()
                .into_owned()
        };
        self.worktree_form.path.set(path);
    }

    pub fn open_commit_modal(&mut self) {
        self.modal = Modal::Commit;
        if self.commit_amend {
            // The last commit's message is what is being edited; a draft the
            // model wrote for a new commit is not, and stays where it is.
            self.commit_files_scroll = 0;
            self.commit_cursor = self.commit_message.chars().count();
            return;
        }
        // A message written for this checkout while the modal was closed has
        // been waiting in its draft; this is where it is picked up. Another
        // checkout's draft stays where it is.
        self.take_ready_draft();
        self.commit_files_scroll = 0;
        self.commit_cursor = self.commit_message.chars().count();
        if self.commit_message.is_empty() && !self.generating() && self.ai_assist {
            if self.model_server_unreachable {
                self.set_status(
                    "the model could not be reached earlier \u{2014} type the message, or Ctrl+R to ask again",
                    false,
                );
            } else {
                self.set_status("generating\u{2026}", false);
                self.pending_action = Some(PendingAction::GenerateMessage);
            }
        }
    }

    /// Open the commit modal on amending the last commit: its message in the
    /// editor, ready to be changed, and the staged changes going into it.
    pub fn open_amend_modal(&mut self) {
        let message = crate::git::head_commit_message();
        if self.edit_message_of_commit("amend", message) {
            self.commit_reword = None;
            self.set_status(
                "amending the last commit \u{2014} Ctrl+S replaces it, Ctrl+T makes a new commit instead",
                false,
            );
        }
    }

    /// Open the commit modal on giving `sha` another message.
    pub fn open_reword_modal(&mut self, sha: &str) {
        let message = crate::git::commit_message(sha);
        if self.edit_message_of_commit("reword", message) {
            self.commit_reword = Some(sha.to_string());
            self.set_status(
                format!("rewording {sha} \u{2014} Ctrl+S saves the message, Ctrl+T leaves it"),
                false,
            );
        }
    }

    /// Put a commit's message in the commit modal, setting aside the one being
    /// written. False when it cannot be done, with the reason in the status.
    fn edit_message_of_commit(&mut self, what: &str, message: anyhow::Result<String>) -> bool {
        if self.generating() {
            self.set_status(
                "a message is being written: wait for it, or Ctrl+R in the commit modal",
                false,
            );
            return false;
        }
        let message = match message {
            Ok(message) => message,
            Err(err) => {
                self.set_status(format!("nothing to {what}: {err}"), true);
                return false;
            }
        };
        if !self.commit_amend {
            self.commit_amend_draft = Some(std::mem::take(&mut self.commit_message));
        }
        self.commit_amend = true;
        self.commit_message = message;
        self.modal = Modal::Commit;
        self.commit_files_scroll = 0;
        self.commit_cursor = self.commit_message.chars().count();
        true
    }

    /// Turn amending off, putting back the message that was being written
    /// before it was turned on.
    pub fn leave_amend(&mut self) {
        self.commit_amend = false;
        self.commit_reword = None;
        self.commit_message = self.commit_amend_draft.take().unwrap_or_default();
        self.commit_cursor = self.commit_message.chars().count();
        self.set_status("writing a new commit", false);
    }

    pub fn open_commit_or_stage_all_prompt(&mut self) {
        let (staged, unstaged, untracked) = self.file_counts();
        if staged == 0 && unstaged == 0 && untracked == 0 {
            self.set_status("nothing to commit", false);
            self.modal = Modal::None;
        } else if staged == 0 && (unstaged > 0 || untracked > 0) {
            self.modal = Modal::StageAllBeforeCommit;
        } else {
            self.open_commit_modal();
        }
    }

    pub fn open_delete_branch_modal(&mut self, branch: &Branch) {
        self.delete_branch.target = branch.name.clone();
        self.delete_branch.local = true;
        // The remote is offered when one is tracked, but left unticked: a
        // remote branch may be someone else's work too, and deleting it is
        // the half of this that cannot be taken back locally.
        self.delete_branch.remote_available = self.own_upstream(branch).is_some();
        self.delete_branch.remote = false;
        self.delete_branch.force = false;
        self.delete_branch.field = if self.delete_branch.remote_available {
            DeleteBranchField::Local
        } else {
            DeleteBranchField::Force
        };
        self.modal = Modal::DeleteBranch;
    }

    /// The remote branch the delete modal would delete along with its branch.
    pub fn delete_branch_upstream(&self) -> Option<RemoteBranch> {
        let branch = self
            .branches
            .iter()
            .find(|b| b.name == self.delete_branch.target)?;
        self.own_upstream(branch)
    }

    /// The remote branch `branch` tracks, when it is that branch's alone to
    /// delete. A branch started from `origin/main` tracks `origin/main`, and
    /// one made from a colleague's branch tracks theirs: a protected name, or
    /// one another local branch is named after or tracks, is somebody else's.
    fn own_upstream(&self, branch: &Branch) -> Option<RemoteBranch> {
        let name = branch
            .upstream
            .as_deref()
            .filter(|_| !branch.upstream_gone)?;
        let (remote, remote_branch) = name.split_once('/')?;
        if crate::config::is_protected_branch_name(remote_branch) {
            return None;
        }
        let claimed = self.branches.iter().any(|other| {
            other.name != branch.name
                && (other.name == remote_branch || other.upstream.as_deref() == Some(name))
        });
        (!claimed).then(|| RemoteBranch {
            name: name.to_owned(),
            remote: remote.to_owned(),
            local_name: remote_branch.to_owned(),
            last_commit_unix: None,
        })
    }
}

/// Where the agent picker starts: the saved default profile, else the agent
/// started last time.
fn agent_pick_on_open(
    profiles: &[crate::preferences::Agent],
    preferred: crate::session::SessionKind,
) -> usize {
    if profiles.is_empty() {
        return crate::session::SessionKind::AGENTS
            .iter()
            .position(|kind| *kind == preferred)
            .unwrap_or(0);
    }
    profiles
        .iter()
        .position(|p| p.default)
        .or_else(|| {
            profiles
                .iter()
                .position(|p| crate::agents::kind(p) == preferred)
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{Adapter, Agent};
    use crate::session::SessionKind;

    fn profile(name: &str, adapter: Adapter, default: bool) -> Agent {
        Agent {
            name: name.into(),
            adapter,
            default,
            ..Agent::default()
        }
    }

    #[test]
    fn the_picker_opens_on_the_profile_of_the_agent_started_last_when_none_is_default() {
        let profiles = [
            profile("codex-custom", Adapter::Codex, false),
            profile("claude", Adapter::Claude, false),
        ];

        let index = agent_pick_on_open(&profiles, SessionKind::Claude);

        assert_eq!(profiles[index].name, "claude");
    }

    #[test]
    fn the_saved_default_profile_wins_over_the_agent_started_last() {
        let profiles = [
            profile("codex-custom", Adapter::Codex, false),
            profile("claude", Adapter::Claude, false),
            profile("pi", Adapter::Pi, true),
        ];

        let index = agent_pick_on_open(&profiles, SessionKind::Claude);

        assert_eq!(profiles[index].name, "pi");
    }

    #[test]
    fn without_profiles_the_picker_opens_on_the_agent_started_last() {
        let index = agent_pick_on_open(&[], SessionKind::Pi);

        assert_eq!(SessionKind::AGENTS[index], SessionKind::Pi);
    }
}
