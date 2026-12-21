use super::{Command, Graphics, marks::MARKS};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::RgbaImage;
use ratatui::{buffer::Cell, style::Color};
use std::{
    collections::HashSet,
    io::{self, Write},
    sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering},
    },
};

// vt100 carries these cells through line wrapping, scrolling, erases and
// alternate-screen switches. Only the renderer turns them into host IDs.
const MARKER: char = '\u{10eeed}';
const PLACEHOLDER: char = '\u{10eeee}';

fn native() -> bool {
    static NATIVE: OnceLock<bool> = OnceLock::new();
    *NATIVE.get_or_init(|| {
        let term = std::env::var("TERM").unwrap_or_default();
        matches!(term.as_str(), "xterm-kitty" | "xterm-ghostty")
            || (!term.starts_with("screen")
                && !term.starts_with("tmux")
                && matches!(
                    std::env::var("TERM_PROGRAM").as_deref(),
                    Ok("ghostty" | "kitty")
                ))
    })
}

pub(super) struct Placement {
    pub image: u32,
    pub number: u32,
    pub key: u32,
    pub upload_bytes: usize,
    pub host: u32,
    cols: u32,
    rows: u32,
    virtual_only: bool,
    stationary: bool,
}

impl Placement {
    pub fn new(cmd: &Command) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        Self {
            image: cmd.id,
            number: cmd.placement,
            key: 0,
            upload_bytes: 0,
            host: NEXT.fetch_add(1, Ordering::Relaxed) % 0xfffffe + 1,
            cols: cmd.cols,
            rows: cmd.rows,
            virtual_only: cmd.virtual_only,
            stationary: cmd.stationary,
        }
    }

    pub fn place(mut self, parser: &mut super::Parser, pixels: &RgbaImage) -> Self {
        self.upload_bytes = pixels.len();
        let screen = parser.screen();
        let (row, col) = screen.cursor_position();
        let (height, width) = screen.size();
        let available = width.saturating_sub(col).max(1) as u32;
        let (cw, ch) = crate::term::pty::cell_pixels();
        let aspect =
            pixels.width() as f64 * f64::from(ch) / (pixels.height() as f64 * f64::from(cw));
        if self.cols == 0 {
            self.cols = if self.rows == 0 {
                pixels.width().div_ceil(u32::from(cw)).min(available)
            } else {
                (self.rows as f64 * aspect).round() as u32
            };
        }
        self.cols = self.cols.clamp(1, MARKS.len() as u32);
        if self.rows == 0 {
            self.rows = (self.cols as f64 / aspect).round() as u32;
        }
        self.rows = self.rows.clamp(1, MARKS.len() as u32);
        if self.virtual_only {
            return self;
        }
        let attrs = screen.attributes_formatted();
        let [_, r, g, b] = self.host.to_be_bytes();
        parser.process(format!("\x1b[0;38;2;{r};{g};{b}m").as_bytes());
        let rows = if self.stationary {
            self.rows.min(u32::from(height - row))
        } else {
            self.rows
        };
        for y in 0..rows {
            if y != 0 {
                parser.process(b"\n");
            }
            parser.process(format!("\x1b[{}G", col + 1).as_bytes());
            for x in 0..self.cols.min(available) {
                parser.process(
                    format!(
                        "\x1b[48;2;{};{};{}m{MARKER}",
                        y >> 8 << 1 | x >> 8,
                        y & 255,
                        x & 255
                    )
                    .as_bytes(),
                );
            }
        }
        parser.process(&attrs);
        if self.stationary {
            parser.process(format!("\x1b[{};{}H", row + 1, col + 1).as_bytes());
        }
        self
    }

    fn upload(&self, pixels: &RgbaImage, out: &mut impl Write) -> io::Result<()> {
        // A virtual placement draws nothing until matching cells are painted.
        // Quiet mode keeps replies out of lg's keyboard event stream.
        let mut chunks = pixels.as_raw().chunks(3072).peekable();
        write!(
            out,
            "\x1b_Ga=T,U=1,q=2,f=32,i={},s={},v={},c={},r={},",
            self.host,
            pixels.width(),
            pixels.height(),
            self.cols,
            self.rows
        )?;
        while let Some(chunk) = chunks.next() {
            let more = chunks.peek().is_some();
            write!(out, "m={};{}\x1b\\", u8::from(more), STANDARD.encode(chunk))?;
            if more {
                out.write_all(b"\x1b_Gq=2,")?;
            }
        }
        Ok(())
    }
}

impl Graphics {
    pub(crate) fn paint(&self, source: &vt100::Cell, target: &mut Cell) -> bool {
        let mut chars = source.contents().chars();
        let Some(kind @ (MARKER | PLACEHOLDER)) = chars.next() else {
            return false;
        };
        let id = match source.fgcolor() {
            vt100::Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
            vt100::Color::Idx(i) => u32::from(i),
            _ => return false,
        };
        let (placement, y, x) = if kind == MARKER {
            let vt100::Color::Rgb(high, y, x) = source.bgcolor() else {
                return false;
            };
            (
                self.placements.iter().find(|p| p.host == id),
                usize::from(y) + usize::from(high >> 1) * 256,
                usize::from(x) + usize::from(high & 1) * 256,
            )
        } else {
            let mut coord = || {
                chars
                    .next()
                    .and_then(|ch| MARKS.iter().position(|&m| m == ch))
                    .unwrap_or(0)
            };
            let (y, x) = (coord(), coord());
            let image = id | (coord() as u32) << 24;
            (
                self.placements
                    .iter()
                    .rev()
                    .find(|p| p.virtual_only && p.image == image),
                y,
                x,
            )
        };
        target.reset();
        if let Some(p) = placement
            && x < p.cols as usize
            && y < p.rows as usize
        {
            if native() {
                let [_, r, g, b] = p.host.to_be_bytes();
                target
                    .set_symbol(&format!("{PLACEHOLDER}{}{}", MARKS[y], MARKS[x]))
                    .set_fg(Color::Rgb(r, g, b));
            } else if let Some(img) = self.images.iter().find(|img| img.key == p.key) {
                let pixels = &img.pixels;
                let sample = |half: u32| {
                    let u = ((2 * x as u64 + 1) * u64::from(pixels.width()) / u64::from(2 * p.cols))
                        as u32;
                    let v = (u64::from(4 * y as u32 + 1 + 2 * half) * u64::from(pixels.height())
                        / u64::from(4 * p.rows)) as u32;
                    let [r, g, b, a] = pixels.get_pixel(u, v).0;
                    if a == 0 {
                        Color::Reset
                    } else {
                        Color::Rgb(r, g, b)
                    }
                };
                match (sample(0), sample(1)) {
                    (Color::Reset, Color::Reset) => (),
                    (Color::Reset, bottom) => {
                        target.set_char('▄').set_fg(bottom);
                    }
                    (top, bottom) => {
                        target.set_char('▀').set_fg(top).set_bg(bottom);
                    }
                }
            }
        }
        true
    }
}

#[derive(Default)]
pub(crate) struct Uploads(HashSet<u32>);

impl Uploads {
    pub(crate) fn sync<'a>(
        &mut self,
        sessions: impl Iterator<Item = &'a Graphics>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        if !native() {
            return Ok(());
        }
        let mut live = HashSet::new();
        for graphics in sessions {
            for p in &graphics.placements {
                live.insert(p.host);
                if !self.0.contains(&p.host)
                    && let Some(img) = graphics.images.iter().find(|img| img.key == p.key)
                {
                    p.upload(&img.pixels, out)?;
                }
            }
        }
        for id in self.0.difference(&live) {
            write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")?;
        }
        self.0 = live;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uploads_use_private_ids_quiet_chunks_and_virtual_placements() {
        let cmd = Command {
            id: 7,
            cols: 4,
            rows: 3,
            ..Default::default()
        };
        let a = Placement::new(&cmd);
        let b = Placement::new(&cmd);
        assert_ne!(a.host, b.host);
        let mut out = vec![];
        a.upload(&RgbaImage::new(32, 32), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with(&format!(
            "\x1b_Ga=T,U=1,q=2,f=32,i={},s=32,v=32,c=4,r=3,m=1;",
            a.host
        )));
        assert!(text.contains("\x1b\\\x1b_Gq=2,m=0;"));
        assert!(text.ends_with("\x1b\\"));
    }
}
