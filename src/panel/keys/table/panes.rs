//! The keys of the panes, and the ones that work in all of them.

use super::super::{Binding, Section};
use crate::state::Pane;

pub(super) const GLOBAL: Section = Section {
    title: "Global",
    pane: None,
    bindings: &[
        Binding {
            key: ":",
            help: "Search actions",
            footer: Some((":", "actions")),
        },
        Binding {
            key: "E",
            help: "Environments and promotion",
            footer: Some(("E", "environments")),
        },
        Binding {
            key: "H",
            help: "GitHub: inbox, issues, PRs, review, clone",
            footer: Some(("H", "github/clone")),
        },
        Binding {
            key: "N",
            help: "Open a pull request for this branch",
            footer: Some(("N", "new PR")),
        },
        Binding {
            key: ",",
            help: "Settings and project preferences",
            footer: Some((",", "settings")),
        },
        Binding {
            key: "?",
            help: "Toggle help",
            footer: Some(("?", "help")),
        },
        Binding {
            key: "Esc",
            help: "Dismiss an error, or cancel running LLM work",
            footer: Some(("Esc", "back")),
        },
        Binding {
            key: "!",
            help: "The last error in full (scroll, copy)",
            footer: Some(("!", "details")),
        },
        Binding {
            key: "z",
            help: "Undo: back to where the branch was",
            footer: Some(("z", "undo")),
        },
        Binding {
            key: "Ctrl-C / q",
            help: "Quit",
            footer: Some(("q", "quit")),
        },
        Binding {
            key: "1/2/3/4",
            help: "Focus Status/Files/Branches/Commits",
            footer: None,
        },
        Binding {
            key: "0",
            help: "Focus Diff",
            footer: None,
        },
        Binding {
            key: "Tab/Shift-Tab",
            help: "Cycle focus",
            footer: None,
        },
        Binding {
            key: "a",
            help: "Edit author settings",
            footer: Some(("a", "author")),
        },
        Binding {
            key: "c",
            help: "Open commit modal",
            footer: Some(("c", "commit")),
        },
        Binding {
            key: "f",
            help: "Fetch remote updates",
            footer: Some(("f", "fetch")),
        },
        Binding {
            key: "L",
            help: "Model and per-checkout settings",
            footer: Some(("L", "model")),
        },
        Binding {
            key: "p",
            help: "Pull current branch when behind",
            footer: Some(("p", "pull")),
        },
        Binding {
            key: "P",
            help: "Push current branch",
            footer: Some(("P", "push")),
        },
        Binding {
            key: "Ctrl-n / Ctrl-p",
            help: "Next or previous session (Ctrl-] first)",
            footer: None,
        },
        Binding {
            key: "click pane",
            help: "Focus pane",
            footer: None,
        },
        Binding {
            key: "drag divider",
            help: "Resize columns or rows",
            footer: None,
        },
        Binding {
            key: "w",
            help: "Swap between the git and workspace views",
            footer: Some(("w", "workspace")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const FILES: Section = Section {
    title: "Files",
    pane: Some(Pane::Files),
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move up/down",
            footer: None,
        },
        Binding {
            key: "space / y",
            help: "Stage selected",
            footer: Some(("space", "stage")),
        },
        Binding {
            key: "u",
            help: "Unstage selected",
            footer: Some(("u", "unstage")),
        },
        Binding {
            key: "A / U",
            help: "Stage all / unstage all",
            footer: Some(("A/U", "all")),
        },
        Binding {
            key: "r",
            help: "Roll back file or folder (confirms)",
            footer: Some(("r", "rollback")),
        },
        Binding {
            key: "i",
            help: "Add selected file or folder to .gitignore",
            footer: Some(("i", "ignore")),
        },
        Binding {
            key: "d",
            help: "Delete file or folder (confirms first)",
            footer: Some(("d", "delete")),
        },
        Binding {
            key: "t",
            help: "The commits that touched the file",
            footer: Some(("t", "history")),
        },
        Binding {
            key: "b",
            help: "Blame: which commit each line is from",
            footer: Some(("b", "blame")),
        },
        Binding {
            key: "s / S",
            help: "Stash changes (named) / the stash list",
            footer: Some(("s/S", "stash")),
        },
        Binding {
            key: "o",
            help: "Open file or project in Olive",
            footer: Some(("o", "open IDE")),
        },
        Binding {
            key: "/",
            help: "Filter the files by path (Esc clears)",
            footer: Some(("/", "filter")),
        },
        Binding {
            key: "Enter / l / \u{2192}",
            help: "Fold or unfold a folder; open a conflict",
            footer: None,
        },
        Binding {
            key: "h / \u{2190}",
            help: "Fold the selected folder",
            footer: None,
        },
        Binding {
            key: "g / G",
            help: "First / last row",
            footer: None,
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Half a page down / up",
            footer: None,
        },
        Binding {
            key: "PgDn / PgUp",
            help: "A whole page down / up",
            footer: None,
        },
    ],
    footer_meta: Some((2, "Files")),
    footer_order: &[
        "space / y",
        "u",
        "A / U",
        "r",
        "i",
        "d",
        "s / S",
        "t",
        "b",
        "o",
        "c",
        "a",
        "L",
        "p",
        "P",
        "f",
        "?",
    ],
};

pub(super) const REPOSITORIES: Section = Section {
    title: "Repositories",
    pane: Some(Pane::Status),
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move up/down",
            footer: Some(("j/k", "repo tree")),
        },
        Binding {
            key: "Enter",
            help: "Select repo, worktree, session, or branch",
            footer: Some(("Enter", "expand/checkout")),
        },
        Binding {
            key: "Space",
            help: "Menu of everything the selected row can do",
            footer: Some(("Space", "actions")),
        },
        Binding {
            key: "n",
            help: "New worktree for a branch",
            footer: Some(("n", "new worktree")),
        },
        Binding {
            key: "s",
            help: "Pick an agent to start here",
            footer: Some(("s", "agent")),
        },
        Binding {
            key: "t",
            help: "Open a terminal here",
            footer: Some(("t", "terminal")),
        },
        Binding {
            key: "x",
            help: "Close session, asking if busy; park a draft",
            footer: Some(("x", "close session")),
        },
        Binding {
            key: "D",
            help: "Remove the selected worktree (confirms)",
            footer: Some(("D", "remove worktree")),
        },
        Binding {
            key: "o",
            help: "Open selected repository in editor",
            footer: Some(("o", "open IDE")),
        },
        Binding {
            key: "r",
            help: "Toggle local/remote branches",
            footer: Some(("r", "remotes")),
        },
        Binding {
            key: "Esc/Backspace",
            help: "Collapse expanded repository",
            footer: None,
        },
        Binding {
            key: "g / G",
            help: "First / last row",
            footer: None,
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Half a page down / up",
            footer: None,
        },
        Binding {
            key: "PgDn / PgUp",
            help: "A whole page down / up",
            footer: None,
        },
    ],
    footer_meta: Some((1, "Status")),
    footer_order: &[
        "j/k",
        "H",
        "Enter",
        "Space",
        "s",
        "t",
        "n",
        "x",
        "D",
        "o",
        "w",
        "?",
        "Ctrl-C / q",
    ],
};

pub(super) const BRANCHES: Section = Section {
    title: "Branches",
    pane: Some(Pane::Branches),
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move up/down",
            footer: None,
        },
        Binding {
            key: "Enter",
            help: "Checkout branch or remote tracking branch",
            footer: Some(("Enter", "checkout")),
        },
        Binding {
            key: "o",
            help: "Open repository in editor",
            footer: Some(("o", "open IDE")),
        },
        Binding {
            key: "u",
            help: "Set upstream to matching remote branch",
            footer: Some(("u", "set upstream")),
        },
        Binding {
            key: "y",
            help: "Copy the branch's commit SHA",
            footer: Some(("y", "copy sha")),
        },
        Binding {
            key: "r",
            help: "Toggle local and remote branch views",
            footer: Some(("r", "remotes")),
        },
        Binding {
            key: "m",
            help: "Pull main or merge origin/main",
            footer: Some(("m", "pull/merge main")),
        },
        Binding {
            key: "M",
            help: "Merge main into all branches and push",
            footer: Some(("M", "sync all")),
        },
        Binding {
            key: "d",
            help: "Delete local branch with no upstream",
            footer: Some(("d", "drop local")),
        },
        Binding {
            key: "D",
            help: "Delete branch: local/remote/force options",
            footer: Some(("D", "delete")),
        },
        Binding {
            key: "F",
            help: "Branch actions, or back to a live conflict",
            footer: Some(("F", "actions")),
        },
        Binding {
            key: "/",
            help: "Filter the branches by name (Esc clears)",
            footer: Some(("/", "filter")),
        },
        Binding {
            key: "g / G",
            help: "First / last row",
            footer: None,
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Half a page down / up",
            footer: None,
        },
        Binding {
            key: "PgDn / PgUp",
            help: "A whole page down / up",
            footer: None,
        },
    ],
    footer_meta: Some((3, "Branches")),
    footer_order: &[
        "Enter", "r", "m", "M", "d", "D", "o", "u", "y", "p", "a", "L", "f", "F", "?",
    ],
};

pub(super) const COMMITS: Section = Section {
    title: "Commits",
    pane: Some(Pane::Commits),
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move up/down (auto-diff)",
            footer: Some(("j/k", "navigate")),
        },
        Binding {
            key: "Enter",
            help: "Focus diff pane",
            footer: Some(("Enter", "focus diff")),
        },
        Binding {
            key: "y",
            help: "Copy the commit's full SHA",
            footer: Some(("y", "copy sha")),
        },
        Binding {
            key: "t",
            help: "Revert the commit (confirms)",
            footer: Some(("t", "revert")),
        },
        Binding {
            key: "A",
            help: "Amend the last commit (staged + message)",
            footer: Some(("A", "amend")),
        },
        Binding {
            key: "x",
            help: "Fixup: put the staged changes into this one",
            footer: Some(("x", "fixup")),
        },
        Binding {
            key: "r",
            help: "Reword the commit",
            footer: Some(("r", "reword")),
        },
        Binding {
            key: "d",
            help: "Drop the commit (confirms)",
            footer: Some(("d", "drop")),
        },
        Binding {
            key: "J / K",
            help: "Move the commit back / forward by one",
            footer: Some(("J/K", "move")),
        },
        Binding {
            key: "/",
            help: "Search all history: subject, sha, author",
            footer: Some(("/", "search")),
        },
        Binding {
            key: "g / G",
            help: "First / last row",
            footer: None,
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Half a page down / up",
            footer: None,
        },
        Binding {
            key: "PgDn / PgUp",
            help: "A whole page down / up",
            footer: None,
        },
    ],
    footer_meta: Some((4, "Commits")),
    footer_order: &[
        "j/k", "Enter", "y", "t", "A", "x", "r", "d", "J / K", "/", "z", "p", "a", "L", "f", "?",
    ],
};

pub(super) const LIST_FILTER: Section = Section {
    title: "List filter",
    pane: None,
    bindings: &[
        Binding {
            key: "type",
            help: "Narrow the list as you type",
            footer: Some(("type", "filter")),
        },
        Binding {
            key: "\u{2191}/\u{2193}",
            help: "Move among the rows left",
            footer: Some(("\u{2191}/\u{2193}", "move")),
        },
        Binding {
            key: "Enter",
            help: "Keep the filter, back to the list's keys",
            footer: Some(("Enter", "keep")),
        },
        Binding {
            key: "Esc",
            help: "Drop the filter",
            footer: Some(("Esc", "clear")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SESSION: Section = Section {
    title: "Session",
    pane: None,
    bindings: &[
        Binding {
            key: "i / Enter",
            help: "Give the keyboard to the session",
            footer: None,
        },
        Binding {
            key: "Ctrl-]",
            help: "Take the keyboard back; the program runs on",
            footer: None,
        },
        Binding {
            key: "x",
            help: "Close (asks if it is working) \u{2014} Ctrl-] first",
            footer: None,
        },
        Binding {
            key: "Backspace",
            help: "Back to the diff; session keeps running",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const DIFF_PANE: Section = Section {
    title: "Diff pane",
    pane: Some(Pane::Main),
    bindings: &[
        Binding {
            key: "j/k",
            help: "Scroll line",
            footer: Some(("j/k", "scroll")),
        },
        Binding {
            key: "Ctrl-d/Ctrl-u",
            help: "Scroll half page",
            footer: None,
        },
        Binding {
            key: "v",
            help: "Toggle unified or side-by-side diff",
            footer: Some(("v", "view")),
        },
        Binding {
            key: "o",
            help: "Open current source file in IDE",
            footer: Some(("o", "open IDE")),
        },
        Binding {
            key: "] / [",
            help: "Next / previous hunk, or commit in a log",
            footer: Some(("]/[", "hunk")),
        },
        Binding {
            key: "space",
            help: "Stage unstaged hunk / unstage staged one",
            footer: Some(("space", "stage hunk")),
        },
        Binding {
            key: "d",
            help: "Discard an unstaged hunk (confirms)",
            footer: Some(("d", "discard")),
        },
        Binding {
            key: "Enter",
            help: "Pick lines of the hunk; open commit in a log",
            footer: Some(("Enter", "lines/open")),
        },
        Binding {
            key: "t",
            help: "The commits that touched this file",
            footer: Some(("t", "history")),
        },
        Binding {
            key: "b",
            help: "Blame: which commit each line is from",
            footer: Some(("b", "blame")),
        },
        Binding {
            key: "Backspace",
            help: "Back from a commit, history or blame",
            footer: None,
        },
        Binding {
            key: "combined view",
            help: "Staged hunks above, unstaged below",
            footer: None,
        },
        Binding {
            key: "C",
            help: "Log: cherry-pick commit here (confirms)",
            footer: Some(("C", "cherry-pick")),
        },
        Binding {
            key: "wheel",
            help: "Scroll 3 lines (mouse)",
            footer: None,
        },
        Binding {
            key: "drag",
            help: "Select text in one pane and copy it",
            footer: None,
        },
        Binding {
            key: "Shift+drag",
            help: "Select text across panes (terminal native)",
            footer: None,
        },
        Binding {
            key: "g/G",
            help: "Jump to top or bottom",
            footer: Some(("g/G", "top/bot")),
        },
    ],
    footer_meta: Some((0, "Diff")),
    footer_order: &[
        "space", "Enter", "d", "] / [", "v", "t", "b", "o", "j/k", "C", "g/G", "p", "a", "L", "f",
        "?",
    ],
};

pub(super) const PICKING_LINES: Section = Section {
    title: "Picking lines",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move over the lines the hunk changes",
            footer: Some(("j/k", "line")),
        },
        Binding {
            key: "x",
            help: "Mark the line, to act on several at once",
            footer: Some(("x", "mark")),
        },
        Binding {
            key: "space",
            help: "Stage or unstage the marked lines",
            footer: Some(("space", "stage")),
        },
        Binding {
            key: "d",
            help: "Discard the marked lines (confirms)",
            footer: Some(("d", "discard")),
        },
        Binding {
            key: "Enter / Esc",
            help: "Back to whole hunks",
            footer: Some(("Esc", "whole hunks")),
        },
    ],
    footer_meta: Some((0, "Lines")),
    footer_order: &["space", "x", "d", "j/k", "Enter / Esc", "?"],
};
