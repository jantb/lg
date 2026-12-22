//! Tetris for the sky above the commit scene: as many boards as fit side by
//! side, each played by a bot that looks at every way a piece can land and
//! takes the tidiest. The blocks are cut from the diff, two characters each,
//! in greens from its added lines and reds from its removed ones. When the
//! message arrives every board fills its gaps and clears at once.

use std::cell::RefCell;

use super::grid::{self, Rng, Sim};
use super::*;

const TICK_MS: u64 = 45;
/// Ticks a piece takes to fall a row while it is being steered. In place, it
/// is dropped.
const FALL_TICKS: u64 = 3;
/// Ticks a full row flashes before it goes.
const CLEAR_TICKS: u64 = 8;
/// Ticks the word stays up after the message has cleared a board.
const CHEER_TICKS: u64 = 34;
const COLS: usize = 10;
/// Cells a board takes: two to a block, a wall either side and a gap.
const BOARD_CELLS: usize = COLS * 2 + 2;
const GAP: usize = 3;

const ADDED: [Color; 3] = [
    Color::Rgb(46, 150, 84),
    Color::Rgb(38, 138, 130),
    Color::Rgb(108, 150, 48),
];
const REMOVED: [Color; 3] = [
    Color::Rgb(176, 62, 74),
    Color::Rgb(180, 98, 44),
    Color::Rgb(150, 60, 132),
];
const WALL: Color = Color::Rgb(84, 88, 118);

/// The seven pieces, as the squares they take.
const PIECES: [[(i32, i32); 4]; 7] = [
    [(0, 0), (1, 0), (2, 0), (3, 0)],
    [(0, 0), (1, 0), (0, 1), (1, 1)],
    [(0, 0), (1, 0), (2, 0), (1, 1)],
    [(1, 0), (2, 0), (0, 1), (1, 1)],
    [(0, 0), (1, 0), (1, 1), (2, 1)],
    [(0, 0), (0, 1), (1, 1), (2, 1)],
    [(2, 0), (0, 1), (1, 1), (2, 1)],
];

/// `piece` turned a quarter `turns` times, moved back to the corner.
fn turned(piece: usize, turns: usize) -> [(i32, i32); 4] {
    let mut squares = PIECES[piece];
    for _ in 0..turns {
        squares = squares.map(|(x, y)| (-y, x));
        let left = squares.iter().map(|s| s.0).min().unwrap_or(0);
        let top = squares.iter().map(|s| s.1).min().unwrap_or(0);
        squares = squares.map(|(x, y)| (x - left, y - top));
    }
    squares
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Block {
    color: Color,
    ink: [char; 2],
}

#[derive(Debug, Clone)]
struct Falling {
    squares: [(i32, i32); 4],
    x: i32,
    /// Above the board until it has come into view.
    y: i32,
    /// The column the bot wants it in.
    want: i32,
    blocks: [Block; 4],
}

struct Board {
    rows: usize,
    cells: Vec<Option<Block>>,
    falling: Option<Falling>,
    /// The rows going, and the tick they were filled on.
    clearing: Option<(Vec<usize>, u64)>,
    /// The tick the message cleared the board on.
    cheer: Option<u64>,
}

impl Board {
    fn new(rows: usize) -> Self {
        Self {
            rows,
            cells: vec![None; rows * COLS],
            falling: None,
            clearing: None,
            cheer: None,
        }
    }

    fn fits(&self, squares: &[(i32, i32); 4], x: i32, y: i32) -> bool {
        squares.iter().all(|&(sx, sy)| {
            let (cx, cy) = (x + sx, y + sy);
            (0..COLS as i32).contains(&cx)
                && cy < self.rows as i32
                && (cy < 0 || self.cells[cy as usize * COLS + cx as usize].is_none())
        })
    }

    /// The row a piece let go over column `x` comes to rest on.
    fn rest(&self, squares: &[(i32, i32); 4], x: i32, from: i32) -> i32 {
        let mut y = from;
        while self.fits(squares, x, y + 1) {
            y += 1;
        }
        y
    }

    /// How good the board is with `squares` landed at `x`, `y`: low, level
    /// and with nothing buried, or a row filled, which makes up for a lot.
    fn worth(&self, squares: &[(i32, i32); 4], x: i32, y: i32) -> f32 {
        let taken = |cx: usize, cy: usize| {
            self.cells[cy * COLS + cx].is_some()
                || squares
                    .iter()
                    .any(|&(sx, sy)| (x + sx, y + sy) == (cx as i32, cy as i32))
        };
        let full = (0..self.rows)
            .filter(|&cy| (0..COLS).all(|cx| taken(cx, cy)))
            .count();
        let mut heights = [0usize; COLS];
        let mut buried = 0;
        for (cx, height) in heights.iter_mut().enumerate() {
            let top = (0..self.rows).find(|&cy| taken(cx, cy));
            if let Some(top) = top {
                *height = self.rows - top;
                buried += (top..self.rows).filter(|&cy| !taken(cx, cy)).count();
            }
        }
        let steps: usize = heights.windows(2).map(|h| h[0].abs_diff(h[1])).sum();
        let over = squares.iter().filter(|&&(_, sy)| y + sy < 0).count();
        full as f32 * 0.76
            - heights.iter().sum::<usize>() as f32 * 0.51
            - buried as f32 * 0.6
            - steps as f32 * 0.18
            - over as f32 * 50.0
    }

    /// The turn and column that leave the board best off.
    fn plan(&self, piece: usize) -> ([(i32, i32); 4], i32) {
        let mut best = (f32::MIN, PIECES[piece], 0);
        for turns in 0..4 {
            let squares = turned(piece, turns);
            for x in 0..COLS as i32 {
                if !self.fits(&squares, x, -4) {
                    continue;
                }
                let worth = self.worth(&squares, x, self.rest(&squares, x, -4));
                if worth > best.0 {
                    best = (worth, squares, x);
                }
            }
        }
        (best.1, best.2)
    }

    /// The falling piece becomes part of the board; one that does not fit
    /// under the top ends the game, and the next starts on a clean board.
    fn land(&mut self, piece: Falling, tick: u64) {
        for (&(sx, sy), block) in piece.squares.iter().zip(piece.blocks) {
            let (x, y) = (piece.x + sx, piece.y + sy);
            if y < 0 {
                self.cells.fill(None);
                return;
            }
            self.cells[y as usize * COLS + x as usize] = Some(block);
        }
        let full: Vec<usize> = (0..self.rows)
            .filter(|&y| {
                self.cells[y * COLS..(y + 1) * COLS]
                    .iter()
                    .all(Option::is_some)
            })
            .collect();
        if !full.is_empty() {
            self.clearing = Some((full, tick));
        }
    }

    /// Take the cleared rows out and let what was over them down.
    fn collapse(&mut self, rows: &[usize]) {
        for &row in rows {
            self.cells.copy_within(0..row * COLS, COLS);
            self.cells[..COLS].fill(None);
        }
    }
}

struct Hall {
    key: (usize, usize),
    tick: u64,
    rng: Rng,
    boards: Vec<Board>,
    /// Runs of code from the diff, and whether each was added.
    code: Vec<([char; 2], bool)>,
}

impl Hall {
    fn blocks(&mut self) -> [Block; 4] {
        let at = self.rng.below(self.code.len());
        let shade = self.rng.below(3);
        std::array::from_fn(|i| {
            let added = self.code[at].1;
            Block {
                color: if added { ADDED[shade] } else { REMOVED[shade] },
                ink: self.code[(at + i) % self.code.len()].0,
            }
        })
    }

    fn play(&mut self, i: usize) {
        let tick = self.tick;
        if let Some((rows, since)) = &self.boards[i].clearing {
            if tick - since < CLEAR_TICKS {
                return;
            }
            let rows = rows.clone();
            self.boards[i].collapse(&rows);
            self.boards[i].clearing = None;
        }
        let Some(mut piece) = self.boards[i].falling.take() else {
            let next = self.rng.below(PIECES.len());
            let blocks = self.blocks();
            let (squares, want) = self.boards[i].plan(next);
            self.boards[i].falling = Some(Falling {
                squares,
                x: self.rng.below(COLS - 3) as i32,
                y: -2,
                want,
                blocks,
            });
            return;
        };
        let board = &mut self.boards[i];
        let aside = piece.x + (piece.want - piece.x).signum();
        if board.fits(&piece.squares, aside, piece.y) {
            piece.x = aside;
        }
        let steering = piece.x != piece.want;
        if steering && !tick.is_multiple_of(FALL_TICKS) {
            board.falling = Some(piece);
        } else if board.fits(&piece.squares, piece.x, piece.y + 1) {
            piece.y += 1;
            board.falling = Some(piece);
        } else {
            board.land(piece, tick);
        }
    }
}

impl Sim for Hall {
    const TICK_MS: u64 = TICK_MS;

    fn new(seed: usize, width: usize, height: usize, tick: u64) -> Self {
        let boards = (width + GAP) / (BOARD_CELLS + GAP);
        Self {
            key: (seed, width),
            tick,
            rng: Rng::new(seed ^ 0x1984),
            boards: (0..boards).map(|_| Board::new(height)).collect(),
            code: vec![(['+', '+'], true), (['-', '-'], false)],
        }
    }

    fn key(&self) -> (usize, usize) {
        self.key
    }

    fn tick(&self) -> u64 {
        self.tick
    }

    fn read(&mut self, feed: &Feed) {
        let mut code = Vec::new();
        for line in &feed.lines {
            let added = match line.first() {
                Some(('+', _)) => true,
                Some(('-', _)) => false,
                _ => continue,
            };
            let ink: Vec<char> = line.iter().map(|&(c, _)| c).filter(|&c| c != ' ').collect();
            code.extend(
                ink[1..]
                    .chunks_exact(2)
                    .map(|two| ([two[0], two[1]], added)),
            );
        }
        if !code.is_empty() {
            self.code = code;
        }
    }

    fn step(&mut self) {
        self.tick += 1;
        for i in 0..self.boards.len() {
            self.play(i);
        }
    }

    fn finish(&mut self) {
        for i in 0..self.boards.len() {
            let filler = self.blocks();
            let board = &mut self.boards[i];
            board.falling = None;
            let rows: Vec<usize> = (0..board.rows)
                .filter(|&y| {
                    board.cells[y * COLS..(y + 1) * COLS]
                        .iter()
                        .any(Option::is_some)
                })
                .collect();
            for &y in &rows {
                for x in 0..COLS {
                    board.cells[y * COLS + x].get_or_insert(filler[x % 4]);
                }
            }
            board.clearing = Some((rows, self.tick));
            board.cheer = Some(self.tick);
        }
    }

    fn draw(&self, ms: u64, height: usize, put: &mut dyn FnMut(usize, usize, char, Style)) {
        let Some(rows) = self.boards.first().map(|board| board.rows) else {
            return;
        };
        let mut grounded = grid::grounded(rows, height, put);
        let put = &mut grounded;
        let n = self.boards.len();
        let left = (self.key.1 - (n * (BOARD_CELLS + GAP) - GAP)) / 2;
        for (i, board) in self.boards.iter().enumerate() {
            let x0 = left + i * (BOARD_CELLS + GAP);
            let wall = Style::default().fg(WALL);
            for y in 0..rows {
                put(x0, y, '\u{2502}', wall);
                put(x0 + BOARD_CELLS - 1, y, '\u{2502}', wall);
            }
            let mut block = |x: usize, y: usize, b: &Block, lit: f32| {
                let white = Color::Rgb(255, 255, 255);
                let style = Style::default()
                    .bg(mix(b.color, white, lit))
                    .fg(mix(b.color, white, 0.55));
                for (side, &c) in b.ink.iter().enumerate() {
                    put(x0 + 1 + x * 2 + side, y, c, style);
                }
            };
            for (at, cell) in board.cells.iter().enumerate() {
                let (x, y) = (at % COLS, at / COLS);
                let Some(b) = cell else { continue };
                // A full row flashes, then goes from the middle outwards.
                let going = board
                    .clearing
                    .as_ref()
                    .filter(|(rows, _)| rows.contains(&y))
                    .map(|&(_, since)| {
                        let start = since * TICK_MS;
                        ms.saturating_sub(start) as f32 / (CLEAR_TICKS * TICK_MS) as f32
                    });
                let from_middle = (x as f32 - 4.5).abs() / 5.0;
                match going {
                    Some(k) if from_middle < (k - 0.4) / 0.6 => {}
                    Some(k) => block(x, y, b, 0.9 - 0.4 * k),
                    None => block(x, y, b, 0.0),
                }
            }
            if let Some(piece) = &board.falling {
                for (&(sx, sy), b) in piece.squares.iter().zip(&piece.blocks) {
                    if let Ok(y) = usize::try_from(piece.y + sy) {
                        block((piece.x + sx) as usize, y, b, 0.18);
                    }
                }
            }
            if board
                .cheer
                .is_some_and(|since| self.tick - since < CHEER_TICKS)
            {
                let word = "TETRIS!";
                let x = x0 + (BOARD_CELLS - word.len()) / 2;
                for (k, c) in word.chars().enumerate() {
                    let color = hue(ms as f32 / 700.0 + k as f32 / 9.0);
                    let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
                    put(x + k, rows / 2, c, style);
                }
            }
        }
    }
}

thread_local! {
    static HALLS: RefCell<Vec<Hall>> = const { RefCell::new(Vec::new()) };
}

/// Draw the boards for `show`, `width` by `height`.
pub(super) fn frame(
    show: Show<'_>,
    width: usize,
    height: usize,
    put: &mut dyn FnMut(usize, usize, char, Style),
) {
    grid::frame(&HALLS, show, width, height, put)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bot_clears_rows_and_keeps_the_game_going() {
        let mut hall = Hall::new(4, 24, 14, 0);
        let mut cleared = 0;
        for _ in 0..6_000 {
            let was_clearing = hall.boards[0].clearing.is_some();
            hall.step();
            if !was_clearing && let Some((rows, _)) = &hall.boards[0].clearing {
                cleared += rows.len();
            }
        }
        assert!(cleared > 20, "a decent player: {cleared} rows");
    }

    #[test]
    fn the_message_arriving_leaves_every_board_empty() {
        let mut hall = Hall::new(4, 120, 14, 0);
        for _ in 0..400 {
            hall.step();
        }
        assert!(
            hall.boards
                .iter()
                .all(|b| b.cells.iter().any(Option::is_some))
        );
        hall.finish();
        for _ in 0..CLEAR_TICKS {
            hall.step();
        }
        assert!(
            hall.boards
                .iter()
                .all(|b| b.cells.iter().all(Option::is_none))
        );
    }
}
