//! Short effects over the panes for what has just been done to the history: a
//! tape rewinding when the branch goes back, and a dropped commit crumbling
//! out of the list. They are drawn over a finished frame and only change how
//! it looks for a moment, so nothing waits for them.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};

use super::commit_art::{dim, hash};
use crate::state::{AppState, GitEffect, GitEffectKind, Pane};

/// How long a crumbling row takes to be gone, out of the whole effect; the
/// rest of the list closes the gap in what is left.
const CRUMBLE_MS: u64 = 450;
const DUST: Color = Color::Rgb(214, 170, 96);
/// Milliseconds one picture of the tape's noise is held.
const NOISE_MS: u64 = 45;

/// Draw the effect that is running, if one is, over the frame.
pub fn render(state: &AppState, commits: Rect, main: Rect, frame: &mut Frame) {
    let Some(effect) = state.running_git_effect() else {
        return;
    };
    let age = state.animation_ms.saturating_sub(effect.started_ms);
    let buffer = frame.buffer_mut();
    match &effect.kind {
        GitEffectKind::Rewind => {
            rewind(buffer, inside(commits), age);
            // A session or GitHub in the main pane is not the branch's.
            if state.session_view().is_none() && !state.github_view() {
                rewind(buffer, inside(main), age);
            }
        }
        GitEffectKind::Crumble { sha, row, text } => {
            let Some(row) = row
                .checked_sub(state.commits_list.scroll)
                .filter(|_| state.filtered_rows(Pane::Commits).is_none())
            else {
                return;
            };
            let gone = !state.commits.iter().any(|commit| &commit.sha == sha);
            crumble(buffer, inside(commits), row, text, gone, age);
        }
    }
}

fn inside(pane: Rect) -> Rect {
    pane.inner(ratatui::layout::Margin::new(1, 1))
}

/// The picture of a tape run backwards: rows pulled sideways, a band of snow
/// rolling up, and the machine saying what it is doing.
fn rewind(buffer: &mut Buffer, area: Rect, age: u64) {
    if area.width < 4 || area.height == 0 {
        return;
    }
    let held = (age / NOISE_MS) as usize;
    let rows = area.height as f32;
    let settled = age as f32 / GitEffect::REWIND_MS as f32;
    // Two passes of the band, bottom to top.
    let band = rows * (1.0 - (settled * 2.0).fract());
    for y in 0..area.height {
        let noise = hash(y as usize, held);
        let near = (y as f32 - band).abs() < (rows / 8.0).max(1.0);
        let pull = if near { 9 } else { 2 };
        let pull = (pull as f32 * (1.0 - settled)).ceil() as u64;
        let by = (noise % (pull * 2 + 1)) as i32 - pull as i32;
        shift_row(buffer, area, area.y + y, by);
        if !near {
            continue;
        }
        for x in 0..area.width {
            let speck = hash(x as usize, held * 131 + y as usize);
            if speck.is_multiple_of(3) {
                let grey = 90 + (speck >> 8) as u8 % 130;
                buffer[(area.x + x, area.y + y)]
                    .set_symbol(["\u{2592}", "\u{2591}", "\u{2500}"][(speck >> 16) as usize % 3])
                    .set_style(Style::default().fg(Color::Rgb(grey, grey, grey)));
            }
        }
    }
    let label = " \u{25c0}\u{25c0} REW ";
    let width = label.chars().count() as u16;
    if area.width > width && (age / 160).is_multiple_of(2) {
        let style = Style::default()
            .fg(Color::White)
            .bg(Color::Rgb(30, 40, 150))
            .add_modifier(Modifier::BOLD);
        buffer.set_string(area.right() - width, area.y, label, style);
    }
}

/// Move what is on row `y` of `area` sideways by `by` cells, blank behind it.
fn shift_row(buffer: &mut Buffer, area: Rect, y: u16, by: i32) {
    let row: Vec<_> = (area.left()..area.right())
        .map(|x| buffer[(x, y)].clone())
        .collect();
    let blank = ratatui::buffer::Cell::default();
    for (i, x) in (area.left()..area.right()).enumerate() {
        let from = usize::try_from(i as i32 - by).ok();
        // A character two cells wide has to stay whole, which it does not at
        // the edge it is pushed over.
        let cell = from
            .and_then(|from| row.get(from))
            .filter(|cell| x + 1 < area.right() || cell.symbol().is_ascii())
            .unwrap_or(&blank);
        buffer[(x, y)] = cell.clone();
    }
}

/// The row falls to dust, then the rows under it close up from the top down.
/// `gone` is whether the list has been read again without it: from then on the
/// frame has the rows where they end up, and they are held back from there.
fn crumble(buffer: &mut Buffer, area: Rect, row: usize, text: &str, gone: bool, age: u64) {
    let Some(row) = u16::try_from(row).ok().filter(|row| *row < area.height) else {
        return;
    };
    let closing =
        age.saturating_sub(CRUMBLE_MS) as f32 / (GitEffect::CRUMBLE_MS - CRUMBLE_MS) as f32;
    let closed = (closing * (area.height - row) as f32) as u16;
    let gap = if gone { row + closed } else { row };
    if gone {
        for y in (gap + 1..area.height).rev() {
            for x in area.left()..area.right() {
                buffer[(x, area.y + y)] = buffer[(x, area.y + y - 1)].clone();
            }
        }
    }
    if gap >= area.height {
        return;
    }
    for x in area.left()..area.right() {
        buffer[(x, area.y + gap)] = ratatui::buffer::Cell::default();
    }
    if age >= CRUMBLE_MS {
        return;
    }
    let through = age as f32 / CRUMBLE_MS as f32;
    for (i, c) in text.chars().take(area.width as usize).enumerate() {
        if c == ' ' {
            continue;
        }
        // Each character lets go in its own time and falls as dust.
        let lets_go = (hash(i, 17) % 100) as f32 / 100.0 * 0.6;
        let falling = through - lets_go;
        let x = area.x + i as u16;
        if falling < 0.0 {
            let c = if c.is_ascii_graphic() { c } else { '\u{b7}' };
            buffer[(x, area.y + row)]
                .set_char(c)
                .set_style(Style::default().fg(DUST));
        } else {
            let y = row + (falling * falling * 22.0) as u16;
            if y < area.height {
                buffer[(x, area.y + y)]
                    .set_char(if falling < 0.15 { '\u{2022}' } else { '\u{b7}' })
                    .set_style(Style::default().fg(dim(DUST, 1.0 - falling)));
            }
        }
    }
}
