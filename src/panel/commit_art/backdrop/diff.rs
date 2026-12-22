//! The diff itself scrolling up past the reader, and being read.

use super::rain::RAIN_GLYPHS;
use super::*;

/// Rows per second the diff scrolls.
const DIFF_SPEED: f32 = 4.0;
/// Seconds the reading beam takes to cross, and how far its glow trails.
const BEAM_S: f32 = 2.8;
const BEAM_TRAIL: f32 = 16.0;
/// Seconds between tokens the beam knocks loose, and how long one falls.
const TOKEN_S: f32 = 0.05;
const TOKEN_FALL_S: f32 = 0.8;
/// Seconds the change takes to be applied once the message arrives.
const APPLY_S: f32 = 1.4;

/// The diff scrolling up behind everything: the very lines the model is
/// reading, highlighted the way the diff pane highlights them and in the
/// colours a diff is read in. The change itself is what the wait is about, so
/// the backdrop shows it rather than a stand-in; it loops round, so a wait
/// long enough sees all of it go past. Only a diff too large to have been
/// kept falls back to abstract glyphs.
///
/// A beam reads it, lighting what it passes over and sending bits of it down
/// to the network. When the message arrives the change is applied instead: the
/// removed lines come apart and the added ones light up.
pub(super) fn draw_diff(
    canvas: &mut Canvas,
    feed: &Feed,
    width: usize,
    ground: usize,
    t: f32,
    since: Option<f32>,
) {
    if feed.lines.is_empty() {
        draw_glyph_diff(canvas, width, ground, t);
        read(canvas, feed, width, ground, t);
        return;
    }
    let offset = (t * DIFF_SPEED) as usize;
    for y in 0..ground {
        let line = &feed.lines[(y + offset) % feed.lines.len()];
        // Lines nearer the top have been read and fade; the newest arrive
        // bright at the bottom.
        let depth = 0.55 + 0.45 * (y as f32 / ground.max(1) as f32);
        let applied = since.map_or(0.0, |s| (s / APPLY_S).min(1.0));
        let side = line.first().map_or(' ', |&(c, _)| c);
        for (x, &(c, color)) in line.iter().take(width).enumerate() {
            let going = side == '-' && applied > 0.0;
            if c == ' ' || (going && (hash(x, y + offset) % 100) as f32 <= applied * 100.0) {
                continue;
            }
            let color = match side {
                '-' if going => mix(color, Color::Rgb(255, 120, 60), applied),
                '+' => mix(color, Color::Rgb(170, 255, 180), applied * 0.6),
                _ => color,
            };
            canvas.put(x, y, c, Style::default().fg(dim(color, depth)));
        }
    }
    if since.is_none() {
        read(canvas, feed, width, ground, t);
    }
}

/// Where the beam is at `t`. It runs off the edge before it starts over, so
/// its glow has gone from the far side when it comes back in.
fn beam(width: usize, t: f32) -> f32 {
    (t / BEAM_S).fract() * (width as f32 + BEAM_TRAIL)
}

/// The beam over what is on the canvas, and the tokens it has knocked loose
/// on their way down, falling faster as they go.
fn read(canvas: &mut Canvas, feed: &Feed, width: usize, ground: usize, t: f32) {
    let at = beam(width, t);
    for row in canvas.cells.iter_mut().take(ground) {
        for (x, (c, style)) in row.iter_mut().enumerate() {
            let behind = at - x as f32;
            if *c == ' ' || !(0.0..BEAM_TRAIL).contains(&behind) {
                continue;
            }
            if let Some(ink) = style.fg {
                let glow = (1.0 - behind / BEAM_TRAIL).powi(2);
                *style = style.fg(mix(ink, Color::Rgb(255, 250, 215), glow));
            }
        }
    }
    let newest = (t / TOKEN_S) as usize;
    let falling = (TOKEN_FALL_S / TOKEN_S) as usize;
    for token in newest.saturating_sub(falling)..=newest {
        let loosed = token as f32 * TOKEN_S;
        let age = ((t - loosed) / TOKEN_FALL_S).clamp(0.0, 1.0);
        let x = beam(width, loosed) as usize;
        let row = hash(token, 41) as usize % ground.max(1);
        let picked = if feed.lines.is_empty() {
            let pick = hash(token, 43) % RAIN_GLYPHS.len() as u64;
            Some((RAIN_GLYPHS[pick as usize], DIFF_ADDED))
        } else {
            let line = (row + (loosed * DIFF_SPEED) as usize) % feed.lines.len();
            feed.lines[line].get(x).copied()
        };
        let Some((c, ink)) = picked.filter(|&(c, _)| c != ' ') else {
            continue;
        };
        let y = row + ((ground - row) as f32 * age * age) as usize;
        if x < width && y < ground {
            let color = mix(Color::Rgb(255, 250, 215), ink, age);
            let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
            canvas.put(x, y, c, style);
        }
    }
}

/// The stand-in for a diff there is nothing left of: lines of the right
/// shape in the right colours, drawn as runs of glyphs.
fn draw_glyph_diff(canvas: &mut Canvas, width: usize, ground: usize, t: f32) {
    let offset = (t * DIFF_SPEED) as usize;
    for y in 0..ground {
        let line = y + offset;
        let seed = hash(line, 3);
        let (sign, color) = match seed % 7 {
            0 | 1 => ('+', DIFF_ADDED),
            2 => ('-', DIFF_REMOVED),
            3 => continue,
            _ => (' ', DIFF_CONTEXT),
        };
        // Lines nearer the top have been read and fade; the newest arrive
        // bright at the bottom.
        let depth = 0.55 + 0.45 * (y as f32 / ground.max(1) as f32);
        let indent = 1 + (seed >> 8) as usize % 4 * 4;
        let len = 6 + (seed >> 16) as usize % (width * 7 / 10).max(1);
        let style = Style::default().fg(dim(color, depth));
        canvas.put(0, y, sign, style);
        let mut x = indent + 1;
        let end = (x + len).min(width.saturating_sub(1));
        while x < end {
            let word = 2 + (hash(line, x) % 6) as usize;
            for _ in 0..word {
                if x >= end {
                    break;
                }
                let glyph = RAIN_GLYPHS[(hash(line, x + 99) % RAIN_GLYPHS.len() as u64) as usize];
                canvas.put(x, y, glyph, style);
                x += 1;
            }
            x += 1;
        }
    }
}
