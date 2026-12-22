//! Picking single lines of the hunk under the cursor.
//!
//! Enter on a hunk moves the cursor inside it, over the lines it adds and
//! removes. `x` marks lines; `space` stages or unstages the marked ones, or
//! the one under the cursor when none are, and `d` throws them away after
//! asking. The diff is shown unified meanwhile, since side by side puts two
//! lines on one row.

use std::collections::BTreeSet;
use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::hunks;
use crate::git::hunk::{HunkOp, HunkSide};
use crate::state::{AppState, LinePick, PendingAction};
use crate::ui;

pub(super) fn enter(state: &mut AppState) {
    let Some((_, hunk)) = hunks::actionable(state) else {
        return;
    };
    let Some(first) = hunk.hunk.changed_lines().next() else {
        return;
    };
    state.line_pick = Some(LinePick {
        hunk,
        at: first,
        marked: BTreeSet::new(),
    });
    keep_in_view(state);
}

/// A key while lines are being picked. False when it is not one of these, and
/// the picking ends so the pane can act on it.
pub(super) fn handle_key(state: &mut AppState, key: KeyEvent) -> bool {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        state.line_pick = None;
        return false;
    }
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => step(state, true),
        KeyCode::Char('k') | KeyCode::Up => step(state, false),
        KeyCode::Char('x') => {
            if let Some(pick) = state.line_pick.as_mut()
                && !pick.marked.remove(&pick.at)
            {
                pick.marked.insert(pick.at);
            }
            step(state, true);
        }
        KeyCode::Char(' ') => toggle_stage(state),
        KeyCode::Char('d') => discard(state),
        KeyCode::Enter => state.line_pick = None,
        _ => {
            state.line_pick = None;
            return false;
        }
    }
    true
}

fn step(state: &mut AppState, forward: bool) {
    if let Some(pick) = state.line_pick.as_mut() {
        let at = pick.at;
        let next = if forward {
            pick.hunk.hunk.changed_lines().find(|line| *line > at)
        } else {
            pick.hunk.hunk.changed_lines().rfind(|line| *line < at)
        };
        pick.at = next.unwrap_or(at);
    }
    keep_in_view(state);
}

fn toggle_stage(state: &mut AppState) {
    let Some(pick) = state.line_pick.clone() else {
        return;
    };
    let op = match pick.hunk.side {
        HunkSide::Worktree => HunkOp::Stage,
        HunkSide::Staged => HunkOp::Unstage,
        HunkSide::Committed => return,
    };
    state.pending_action = Some(action(op, pick));
}

fn discard(state: &mut AppState) {
    let Some(pick) = state.line_pick.clone() else {
        return;
    };
    if !hunks::can_discard(state, &pick.hunk) {
        return;
    }
    let lines: Vec<String> = pick
        .picked()
        .iter()
        .take(6)
        .map(|at| pick.hunk.hunk.lines[*at].to_patch_line())
        .collect();
    let question = match pick.picked().len() {
        1 => format!("Discard this line of {}?", pick.hunk.path),
        count => format!("Discard these {count} lines of {}?", pick.hunk.path),
    };
    state.confirm_action(
        "Discard lines",
        question,
        lines.join("\n"),
        action(HunkOp::Discard, pick),
    );
}

fn action(op: HunkOp, pick: LinePick) -> PendingAction {
    PendingAction::ApplyLines {
        op,
        lines: pick.picked(),
        hunk: Box::new(pick.hunk),
    }
}

/// After the diff was read again: go on picking in the hunk that is there now,
/// from the line after the ones just dealt with, or stop when it is gone.
pub(super) fn settle(state: &mut AppState) {
    let Some(pick) = state.line_pick.take() else {
        return;
    };
    let Some((_, hunk)) = hunks::current(state) else {
        return;
    };
    if hunk == pick.hunk {
        state.line_pick = Some(pick);
        return;
    }
    if (hunk.side, &hunk.path) != (pick.hunk.side, &pick.hunk.path) {
        return;
    }
    let next = hunk
        .hunk
        .changed_lines()
        .find(|line| *line >= pick.at)
        .or_else(|| hunk.hunk.changed_lines().next_back());
    if let Some(at) = next {
        state.line_pick = Some(LinePick {
            hunk,
            at,
            marked: BTreeSet::new(),
        });
        keep_in_view(state);
    }
}

/// Stop picking once scrolling has taken the line under the cursor off the
/// screen, so `space` never acts on something out of sight.
pub(super) fn follow_scroll(state: &mut AppState) {
    let top = state.diff_offset as usize;
    let bottom = top + (state.diff_viewport_height as usize).max(1);
    if let Some(rows) = cursor_rows(state, state.diff_viewport_width)
        && (rows.end <= top || rows.start >= bottom)
    {
        state.line_pick = None;
    }
}

fn keep_in_view(state: &mut AppState) {
    let Some(rows) = cursor_rows(state, state.diff_viewport_width) else {
        return;
    };
    let height = (state.diff_viewport_height as usize).max(1);
    let top = state.diff_offset as usize;
    let offset = if rows.start < top {
        rows.start
    } else if rows.end > top + height {
        rows.end.saturating_sub(height).min(rows.start)
    } else {
        top
    };
    let max = super::max_scroll_offset(state) as usize;
    state.diff_offset = offset.min(max).min(u16::MAX as usize) as u16;
}

/// The rows of the diff drawn `width` wide the line under the cursor takes.
pub(super) fn cursor_rows(state: &AppState, width: u16) -> Option<Range<usize>> {
    line_rows(state, width, state.line_pick.as_ref()?.at)
}

/// The first row of each marked line.
pub(super) fn marked_rows(state: &AppState, width: u16) -> Vec<usize> {
    let Some(pick) = &state.line_pick else {
        return Vec::new();
    };
    pick.marked
        .iter()
        .filter_map(|at| Some(line_rows(state, width, *at)?.start))
        .collect()
}

fn line_rows(state: &AppState, width: u16, line: usize) -> Option<Range<usize>> {
    let pick = state.line_pick.as_ref()?;
    let hunk_row = hunks::cursor_row(state, width)?;
    let lines = &pick.hunk.hunk.lines;
    let rows_through = |count: usize| {
        let mut text = format!("{}\n", pick.hunk.hunk.header);
        for line in lines.iter().take(count) {
            text.push_str(&line.to_patch_line());
            text.push('\n');
        }
        ui::diff_text_line_count(&text, width)
    };
    (line < lines.len()).then(|| hunk_row + rows_through(line)..hunk_row + rows_through(line + 1))
}
