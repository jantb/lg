//! The backdrops behind the mascot, one to a file: code raining down, a
//! night sky, the diff scrolling past, a round of GLTron, a game of Snake,
//! the trench run, and two first-person ones drawn by the raycaster in
//! `raycast` — a Wolfenstein maze and a Doom base — and a row of Tetris
//! boards. A seed picks one and it stays for the whole wait. Each has an
//! ending of its own for when the first word of the message arrives.

use super::*;

mod diff;
mod doom;
mod grid;
mod night;
mod rain;
mod raycast;
mod snake;
mod tetris;
mod trench;
mod tron;
mod wolf3d;

/// The backgrounds a wait can be set against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backdrop {
    /// Code glyphs raining down.
    Rain,
    /// Stars twinkling under a moon, with the odd shooting star.
    Night,
    /// The diff itself scrolling up past the reader.
    Diff,
    /// Light cycles riding a round of GLTron.
    Tron,
    /// A snake hunting food and growing.
    Snake,
    /// The trench run: the Death Star, which goes up when the first word
    /// of the message flies in.
    Trench,
    /// A Wolfenstein maze walked in the first person, guards and all.
    Wolf3D,
    /// A Doom base walked in the first person, in the dark.
    Doom,
    /// Games of Tetris played side by side with blocks cut from the diff.
    Tetris,
}

pub(super) const BACKDROPS: [Backdrop; 9] = [
    Backdrop::Rain,
    Backdrop::Night,
    Backdrop::Diff,
    Backdrop::Tron,
    Backdrop::Snake,
    Backdrop::Trench,
    Backdrop::Wolf3D,
    Backdrop::Doom,
    Backdrop::Tetris,
];

impl Backdrop {
    /// The backdrop `seed` picks.
    pub(super) fn pick(seed: usize) -> Self {
        BACKDROPS[seed % BACKDROPS.len()]
    }

    /// Paint the sky, `width` cells across and `ground` rows deep, as it
    /// stands for `show`.
    pub(super) fn draw(self, canvas: &mut Canvas, show: Show<'_>, width: usize, ground: usize) {
        let Show {
            seed,
            ms,
            feed,
            boom,
            ..
        } = show;
        let t = ms as f32 / 1000.0;
        let since = boom.map(|at| ms.saturating_sub(at) as f32 / 1000.0);
        let mut put = |x: usize, y: usize, c: char, style: Style| canvas.put(x, y, c, style);
        match self {
            Backdrop::Rain => rain::draw_rain(canvas, show, width, ground),
            Backdrop::Night => night::draw_night(canvas, seed, width, ground, ms, since),
            Backdrop::Diff => diff::draw_diff(canvas, feed, width, ground, t, since),
            Backdrop::Tron => tron::frame(show, width, ground, &mut put),
            Backdrop::Snake => snake::frame(show, width, ground, &mut put),
            Backdrop::Trench => trench::frame(seed, width, ground, ms, boom, &mut put),
            Backdrop::Wolf3D => wolf3d::frame(show, width, ground, &mut put),
            Backdrop::Doom => doom::frame(show, width, ground, &mut put),
            Backdrop::Tetris => tetris::frame(show, width, ground, &mut put),
        }
    }
}
