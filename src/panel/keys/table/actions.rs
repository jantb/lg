//! The keys of the dialogs that act on branches, checkouts and the stash.

use super::super::{Binding, Section};

pub(super) const NEW_WORKTREE: Section = Section {
    title: "New worktree",
    pane: None,
    bindings: &[
        Binding {
            key: "Tab / arrows",
            help: "Switch field",
            footer: Some(("Tab", "field")),
        },
        Binding {
            key: "Enter",
            help: "Create the worktree",
            footer: Some(("Enter", "create")),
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

pub(super) const BRANCH_ACTIONS: Section = Section {
    title: "Branch actions",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between actions",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Run the selected action",
            footer: Some(("Enter", "continue")),
        },
        Binding {
            key: "Esc",
            help: "Back",
            footer: Some(("Esc", "back")),
        },
        Binding {
            key: "wheel / click",
            help: "Select; click it again to go on",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const AGENT_PICKER: Section = Section {
    title: "Agent picker",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between the agents",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Start the highlighted agent here",
            footer: Some(("Enter", "start")),
        },
        Binding {
            key: "Space",
            help: "Terrarium sandbox for the agent started next",
            footer: Some(("Space", "sandbox")),
        },
        Binding {
            key: "c / x / p",
            help: "Start claude / codex / pi outright",
            footer: Some(("c/x/p", "claude/codex/pi")),
        },
        Binding {
            key: ",",
            help: "Configure agents in Settings",
            footer: Some((",", "configure")),
        },
        Binding {
            key: "n",
            help: "Make a worktree to start it in first",
            footer: Some(("n", "new worktree")),
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
        Binding {
            key: "wheel / click",
            help: "Select; click it again to start it",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const REPOSITORY_ACTIONS: Section = Section {
    title: "Repository actions",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between the actions",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Run the highlighted action",
            footer: Some(("Enter", "run")),
        },
        Binding {
            key: "Esc",
            help: "Close the menu",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const CONFLICT: Section = Section {
    title: "Conflict",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between conflicted files",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Edit result; Esc returns to merge actions",
            footer: Some(("Enter", "edit")),
        },
        Binding {
            key: "o",
            help: "Open the file in an external editor",
            footer: Some(("o", "open")),
        },
        Binding {
            key: "1 / 2 / 3 / 0",
            help: "Accept ours / theirs / both / result",
            footer: None,
        },
        Binding {
            key: "[ / ]",
            help: "Previous / next conflict in this file",
            footer: None,
        },
        Binding {
            key: "b",
            help: "Toggle the common ancestor",
            footer: None,
        },
        Binding {
            key: "Ctrl-s",
            help: "Save resolved file; v stages and continues",
            footer: Some(("Ctrl-s", "save")),
        },
        Binding {
            key: "Ctrl-r",
            help: "Discard draft and reload from disk",
            footer: None,
        },
        Binding {
            key: "u / Ctrl-z",
            help: "Undo decision / undo text while editing",
            footer: None,
        },
        Binding {
            key: "PgUp/PgDn, ←/→",
            help: "Scroll vertically / horizontally",
            footer: None,
        },
        Binding {
            key: "l",
            help: "Model settles each hunk, claude the rest",
            footer: Some(("l", "model")),
        },
        Binding {
            key: "c",
            help: "Hand it to an agent here (its own harness)",
            footer: Some(("c", "agent")),
        },
        Binding {
            key: "C",
            help: "The same, inside the Terrarium sandbox",
            footer: None,
        },
        Binding {
            key: "v",
            help: "Check the resolution, then continue the flow",
            footer: Some(("v", "validate")),
        },
        Binding {
            key: "a",
            help: "Abort merge, rebase or cherry-pick",
            footer: Some(("a", "abort")),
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

pub(super) const DELETE_BRANCH: Section = Section {
    title: "Delete branch",
    pane: None,
    bindings: &[
        Binding {
            key: "Tab / j/k",
            help: "Move between the delete options",
            footer: Some(("Tab", "field")),
        },
        Binding {
            key: "space",
            help: "Toggle the selected option",
            footer: Some(("Space", "toggle")),
        },
        Binding {
            key: "Enter",
            help: "Delete with the chosen options",
            footer: Some(("Enter", "confirm")),
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
        Binding {
            key: "click",
            help: "Toggle an option, or a key on the line",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const STASH: Section = Section {
    title: "Stash",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between stash entries",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "space / Enter",
            help: "Apply the entry, keep it in the stash",
            footer: Some(("space", "apply")),
        },
        Binding {
            key: "g",
            help: "Pop: apply the entry, then drop it",
            footer: Some(("g", "pop")),
        },
        Binding {
            key: "d",
            help: "Drop the entry (confirms)",
            footer: Some(("d", "drop")),
        },
        Binding {
            key: "n",
            help: "Stash the working changes, named",
            footer: Some(("n", "new")),
        },
        Binding {
            key: "Esc",
            help: "Stop naming, then close",
            footer: Some(("Esc", "close")),
        },
        Binding {
            key: "wheel / click",
            help: "Select an entry",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const UNDO: Section = Section {
    title: "Undo",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between the steps to undo",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "Enter",
            help: "Go back there, files too (confirms)",
            footer: Some(("Enter", "go back")),
        },
        Binding {
            key: "s",
            help: "Go back, the files as they are (confirms)",
            footer: Some(("s", "keep files, staged")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
        Binding {
            key: "wheel / click",
            help: "Select a step",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
