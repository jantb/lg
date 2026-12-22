//! The table itself: every section in the order the help lists them. Each
//! area's bindings are in a file of their own.

use super::Section;

mod actions;
mod commit;
mod environments;
mod footers;
mod github;
mod overlays;
mod panes;
mod settings;

pub use footers::MODAL_FOOTERS;

pub const SECTIONS: &[Section] = &[
    panes::GLOBAL,
    panes::FILES,
    panes::REPOSITORIES,
    panes::BRANCHES,
    panes::COMMITS,
    panes::LIST_FILTER,
    panes::SESSION,
    panes::DIFF_PANE,
    panes::PICKING_LINES,
    commit::COMMIT_MODAL,
    commit::STAGE_ALL,
    actions::NEW_WORKTREE,
    actions::BRANCH_ACTIONS,
    actions::AGENT_PICKER,
    actions::REPOSITORY_ACTIONS,
    actions::CONFLICT,
    actions::DELETE_BRANCH,
    overlays::HELP_OVERLAY,
    commit::AUTHOR_SETTINGS,
    settings::MODEL_SETTINGS,
    settings::SETTINGS,
    settings::SETTINGS_EDITING,
    settings::SETTINGS_WRITING,
    settings::SETTINGS_MODELS,
    settings::SETTINGS_AGENTS,
    settings::SETTINGS_SANDBOX,
    settings::SETTINGS_BRANCHES,
    settings::SETTINGS_ACTIVITY,
    settings::SETTINGS_SESSIONS,
    overlays::CONFIRM_PROMPTS,
    github::GITHUB,
    github::GITHUB_INBOX,
    github::GITHUB_ISSUES,
    github::GITHUB_ISSUE_ANSWER,
    github::GITHUB_ISSUE_CLOSE,
    github::GITHUB_REPOSITORIES,
    github::GITHUB_REVIEW_TEXT,
    github::GITHUB_MERGE,
    github::GITHUB_NEW_PULL_REQUEST,
    github::GITHUB_CLOSE,
    github::GITHUB_CONVERSATIONS,
    github::GITHUB_CONVERSATIONS_CHAT,
    github::GITHUB_REPLY,
    environments::ENVIRONMENTS,
    environments::ENVIRONMENTS_PREVIEW,
    overlays::ACTIONS,
    commit::PUSH_MODAL,
    overlays::ERROR_DETAILS,
    actions::STASH,
    actions::UNDO,
];
