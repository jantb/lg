//! The keys of committing: the message, its author, the push after it.

use super::super::{Binding, Section};

pub(super) const COMMIT_MODAL: Section = Section {
    title: "Commit modal",
    pane: None,
    bindings: &[
        Binding {
            key: "Ctrl+S",
            help: "Commit",
            footer: Some(("Ctrl+S", "commit")),
        },
        Binding {
            key: "Ctrl+P",
            help: "Commit and push",
            footer: None,
        },
        Binding {
            key: "Ctrl+T",
            help: "Toggle amend: edit the last commit instead",
            footer: Some(("Ctrl+T", "amend")),
        },
        Binding {
            key: "Enter",
            help: "New line",
            footer: Some(("Enter", "newline")),
        },
        Binding {
            key: "Ctrl+R",
            help: "Regenerate message",
            footer: Some(("Ctrl+R", "regen")),
        },
        Binding {
            key: "Ctrl+U",
            help: "Clear message",
            footer: Some(("Ctrl+U", "clear")),
        },
        Binding {
            key: "Ctrl+A / Ctrl+E",
            help: "Start or end of the message",
            footer: None,
        },
        Binding {
            key: "Home / End",
            help: "Start or end of the message",
            footer: None,
        },
        Binding {
            key: "Arrows",
            help: "Move the cursor",
            footer: None,
        },
        Binding {
            key: "Backspace",
            help: "Delete char",
            footer: None,
        },
        Binding {
            key: "Delete",
            help: "Delete the char to the right",
            footer: None,
        },
        Binding {
            key: "Esc",
            help: "Hide; generation continues in the background",
            footer: Some(("Esc", "hide")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const STAGE_ALL: Section = Section {
    title: "Stage all",
    pane: None,
    bindings: &[
        Binding {
            key: "y",
            help: "Stage everything, then commit",
            footer: Some(("y", "stage all")),
        },
        Binding {
            key: "n / Esc",
            help: "Cancel",
            footer: Some(("n/Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const AUTHOR_SETTINGS: Section = Section {
    title: "Author settings",
    pane: None,
    bindings: &[
        Binding {
            key: "Tab / arrows",
            help: "Switch field",
            footer: Some(("Tab", "field")),
        },
        Binding {
            key: "Enter",
            help: "Save repo-local author",
            footer: Some(("Enter", "save local")),
        },
        Binding {
            key: "Ctrl+L",
            help: "Save repo-local author",
            footer: Some(("Ctrl+L", "save local")),
        },
        Binding {
            key: "Ctrl+U",
            help: "Clear subtree rule",
            footer: Some(("Ctrl+U", "clear subtree")),
        },
        Binding {
            key: "Ctrl+X",
            help: "Clear repo-local author",
            footer: Some(("Ctrl+X", "clear local")),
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

pub(super) const PUSH_MODAL: Section = Section {
    title: "Push modal",
    pane: None,
    bindings: &[
        Binding {
            key: "Enter",
            help: "Push to origin",
            footer: Some(("Enter", "push")),
        },
        Binding {
            key: "f",
            help: "Diverged: force-push with lease (confirms)",
            footer: Some(("f", "force (lease)")),
        },
        Binding {
            key: "Esc",
            help: "Cancel",
            footer: Some(("Esc", "cancel")),
        },
        Binding {
            key: "click",
            help: "An option shown, as its key",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
