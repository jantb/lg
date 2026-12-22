//! The diff raining down the sky, a column of code to a drop.

use super::*;

/// What rains when there is no diff to take the characters from.
pub(super) const RAIN_GLYPHS: &[char] = &[
    '{', '}', '(', ')', '[', ']', ';', '=', '<', '>', '+', '-', '*', '/', '&', '|', '!', '?', ':',
    '.', '0', '1', 'f', 'n', 'x',
];

/// One sheet of rain. The far one is thin, slow and dark and the near one
/// falls in front of it, which is what gives the sky its depth.
struct Sheet {
    /// One drop in this many is there; the rest of the columns stay dry.
    density: u64,
    trail: usize,
    /// Rows a drop falls per second.
    speed: f32,
    light: f32,
    salt: usize,
}

const FAR: Sheet = Sheet {
    density: 2,
    trail: 5,
    speed: 5.0,
    light: 0.62,
    salt: 11,
};
const NEAR: Sheet = Sheet {
    density: 3,
    trail: 10,
    speed: 12.0,
    light: 1.0,
    salt: 7,
};

/// How long the frozen rain hangs, at the most, before a column lets go, and
/// how fast it then falls, in rows per second per second.
const HANG_S: f32 = 0.9;
const GRAVITY: f32 = 38.0;
/// When all of it has fallen and a thin rain sets in again.
const FALLEN_S: f32 = 1.7;

/// The diff falling down the background above the ground, each drop a few
/// characters of it in their own colours behind a bright head. When the
/// message arrives the rain stops in the air, turns to gold and drops.
pub(super) fn draw_rain(canvas: &mut Canvas, show: Show<'_>, width: usize, ground: usize) {
    if ground == 0 {
        return;
    }
    let t = show.ms as f32 / 1000.0;
    let Some(boom) = show.boom.map(|at| at as f32 / 1000.0).filter(|&at| t >= at) else {
        fall(canvas, show, &FAR, width, ground, t, None);
        fall(canvas, show, &NEAR, width, ground, t, None);
        return;
    };
    let since = t - boom;
    if since < FALLEN_S {
        fall(canvas, show, &FAR, width, ground, boom, Some(since));
        fall(canvas, show, &NEAR, width, ground, boom, Some(since));
    } else {
        fall(canvas, show, &FAR, width, ground, t, None);
    }
}

/// One sheet as it was at `t`, `stopped` seconds after it froze there.
fn fall(
    canvas: &mut Canvas,
    show: Show<'_>,
    sheet: &Sheet,
    width: usize,
    ground: usize,
    t: f32,
    stopped: Option<f32>,
) {
    let span = ground + sheet.trail;
    let salt = show.seed.wrapping_add(sheet.salt);
    for x in 0..width {
        let column = hash(x, salt);
        let pace = sheet.speed * (0.8 + 0.4 * ((column >> 8) % 100) as f32 / 100.0);
        let fallen = t * pace + ((column >> 16) % 1_000) as f32;
        let (head, drop) = (fallen as usize % span, fallen as usize / span);
        // Every time a column comes round it is another column's turn.
        let drop = hash(x.wrapping_add(salt), drop);
        if !drop.is_multiple_of(sheet.density) {
            continue;
        }
        let sunk = stopped.map_or(0, |since| {
            let hang = (column >> 24) as f32 % 100.0 / 100.0 * HANG_S;
            (GRAVITY * (since - hang).max(0.0).powi(2)) as usize
        });
        for back in 0..sheet.trail {
            let Some(y) = head.checked_sub(back) else {
                break;
            };
            let landed = y + sunk;
            if y >= ground || landed >= ground {
                continue;
            }
            // Read down the column, the drop is a run of the diff.
            let (glyph, ink) = show
                .feed
                .at((drop >> 8) as usize % FEED_CAP + y)
                .unwrap_or_else(|| {
                    let pick = hash(x, y ^ drop as usize) % RAIN_GLYPHS.len() as u64;
                    (RAIN_GLYPHS[pick as usize], Color::Rgb(70, 200, 120))
                });
            if glyph == ' ' {
                continue;
            }
            let fade = 1.0 - back as f32 / sheet.trail as f32;
            let flicker = 0.85 + 0.15 * (t * 17.0 + x as f32).sin();
            let lit = mix(
                ink,
                Color::Rgb(255, 255, 255),
                if back == 0 { 0.75 } else { 0.35 },
            );
            let mut color = dim(lit, sheet.light * fade * flicker);
            if let Some(since) = stopped {
                let gold = Color::Rgb(255, 214, 90);
                color = mix(color, dim(gold, sheet.light * fade.max(0.4)), since * 5.0);
            }
            let mut style = Style::default().fg(color);
            if back == 0 && sheet.light == 1.0 {
                style = style.add_modifier(Modifier::BOLD);
            }
            canvas.put(x, landed, glyph, style);
        }
    }
}
