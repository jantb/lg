//! The table itself: every section, its bindings, and the modal footers.

use super::{Binding, ModalFooter, Section, Tone};
use crate::state::Pane;

pub const SECTIONS: &[Section] = &[
    Section {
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
                key: "R",
                help: "Guided review (on main: what is not pushed)",
                footer: Some(("R", "guided review")),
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
    },
    Section {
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
            "o",
            "c",
            "a",
            "L",
            "p",
            "P",
            "f",
            "R",
            "?",
        ],
    },
    Section {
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
            "R",
            "?",
            "Ctrl-C / q",
        ],
    },
    Section {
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
            "Enter", "r", "m", "M", "d", "D", "o", "u", "y", "p", "a", "L", "f", "F", "R", "?",
        ],
    },
    Section {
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
                key: "/",
                help: "Filter by subject, sha or author",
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
        footer_meta: Some((4, "Commits")),
        footer_order: &["j/k", "Enter", "y", "t", "A", "p", "a", "L", "f", "R", "?"],
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
            "R", "space", "d", "] / [", "v", "o", "j/k", "C", "g/G", "p", "a", "L", "f", "?",
        ],
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
                key: "Ctrl+R",
                help: "Edit this checkout's review style guide",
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
        title: "Settings: Models",
        pane: None,
        bindings: &[Binding {
            key: "Ctrl-L",
            help: "Model modal: live model list, connectivity",
            footer: Some(("Ctrl-L", "model picker")),
        }],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
        title: "Settings: Activity",
        pane: None,
        bindings: &[Binding {
            key: "j/k",
            help: "Scroll the history",
            footer: Some(("j/k", "scroll history")),
        }],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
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
    },
    Section {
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
    },
    Section {
        title: "Guided review",
        pane: None,
        bindings: &[
            Binding {
                key: "\u{2192} / \u{2190}",
                help: "Next file (marks reviewed) / previous",
                footer: Some(("\u{2192}/\u{2190}", "step")),
            },
            Binding {
                key: "\u{2193} / \u{2191}",
                help: "Next / previous finding (final: pick)",
                footer: Some(("\u{2193}/\u{2191}", "finding")),
            },
            Binding {
                key: "j/k",
                help: "Move the cursor; scroll the whole change",
                footer: None,
            },
            Binding {
                key: "c / Enter",
                help: "Note on the line; final: go to finding",
                footer: Some(("c", "note")),
            },
            Binding {
                key: "x",
                help: "Delete the note on the line (press twice)",
                footer: None,
            },
            Binding {
                key: "r",
                help: "Review this file (or the whole change) again",
                footer: Some(("r", "redo")),
            },
            Binding {
                key: "e / o",
                help: "Edit at the cursor in $EDITOR / the IDE",
                footer: Some(("e", "edit")),
            },
            Binding {
                key: "O",
                help: "Open the pull request in the browser",
                footer: Some(("O", "browser")),
            },
            Binding {
                key: "f",
                help: "Have Claude fix the line's finding, or all",
                footer: Some(("f", "fix")),
            },
            Binding {
                key: "m",
                help: "Toggle the file reviewed",
                footer: None,
            },
            Binding {
                key: "t / click",
                help: "Tick off findings on the line or picked",
                footer: None,
            },
            Binding {
                key: "v",
                help: "Side by side / unified, as the diff pane",
                footer: Some(("v", "view")),
            },
            Binding {
                key: "u",
                help: "Jump to the next unreviewed file",
                footer: None,
            },
            Binding {
                key: "C",
                help: "Chat to fix this file or the whole change",
                footer: Some(("C", "chat")),
            },
            Binding {
                key: "< / > / drag",
                help: "Widen / narrow the chat",
                footer: None,
            },
            Binding {
                key: "J/K",
                help: "Scroll the commentary",
                footer: None,
            },
            Binding {
                key: "s",
                help: "All notes; for a PR, submit the review",
                footer: Some(("s", "notes")),
            },
            Binding {
                key: "y",
                help: "Copy every note as Markdown",
                footer: None,
            },
            Binding {
                key: "Y",
                help: "Copy what is open in this file",
                footer: None,
            },
            Binding {
                key: "R",
                help: "Read the change again",
                footer: None,
            },
            Binding {
                key: "b",
                help: "Branch, not pushed or whole codebase (badge)",
                footer: Some(("b", "scope")),
            },
            Binding {
                key: "g / G",
                help: "Overview / final review of the whole change",
                footer: Some(("G", "whole change")),
            },
            Binding {
                key: "M / badge",
                help: "Walk by concern or by issue",
                footer: Some(("M", "mode")),
            },
            Binding {
                key: "S",
                help: "Mark the files safe to skim reviewed",
                footer: None,
            },
            Binding {
                key: "X",
                help: "Reset notes, marks, ticks (press twice)",
                footer: None,
            },
            Binding {
                key: "?",
                help: "This help",
                footer: Some(("?", "help")),
            },
            Binding {
                key: "Esc / q",
                help: "Leave; progress and notes are kept",
                footer: Some(("Esc", "leave")),
            },
            Binding {
                key: "wheel / click",
                help: "Scroll; pick a step, reset or scope badge",
                footer: None,
            },
        ],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
        title: "Guided review: writing",
        pane: None,
        bindings: &[
            Binding {
                key: "Enter",
                help: "Send the note, question or request",
                footer: Some(("Enter", "send")),
            },
            Binding {
                key: "Alt-Enter",
                help: "New line (Ctrl-J too)",
                footer: Some(("Alt-Enter", "new line")),
            },
            Binding {
                key: "\u{2190}/\u{2192} Home/End",
                help: "Move the cursor",
                footer: None,
            },
            Binding {
                key: "Ctrl-U / Ctrl-W",
                help: "Clear it / delete the last word",
                footer: None,
            },
            Binding {
                key: "Esc",
                help: "Drop it",
                footer: Some(("Esc", "cancel")),
            },
        ],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
        title: "Guided review: chat",
        pane: None,
        bindings: &[
            Binding {
                key: "Ctrl-]",
                help: "Back to the review; the chat stays open",
                footer: Some(("Ctrl-]", "back to the review")),
            },
            Binding {
                key: "any other key",
                help: "Goes to Claude, Esc and Ctrl-C included",
                footer: None,
            },
        ],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
        title: "Guided review: notes",
        pane: None,
        bindings: &[
            Binding {
                key: "y",
                help: "Copy every note as Markdown",
                footer: Some(("y", "copy notes")),
            },
            Binding {
                key: "f",
                help: "Hand every note to Claude",
                footer: Some(("f", "claude fixes all")),
            },
            Binding {
                key: "j/k",
                help: "Scroll the notes",
                footer: Some(("j/k", "scroll")),
            },
            Binding {
                key: "Esc / q",
                help: "Back to the walk",
                footer: Some(("Esc", "back")),
            },
        ],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
        title: "Guided review: submit",
        pane: None,
        bindings: &[
            Binding {
                key: "Tab",
                help: "Comment, approve or request changes",
                footer: Some(("Tab", "verdict")),
            },
            Binding {
                key: "type",
                help: "The review's summary",
                footer: Some(("type", "summary")),
            },
            Binding {
                key: "Enter / Ctrl-S",
                help: "Submit the notes as one review",
                footer: Some(("Enter", "submit")),
            },
            Binding {
                key: "Alt-Enter",
                help: "New line in the summary",
                footer: None,
            },
            Binding {
                key: "Ctrl-Y",
                help: "Copy every note as Markdown",
                footer: Some(("Ctrl-Y", "copy")),
            },
            Binding {
                key: "Ctrl-F",
                help: "Hand every note to Claude",
                footer: None,
            },
            Binding {
                key: "Esc",
                help: "Back to the walk",
                footer: Some(("Esc", "back")),
            },
        ],
        footer_meta: None,
        footer_order: &[],
    },
    Section {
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
                key: "v",
                help: "Guided review of the pull request",
                footer: Some(("v", "guided review")),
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
    },
    Section {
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
                help: "Review a PR in its checkout; read an issue",
                footer: Some(("Enter", "review")),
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
    Section {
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
    },
];

/// Every modal footer, in the order its keys are printed.
pub const MODAL_FOOTERS: &[ModalFooter] = &[
    ModalFooter {
        section: "Commit modal",
        prefix: "Commit modal ",
        tone: Tone::Normal,
        order: &["Ctrl+S", "Enter", "Ctrl+T", "Ctrl+R", "Ctrl+U", "Esc"],
    },
    ModalFooter {
        section: "Stage all",
        prefix: "Commit ",
        tone: Tone::Caution,
        order: &["y", "n / Esc"],
    },
    ModalFooter {
        section: "Agent picker",
        prefix: "Start agent ",
        tone: Tone::Normal,
        order: &["j/k", "Enter", "Space", "c / x / p", "Esc"],
    },
    ModalFooter {
        section: "Repository actions",
        prefix: "Actions ",
        tone: Tone::Normal,
        order: &["j/k", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Push modal",
        prefix: "Push modal ",
        tone: Tone::Normal,
        order: &["Enter", "f", "Esc"],
    },
    ModalFooter {
        section: "New worktree",
        prefix: "New worktree ",
        tone: Tone::Normal,
        order: &["Tab / arrows", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Author settings",
        prefix: "Author ",
        tone: Tone::Normal,
        order: &["Tab / arrows", "Enter", "Ctrl+L", "Ctrl+U", "Ctrl+X", "Esc"],
    },
    ModalFooter {
        section: "Model settings",
        prefix: "Model ",
        tone: Tone::Normal,
        order: &["Up / Down", "Enter", "Ctrl+S", "Ctrl+U", "Esc"],
    },
    ModalFooter {
        section: "Settings",
        prefix: "Settings ",
        tone: Tone::Normal,
        order: &[
            "\u{2190} / \u{2192}",
            "j/k",
            "Enter",
            "Ctrl-S",
            "s",
            "f",
            "/",
            "r",
            "Esc",
        ],
    },
    ModalFooter {
        section: "Settings: editing",
        prefix: "Editing ",
        tone: Tone::Normal,
        order: &["Enter", "Shift-Enter", "Ctrl-U", "Ctrl-S", "Esc"],
    },
    ModalFooter {
        section: "Help overlay",
        prefix: "Help ",
        tone: Tone::Normal,
        order: &["j/k", "g / G", "/", "q / Esc"],
    },
    ModalFooter {
        section: "Branch actions",
        prefix: "Branches ",
        tone: Tone::Normal,
        order: &["j/k", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Conflict",
        prefix: "Conflict ",
        tone: Tone::Danger,
        order: &["j/k", "Enter", "Ctrl-s", "o", "v", "Esc"],
    },
    ModalFooter {
        section: "Delete branch",
        prefix: "Delete branch ",
        tone: Tone::Danger,
        order: &["Tab / j/k", "space", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Confirm prompts",
        prefix: "Confirm ",
        tone: Tone::Danger,
        order: &["y", "n / Esc"],
    },
    ModalFooter {
        section: "GitHub",
        prefix: "GitHub ",
        tone: Tone::Normal,
        order: &[
            "j/k", "Tab", "Enter", "o", "w", "v", "t", "a", "x", "c", "m", "D", "X", "n", "Esc",
        ],
    },
    ModalFooter {
        section: "Guided review",
        prefix: "Guided review ",
        tone: Tone::Normal,
        order: &[
            "\u{2192} / \u{2190}",
            "\u{2193} / \u{2191}",
            "b",
            "c / Enter",
            "r",
            "e / o",
            "O",
            "f",
            "v",
            "C",
            "g / G",
            "M / badge",
            "s",
            "?",
            "Esc / q",
        ],
    },
    ModalFooter {
        section: "Guided review: writing",
        prefix: "Writing ",
        tone: Tone::Normal,
        order: &["Enter", "Alt-Enter", "Esc"],
    },
    ModalFooter {
        section: "Guided review: chat",
        prefix: "Chat ",
        tone: Tone::Normal,
        order: &["Ctrl-]"],
    },
    ModalFooter {
        section: "Guided review: notes",
        prefix: "Notes ",
        tone: Tone::Normal,
        order: &["y", "f", "j/k", "Esc / q"],
    },
    ModalFooter {
        section: "Guided review: submit",
        prefix: "Submit review ",
        tone: Tone::Normal,
        order: &["Tab", "type", "Enter / Ctrl-S", "Ctrl-Y", "Esc"],
    },
    ModalFooter {
        section: "GitHub inbox",
        prefix: "Inbox ",
        tone: Tone::Normal,
        order: &["j/k", "Enter / v", "o", "d", "D", "r", "Tab", "Esc"],
    },
    ModalFooter {
        section: "GitHub issues",
        prefix: "Issues ",
        tone: Tone::Normal,
        order: &[
            "j/k",
            "c / Enter",
            "X",
            "o",
            "s",
            "r",
            "Ctrl-d / Ctrl-u",
            "Tab",
            "Esc",
        ],
    },
    ModalFooter {
        section: "GitHub issue answer",
        prefix: "Answer ",
        tone: Tone::Normal,
        order: &["Ctrl-S", "Enter", "PgUp / PgDn", "Esc"],
    },
    ModalFooter {
        section: "GitHub issue close",
        prefix: "Close issue ",
        tone: Tone::Danger,
        order: &["y", "n / Esc"],
    },
    ModalFooter {
        section: "GitHub repositories",
        prefix: "Repositories ",
        tone: Tone::Normal,
        order: &[
            "type",
            "\u{2191}/\u{2193}",
            "\u{2190}/\u{2192}",
            "Enter",
            "Ctrl-R",
            "Tab",
            "Esc",
        ],
    },
    ModalFooter {
        section: "GitHub review text",
        prefix: "Review ",
        tone: Tone::Normal,
        order: &["Enter", "Esc"],
    },
    ModalFooter {
        section: "GitHub merge",
        prefix: "Merge ",
        tone: Tone::Caution,
        order: &["j/k", "Space / \u{2190}\u{2192}", "Enter", "Esc"],
    },
    ModalFooter {
        section: "GitHub new pull request",
        prefix: "New pull request ",
        tone: Tone::Normal,
        order: &["Ctrl-S", "Tab / \u{2191}\u{2193}", "Enter", "Esc"],
    },
    ModalFooter {
        section: "GitHub close",
        prefix: "Close pull request ",
        tone: Tone::Danger,
        order: &["y", "n / Esc"],
    },
    ModalFooter {
        section: "GitHub conversations",
        prefix: "Conversations ",
        tone: Tone::Normal,
        order: &[
            "j/k",
            "C",
            "Enter / r",
            "Space",
            "e",
            "i",
            "h",
            "o",
            "Esc / q",
        ],
    },
    ModalFooter {
        section: "GitHub conversations: chat",
        prefix: "Chat ",
        tone: Tone::Normal,
        order: &["Ctrl-]"],
    },
    ModalFooter {
        section: "GitHub reply",
        prefix: "Reply ",
        tone: Tone::Normal,
        order: &["Enter", "Alt-Enter", "Esc"],
    },
    ModalFooter {
        section: "Environments",
        prefix: "Environments ",
        tone: Tone::Normal,
        order: &["j/k", "Enter", "a", ",", "Esc"],
    },
    ModalFooter {
        section: "Environments: preview",
        prefix: "Promote ",
        tone: Tone::Caution,
        order: &["Enter", "Esc"],
    },
    ModalFooter {
        section: "List filter",
        prefix: "Filter ",
        tone: Tone::Normal,
        order: &["type", "\u{2191}/\u{2193}", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Actions",
        prefix: "Actions ",
        tone: Tone::Normal,
        order: &["type", "\u{2191}/\u{2193}", "Enter", "Esc"],
    },
    ModalFooter {
        section: "Error details",
        prefix: "Error details ",
        tone: Tone::Normal,
        order: &["j/k", "y", "q / Esc"],
    },
    ModalFooter {
        section: "Stash",
        prefix: "Stash ",
        tone: Tone::Normal,
        order: &["j/k", "space / Enter", "g", "d", "n", "Esc"],
    },
];
