//! The keys of what opens over everything: help, prompts, search, errors.

use super::super::{Binding, Section};

pub(super) const HELP_OVERLAY: Section = Section {
    title: "Help overlay",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Scroll",
            footer: Some(("j/k", "scroll")),
        },
        Binding {
            key: "Ctrl-d / Ctrl-u",
            help: "Half a page down / up",
            footer: None,
        },
        Binding {
            key: "g / G",
            help: "Top / bottom",
            footer: Some(("g/G", "top/bot")),
        },
        Binding {
            key: "/",
            help: "Filter the rows; Enter keeps it, Esc clears",
            footer: Some(("/", "filter")),
        },
        Binding {
            key: "q / Esc",
            help: "Close",
            footer: Some(("q/Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const CONFIRM_PROMPTS: Section = Section {
    title: "Confirm prompts",
    pane: None,
    bindings: &[
        Binding {
            key: "y",
            help: "Confirm the destructive action",
            footer: Some(("y", "confirm")),
        },
        Binding {
            key: "n / Esc",
            help: "Cancel",
            footer: Some(("n/Esc", "cancel")),
        },
        Binding {
            key: "click",
            help: "The y or n/Esc button, as its key",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const ACTIONS: Section = Section {
    title: "Actions",
    pane: None,
    bindings: &[
        Binding {
            key: "type",
            help: "Search every action by what it does",
            footer: Some(("type", "search")),
        },
        Binding {
            key: "\u{2191}/\u{2193}",
            help: "Move between actions",
            footer: Some(("\u{2191}/\u{2193}", "select")),
        },
        Binding {
            key: "\u{2190}/\u{2192} Home/End",
            help: "Move the cursor in the search",
            footer: None,
        },
        Binding {
            key: "Enter",
            help: "Run it, where it can run from here",
            footer: Some(("Enter", "run")),
        },
        Binding {
            key: "Esc",
            help: "Close",
            footer: Some(("Esc", "close")),
        },
        Binding {
            key: "wheel / click",
            help: "Select an entry; Enter runs it",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const ERROR_DETAILS: Section = Section {
    title: "Error details",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Scroll",
            footer: Some(("j/k", "scroll")),
        },
        Binding {
            key: "y",
            help: "Copy the whole text",
            footer: Some(("y", "copy")),
        },
        Binding {
            key: "q / Esc",
            help: "Close",
            footer: Some(("q/Esc", "close")),
        },
        Binding {
            key: "wheel",
            help: "Scroll; a click outside closes it",
            footer: None,
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
