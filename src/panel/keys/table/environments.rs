//! The keys of the environments pipeline.

use super::super::{Binding, Section};

pub(super) const ENVIRONMENTS: Section = Section {
    title: "Environments",
    pane: None,
    bindings: &[
        Binding {
            key: "j/k",
            help: "Move between environments",
            footer: Some(("j/k", "select")),
        },
        Binding {
            key: "g / G",
            help: "First / last environment",
            footer: None,
        },
        Binding {
            key: "Enter",
            help: "Preview promoting into it, then promote",
            footer: Some(("Enter", "preview promotion")),
        },
        Binding {
            key: "a",
            help: "Assign the selected branch to it",
            footer: Some(("a", "assign branch")),
        },
        Binding {
            key: ",",
            help: "Configure environments in Settings",
            footer: Some((",", "configure")),
        },
        Binding {
            key: "Esc",
            help: "Back from a preview, then close",
            footer: Some(("Esc", "close")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};

pub(super) const ENVIRONMENTS_PREVIEW: Section = Section {
    title: "Environments: preview",
    pane: None,
    bindings: &[
        Binding {
            key: "Enter",
            help: "Promote: move the branch as previewed",
            footer: Some(("Enter", "promote")),
        },
        Binding {
            key: "Esc",
            help: "Back to the pipeline",
            footer: Some(("Esc", "back to the pipeline")),
        },
    ],
    footer_meta: None,
    footer_order: &[],
};
