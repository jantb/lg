//! The keys of the settings, screen by screen.

use super::super::{Binding, Section};

pub(super) const MODEL_SETTINGS: Section = Section {
    title: "Model settings",
    pane: None,
    bindings: &[
        Binding {
            key: "Tab / Shift-Tab",
            help: "Move between fields",
            footer: None,
        },
        Binding {
            key: "Up / Down",
            help: "Move field, or step the open one",
            footer: Some(("Up/Down", "select")),
        },
        Binding {
            key: "Enter",
            help: "Open the field, or run what it does",
            footer: Some(("Enter", "open/confirm")),
        },
        Binding {
            key: "Ctrl+S",
            help: "Save model and per-checkout settings",
            footer: Some(("Ctrl+S", "save")),
        },
        Binding {
            key: "Ctrl+E",
            help: "Edit the commit-message prompt",
            footer: None,
        },
        Binding {
            key: "Ctrl+D",
            help: "Read language and message shape off history",
            footer: None,
        },
        Binding {
            key: "Ctrl+U",
            help: "Reset saved settings to defaults",
            footer: Some(("Ctrl+U", "reset")),
        },
        Binding {
            key: "Esc",
            help: "Leave the open field, then close",
            footer: Some(("Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS: Section = Section {
    title: "Settings",
    pane: None,
    bindings: &[
        Binding {
            key: "\u{2190} / \u{2192}",
            help: "Categories or fields",
            footer: Some(("\u{2190}/\u{2192}", "pane")),
        },
        Binding {
            key: "j/k",
            help: "Move; among categories, switch to one",
            footer: Some(("j/k", "move")),
        },
        Binding {
            key: "Tab / Shift-Tab",
            help: "Next / previous category",
            footer: None,
        },
        Binding {
            key: "Enter",
            help: "Edit the field, or toggle it",
            footer: Some(("Enter", "edit / toggle")),
        },
        Binding {
            key: "Ctrl-S",
            help: "Save this category",
            footer: Some(("Ctrl-S", "save")),
        },
        Binding {
            key: "s",
            help: "Scope: user, folder, repository, worktree",
            footer: Some(("s", "scope")),
        },
        Binding {
            key: "f",
            help: "Folder scope: choose the folder",
            footer: Some(("f", "folder")),
        },
        Binding {
            key: "/",
            help: "Filter the fields",
            footer: Some(("/", "filter")),
        },
        Binding {
            key: "r",
            help: "Reset the override at this scope (asks)",
            footer: Some(("r", "reset override")),
        },
        Binding {
            key: "Esc",
            help: "Close; asks first about unsaved edits",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_EDITING: Section = Section {
    title: "Settings: editing",
    pane: None,
    bindings: &[
        Binding {
            key: "Enter",
            help: "Keep the value",
            footer: Some(("Enter", "apply")),
        },
        Binding {
            key: "Shift-Enter",
            help: "New line, in a field that takes several",
            footer: Some(("Shift-Enter", "newline")),
        },
        Binding {
            key: "\u{2191}/\u{2193}",
            help: "Pick from the list, or step a number",
            footer: Some(("\u{2191}/\u{2193}", "pick")),
        },
        Binding {
            key: "Ctrl-U",
            help: "Clear the value",
            footer: Some(("Ctrl-U", "clear")),
        },
        Binding {
            key: "Ctrl-S",
            help: "Keep the value and save",
            footer: Some(("Ctrl-S", "apply and save")),
        },
        Binding {
            key: "Esc",
            help: "Leave the field as it was",
            footer: Some(("Esc", "cancel")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_WRITING: Section = Section {
    title: "Settings: Writing",
    pane: None,
    bindings: &[
        Binding {
            key: "v",
            help: "Preview the prompt the model is given",
            footer: Some(("v", "preview prompt")),
        },
        Binding {
            key: "Ctrl-L",
            help: "Model modal; derives style from history",
            footer: Some(("Ctrl-L", "derive style from history")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_MODELS: Section = Section {
    title: "Settings: Models",
    pane: None,
    bindings: &[Binding {
        key: "Ctrl-L",
        help: "Model modal: live model list, connectivity",
        footer: Some(("Ctrl-L", "model picker")),
    }],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_AGENTS: Section = Section {
    title: "Settings: Agents",
    pane: None,
    bindings: &[
        Binding {
            key: "n",
            help: "Add an agent",
            footer: Some(("n", "add agent")),
        },
        Binding {
            key: "D",
            help: "Delete the agent (gone once saved)",
            footer: Some(("D", "delete agent")),
        },
        Binding {
            key: "v",
            help: "Check the agents' versions",
            footer: Some(("v", "check versions")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_SANDBOX: Section = Section {
    title: "Settings: Sandbox",
    pane: None,
    bindings: &[
        Binding {
            key: "i",
            help: "Create the sandbox profile",
            footer: Some(("i", "create profile")),
        },
        Binding {
            key: "v",
            help: "Validate the profile",
            footer: Some(("v", "validate")),
        },
        Binding {
            key: "e",
            help: "Edit the profile",
            footer: Some(("e", "edit profile")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_BRANCHES: Section = Section {
    title: "Settings: Branches",
    pane: None,
    bindings: &[
        Binding {
            key: "n",
            help: "Add an environment",
            footer: Some(("n", "add environment")),
        },
        Binding {
            key: "p",
            help: "Add a promotion",
            footer: Some(("p", "add promotion")),
        },
        Binding {
            key: "D",
            help: "Remove the entry (gone once saved)",
            footer: Some(("D", "remove entry")),
        },
        Binding {
            key: "t",
            help: "Start from the trunk template",
            footer: Some(("t", "trunk template")),
        },
        Binding {
            key: "b",
            help: "Detect environments from the branches",
            footer: Some(("b", "detect from branches")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_ACTIVITY: Section = Section {
    title: "Settings: Activity",
    pane: None,
    bindings: &[Binding {
        key: "j/k",
        help: "Scroll the history",
        footer: Some(("j/k", "scroll history")),
    }],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const SETTINGS_SESSIONS: Section = Section {
    title: "Settings: Sessions",
    pane: None,
    bindings: &[
        Binding {
            key: "R",
            help: "Restart the session (twice if it is busy)",
            footer: Some(("R", "restart session")),
        },
        Binding {
            key: "x",
            help: "Close the session (twice if it is busy)",
            footer: Some(("x", "close session")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
