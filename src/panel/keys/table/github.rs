//! The keys of GitHub, view by view.

use super::super::{Binding, Section};

pub(super) const GITHUB: Section = Section {
    title: "GitHub",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between pull requests",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Check the pull request out here",
            footer: Some(("Enter", "checkout")),
        },
        Binding {
            key: "w",
            help: "Check it out in a new worktree",
            footer: Some(("w", "worktree")),
        },
        Binding {
            key: "t",
            help: "Go through its conversations: reply, resolve",
            footer: Some(("t", "conversations")),
        },
        Binding {
            key: "a",
            help: "Approve, with an optional comment",
            footer: Some(("a", "approve")),
        },
        Binding {
            key: "x",
            help: "Request changes",
            footer: Some(("x", "changes")),
        },
        Binding {
            key: "c",
            help: "Comment on the pull request",
            footer: Some(("c", "comment")),
        },
        Binding {
            key: "m",
            help: "Merge: method, branch cleanup, auto-merge",
            footer: Some(("m", "merge")),
        },
        Binding {
            key: "D",
            help: "Mark ready for review, or back to draft",
            footer: Some(("D", "draft")),
        },
        Binding {
            key: "X",
            help: "Close without merging (asks), or reopen",
            footer: Some(("X", "close")),
        },
        Binding {
            key: "n",
            help: "Open a pull request for this branch",
            footer: Some(("n", "new")),
        },
        Binding {
            key: "o",
            help: "Open the pull request in the browser",
            footer: Some(("o", "browser")),
        },
        Binding {
            key: "s",
            help: "Next filter (or click one in the header)",
            footer: None,
        },
        Binding {
            key: "h",
            help: "Hide or show drafts",
            footer: None,
        },
        Binding {
            key: "r",
            help: "Read the list again",
            footer: None,
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Scroll the description",
            footer: None,
        },
        Binding {
            key: "Tab",
            help: "Next tab: repositories to clone",
            footer: Some(("Tab", "clone repo")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_INBOX: Section = Section {
    title: "GitHub inbox",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between what is waiting",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter / v",
            help: "A PR's conversations, here; read an issue",
            footer: Some(("Enter", "open")),
        },
        Binding {
            key: "d",
            help: "Done: off the list here and on GitHub",
            footer: Some(("d", "done")),
        },
        Binding {
            key: "D",
            help: "Clear all updates; keep what waits on you",
            footer: Some(("D", "clear updates")),
        },
        Binding {
            key: "o",
            help: "Open it in the browser",
            footer: Some(("o", "browser")),
        },
        Binding {
            key: "r",
            help: "Read the inbox again",
            footer: Some(("r", "reload")),
        },
        Binding {
            key: "Tab",
            help: "Next tab: issues",
            footer: Some(("Tab", "issues")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_ISSUES: Section = Section {
    title: "GitHub issues",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between issues",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "c / Enter",
            help: "Answer the issue, from your draft if any",
            footer: Some(("c", "answer")),
        },
        Binding {
            key: "X",
            help: "Close the issue (asks), or reopen it",
            footer: Some(("X", "close")),
        },
        Binding {
            key: "o",
            help: "Open the issue in the browser",
            footer: Some(("o", "browser")),
        },
        Binding {
            key: "s",
            help: "Next filter: open, closed, all",
            footer: Some(("s", "filter")),
        },
        Binding {
            key: "r",
            help: "Read the list again",
            footer: Some(("r", "reload")),
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Scroll the issue and its comments",
            footer: Some(("Ctrl-d/u", "scroll")),
        },
        Binding {
            key: "Tab",
            help: "Next tab: pull requests",
            footer: Some(("Tab", "pull requests")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_ISSUE_ANSWER: Section = Section {
    title: "GitHub issue answer",
    pane: None,
    bindings: &[
        Binding {
            key: "Ctrl-S",
            help: "Send the answer as a comment on the issue",
            footer: Some(("Ctrl-S", "send")),
        },
        Binding {
            key: "Enter",
            help: "A new line",
            footer: Some(("Enter", "newline")),
        },
        Binding {
            key: "PgUp / PgDn",
            help: "Scroll the issue being answered",
            footer: Some(("PgUp/PgDn", "scroll issue")),
        },
        Binding {
            key: "\u{2190}/\u{2192} Home/End",
            help: "Move the cursor",
            footer: None,
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the answer",
            footer: None,
        },
        Binding {
            key: "Esc",
            help: "Leave it as a draft",
            footer: Some(("Esc", "keep as draft")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_ISSUE_CLOSE: Section = Section {
    title: "GitHub issue close",
    pane: None,
    bindings: &[
        Binding {
            key: "y",
            help: "Close the issue",
            footer: Some(("y", "close")),
        },
        Binding {
            key: "n / Esc",
            help: "Keep it open",
            footer: Some(("n/Esc", "keep it")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_REPOSITORIES: Section = Section {
    title: "GitHub repositories",
    pane: None,
    bindings: &[
        Binding {
            key: "type",
            help: "Search, or type owner/name to clone it",
            footer: Some(("type", "search")),
        },
        Binding {
            key: "\u{2191}/\u{2193}",
            help: "Move between repositories",
            footer: Some(("\u{2191}\u{2193}", "select")),
        },
        Binding {
            key: "\u{2190}/\u{2192}",
            help: "Owner (yours, an org's); in a search, cursor",
            footer: Some(("\u{2190}\u{2192}", "owner")),
        },
        Binding {
            key: "Home / End",
            help: "Start / end of the search",
            footer: None,
        },
        Binding {
            key: "Enter",
            help: "Clone it and switch to it, or open it",
            footer: Some(("Enter", "clone")),
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the search",
            footer: None,
        },
        Binding {
            key: "Ctrl-R",
            help: "Read the lists again",
            footer: Some(("Ctrl-R", "reload")),
        },
        Binding {
            key: "Tab",
            help: "Next tab: the inbox",
            footer: Some(("Tab", "inbox")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_REVIEW_TEXT: Section = Section {
    title: "GitHub review text",
    pane: None,
    bindings: &[
        Binding {
            key: "Enter",
            help: "Send the review or comment",
            footer: Some(("Enter", "send")),
        },
        Binding {
            key: "\u{2190}/\u{2192} Home/End",
            help: "Move the cursor",
            footer: None,
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the text",
            footer: None,
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_MERGE: Section = Section {
    title: "GitHub merge",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between the merge options",
            footer: Some(("j/k", "row")),
        },
        Binding {
            key: "Space / \u{2190}\u{2192}",
            help: "Change the option",
            footer: Some(("Space/\u{2190}\u{2192}", "change")),
        },
        Binding {
            key: "Enter",
            help: "Merge with these options",
            footer: Some(("Enter", "merge")),
        },
        Binding {
            key: "Esc",
            help: "Back",
            footer: Some(("Esc", "back")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_NEW_PULL_REQUEST: Section = Section {
    title: "GitHub new pull request",
    pane: None,
    bindings: &[
        Binding {
            key: "Ctrl-S",
            help: "Push and open the pull request",
            footer: Some(("Ctrl-S", "open pull request")),
        },
        Binding {
            key: "Tab / \u{2191}\u{2193}",
            help: "Next / previous field",
            footer: Some(("Tab", "field")),
        },
        Binding {
            key: "Enter",
            help: "Next field; a new line in the body",
            footer: Some(("Enter", "next / newline in body")),
        },
        Binding {
            key: "\u{2190}/\u{2192} Home/End",
            help: "Move the cursor",
            footer: None,
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the field",
            footer: None,
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_CLOSE: Section = Section {
    title: "GitHub close",
    pane: None,
    bindings: &[
        Binding {
            key: "y",
            help: "Close the pull request without merging",
            footer: Some(("y", "close")),
        },
        Binding {
            key: "n / Esc",
            help: "Keep it open",
            footer: Some(("n/Esc", "keep it")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_CONVERSATIONS: Section = Section {
    title: "GitHub conversations",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between conversations",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter / r",
            help: "Reply to the conversation",
            footer: Some(("Enter", "reply")),
        },
        Binding {
            key: "Space",
            help: "Resolve it, or open it again",
            footer: Some(("Space", "resolve")),
        },
        Binding {
            key: "h",
            help: "Show or hide the resolved ones",
            footer: Some(("h", "resolved")),
        },
        Binding {
            key: "C",
            help: "Ask Claude whether the point holds",
            footer: Some(("C", "ask Claude")),
        },
        Binding {
            key: "e",
            help: "Go to its code in the editor",
            footer: Some(("e", "edit")),
        },
        Binding {
            key: "i",
            help: "Go to its code in the IDE",
            footer: Some(("i", "IDE")),
        },
        Binding {
            key: "o",
            help: "Open the conversation in the browser",
            footer: Some(("o", "browser")),
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Scroll the conversation",
            footer: None,
        },
        Binding {
            key: "Ctrl-R",
            help: "Read the conversations again",
            footer: None,
        },
        Binding {
            key: "Esc / q",
            help: "Back to the pull requests",
            footer: Some(("Esc", "back")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_CONVERSATIONS_CHAT: Section = Section {
    title: "GitHub conversations: chat",
    pane: None,
    bindings: &[
        Binding {
            key: "Ctrl-]",
            help: "Back to the conversations; the chat stays",
            footer: Some(("Ctrl-]", "back to the conversations")),
        },
        Binding {
            key: "any other key",
            help: "Goes to Claude, Esc and Ctrl-C included",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const GITHUB_REPLY: Section = Section {
    title: "GitHub reply",
    pane: None,
    bindings: &[
        Binding {
            key: "Enter",
            help: "Send the reply",
            footer: Some(("Enter", "send")),
        },
        Binding {
            key: "Alt-Enter",
            help: "Send the reply and resolve the conversation",
            footer: Some(("Alt-Enter", "send & resolve")),
        },
        Binding {
            key: "\u{2190}/\u{2192} Home/End",
            help: "Move the cursor",
            footer: None,
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the text",
            footer: None,
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
