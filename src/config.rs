use ratatui::style::Color;

/// Languages offered for generated prose. Free text still works, so this is a
/// shortcut for the common picks rather than a closed set.
pub const PR_LANGUAGE_CHOICES: &[&str] = &[
    "English",
    "Norwegian",
    "Swedish",
    "Danish",
    "German",
    "French",
    "Spanish",
];
pub const COMMIT_PROMPT_PREFIX: &str = "\
Write a concise commit message for these staged changes.

Rules:
- First line format: `type(scope): summary` — scope is optional.
- type is one of: feat, fix, refactor, perf, docs, test, chore, build, ci, style.
- First line uses imperative mood, lowercase summary, and no trailing period.
- Keep it concise, but complete: never cut the summary short to fit a length.
- Describe the behavior change, not the files touched. Be specific.
- Prefer concrete user-visible outcomes over vague words like update, improve, or change.
- Use the change summary first; use the diff excerpt only for extra detail.
- Write exactly one line: no body and no blank line after it.
- Do not use emoji.
- Output ONLY the commit message. No prose, no quotes, no markdown, no code fences.

Examples:
- feat(llm): stream commit-message tokens
- fix(git): include untracked files in porcelain parse
- refactor(state): interleave dirs and files in tree rows
- perf(llm): reuse shared http client across requests
- feat(tui): show staged and unstaged counts in status panel
- feat(flow): retry release validation after conflict resolution

Staged changes:

";
pub const DEFAULT_PUSH_REMOTE: &str = "origin";
pub const BRANCH_MAIN: &str = "main";
pub const BRANCH_DEV: &str = "develop";
/// Second spelling of the dev deploy branch. Checkouts name it either way, and
/// both deploy the same environment, so lg accepts whichever one exists.
pub const BRANCH_DEV_SHORT: &str = "dev";
pub const BRANCH_TEST: &str = "test";
/// Dev deploy branch names in preference order.
pub const DEV_BRANCH_NAMES: [&str; 2] = [BRANCH_DEV, BRANCH_DEV_SHORT];

/// The branches the environments deploy from, other than the integration
/// branch: the ones a feature branch is released into. Read from the saved
/// configuration, or detected from the checkout's own branches when nothing
/// is saved, so a branch the checkout does not have is never one of them.
pub fn deploy_branches() -> Vec<String> {
    let branches = crate::preferences::load().config.branches;
    branches
        .environments
        .into_iter()
        .filter(|e| !e.branch.is_empty() && e.branch != branches.base)
        .map(|e| e.branch)
        .collect()
}

/// Whether the name is one lg deploys from rather than treating as a feature
/// branch.
pub fn is_deploy_branch_name(name: &str) -> bool {
    deploy_branches().iter().any(|b| b == name)
}

/// Deploy branches plus `main`, the branches lg refuses to treat as a feature
/// branch.
pub fn is_protected_branch_name(name: &str) -> bool {
    let branches = crate::preferences::load().config.branches;
    name == branches.base
        || branches.protected.iter().any(|b| b == name)
        || is_deploy_branch_name(name)
}

/// Deploy branch names for error messages, in promotion order.
pub fn deploy_branch_list() -> String {
    deploy_branches().join(", ")
}

/// Protected branch names for error messages, in promotion order.
pub fn protected_branch_list() -> String {
    let config = crate::preferences::load().config.branches;
    let mut names = config.protected;
    names.push(config.base);
    names.sort();
    names.dedup();
    names.join(", ")
}
pub const STATUS_BAR_HEIGHT: u16 = 1;
/// Lines of a diff the diff pane shows. Every line shown is highlighted and
/// wrapped, and a generated file or a vendored tree can run to millions; past
/// this the pane shows the start and says how much it left out.
pub const DIFF_LINE_CAP: usize = 20_000;
pub const STATUS_MSG_LIFETIME_SECS: i64 = 3;
/// Errors linger far longer than successes so a failure cannot scroll past unseen.
/// Esc dismisses one early.
pub const ERROR_MSG_LIFETIME_SECS: i64 = 30;
pub const BORDER_COLOR: Color = Color::LightBlue;
pub const TICK_MS: u64 = 250;

/// Redraw interval while the session on screen is writing: its output is the
/// echo of what is being typed into it, so it has to keep up with typing. About
/// 60 frames a second, and only for the session being looked at — one busy in
/// the background does not raise the rate.
pub const SESSION_TICK_MS: u64 = 16;
/// How long after the session on screen last wrote (or was typed into) it still
/// counts as live, and is polled at [`SESSION_TICK_MS`]. A key's echo comes back
/// within this.
pub const SESSION_LIVE_MS: u64 = 500;
/// Poll interval while a session is on screen but quiet: often enough that its
/// first output after a pause shows up without a visible lag.
pub const SESSION_QUIET_TICK_MS: u64 = 50;
/// Poll interval while sessions run out of sight: their output still has to be
/// read, so the tree's dots and attention marks stay true, but nothing of them
/// is on screen to be redrawn.
pub const BACKGROUND_SESSION_TICK_MS: u64 = 100;

/// How long one animation step lasts. Spinners and other frame-by-frame
/// animations advance on this clock rather than once per redraw, because the
/// redraw interval ranges from `ANIMATION_FRAME_MS` to `TICK_MS` and a
/// per-frame animation runs at whatever rate that happens to be.
pub const ANIMATION_STEP_MS: u64 = 120;
/// Redraw interval while something on screen is moving: a pulsing frame, a
/// settling status line, a running job's spinner. Colour fades are continuous
/// in time, so the more often they are drawn the smoother they look; about 30
/// frames a second is smooth enough without keeping a core busy for it.
pub const ANIMATION_FRAME_MS: u64 = 33;
/// The shortest the loop ever waits for input. Whatever a frame costs, the wait
/// after it never drops to nothing, so the loop cannot spin.
pub const MIN_POLL_MS: u64 = 4;
/// How many queued input events one frame may take before drawing again. A
/// trackpad sends wheel events far faster than lg redraws, so they are handled
/// in a batch rather than one per frame — but a flood must not starve the
/// redraw that makes the scrolling visible.
pub const MAX_EVENTS_PER_FRAME: usize = 64;

/// How much of a frame is held before any of it reaches the terminal.
///
/// Rust hands out a stdout that flushes every kilobyte, and a frame on a large
/// window is hundreds of them: the terminal is given the picture in pieces and
/// paints each piece as it arrives, so what is on screen is part of this frame
/// beside part of the last. Worse, ratatui only ever sends the cells that
/// changed, so a piece that arrived torn stays torn until something happens to
/// write over it. A buffer that holds a whole frame makes it one write.
pub const FRAME_BUFFER_BYTES: usize = 4 * 1024 * 1024;
pub const BACKGROUND_FETCH_INTERVAL_SECS: u64 = 300;
/// How often GitHub is asked what is waiting on the user. GitHub asks
/// notification pollers to keep to at least a minute; this keeps well clear.
pub const GITHUB_INBOX_INTERVAL_SECS: u64 = 300;
/// How long the file watcher has to fall quiet before the changes it reported
/// are refreshed. A save, a formatter run or a build arrives as a burst of
/// events, and one refresh after the burst shows the same thing as one per
/// event.
pub const FILE_EVENT_DEBOUNCE_MS: u64 = 250;
/// The longest a change waits for that quiet, so a file written to without
/// pause is still refreshed every so often.
pub const FILE_EVENT_MAX_WAIT_MS: u64 = 1_000;
pub const COMMIT_LIST_LIMIT: usize = 200;

pub const LEFT_COLUMN_WIDTH: u16 = 64;
pub const DIFF_PAGE: u16 = 20;
