//! Kitty graphics in a child PTY. Only direct transfers are accepted. Never
//! forward child control strings or resolve paths outside a session's sandbox.
mod marks;
mod placement;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageReader, RgbaImage};
use placement::Placement;
pub(crate) use placement::Uploads;
use std::collections::VecDeque;
use std::io::{Cursor, Read};

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_PACKET: usize = 8192;

// Graphics clients often bracket a probe with a primary device attributes
// request, and wait for its response before deciding which protocol to use.
#[derive(Default)]
pub(crate) struct Queries {
    replies: Vec<u8>,
    pub(crate) links: super::links::Links,
}
pub(crate) type Parser = vt100::Parser<Queries>;

pub(crate) fn parser(rows: u16, cols: u16, history: usize) -> Parser {
    Parser::new_with_callbacks(rows, cols, history, Queries::default())
}

impl vt100::Callbacks for Queries {
    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        self.links.osc(params);
    }

    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        prefix: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        command: char,
    ) {
        if prefix.is_some() || self.replies.len() >= 1024 {
            return;
        }
        match (command, params) {
            ('c', [] | [[0]]) => self.replies.extend_from_slice(b"\x1b[?1;2c"),
            ('t', [[14]]) => {
                let (rows, cols) = screen.size();
                let (w, h) = super::pty::cell_pixels();
                self.replies.extend_from_slice(
                    format!(
                        "\x1b[4;{};{}t",
                        rows.saturating_mul(h),
                        cols.saturating_mul(w)
                    )
                    .as_bytes(),
                );
            }
            ('t', [[16]]) => {
                let (w, h) = super::pty::cell_pixels();
                self.replies
                    .extend_from_slice(format!("\x1b[6;{h};{w}t").as_bytes());
            }
            _ => (),
        }
    }
}

#[derive(Default)]
pub(crate) struct Graphics {
    escape: bool,
    apc: Option<Vec<u8>>,
    pending: Option<Transfer>,
    images: VecDeque<Picture>,
    placements: VecDeque<Placement>,
}

struct Picture {
    key: u32,
    id: u32,
    pixels: RgbaImage,
}

#[derive(Default)]
struct Transfer {
    command: Command,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Command {
    action: u8,
    id: u32,
    placement: u32,
    quiet: u32,
    more: bool,
    format: u32,
    width: u32,
    height: u32,
    compressed: bool,
    cols: u32,
    rows: u32,
    stationary: bool,
    virtual_only: bool,
    delete: u8,
    unsupported: bool,
}

impl Command {
    fn parse(header: &str) -> Option<Self> {
        let mut cmd = Self::default();
        for pair in header.split(',').filter(|s| !s.is_empty()) {
            let (key, value) = pair.split_once('=')?;
            let number = || value.parse().ok();
            match key {
                "a" => cmd.action = *value.as_bytes().first()?,
                "i" => cmd.id = number()?,
                "p" => cmd.placement = number()?,
                "q" => cmd.quiet = number()?,
                "m" => cmd.more = value == "1",
                "f" => cmd.format = number()?,
                "s" => cmd.width = number()?,
                "v" => cmd.height = number()?,
                "c" => cmd.cols = number()?,
                "r" => cmd.rows = number()?,
                "C" => cmd.stationary = value == "1",
                "U" => cmd.virtual_only = value == "1",
                "d" => cmd.delete = *value.as_bytes().first()?,
                "o" if value == "z" => cmd.compressed = true,
                "t" if value == "d" => (),
                "t" | "o" | "I" => cmd.unsupported = true,
                _ => (),
            }
        }
        Some(cmd)
    }
}

impl Transfer {
    fn decode(self) -> Option<RgbaImage> {
        let cmd = self.command;
        let mut bytes = self.bytes;
        if cmd.compressed {
            let mut out = vec![];
            flate2::read::ZlibDecoder::new(bytes.as_slice())
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut out)
                .ok()?;
            if out.len() > MAX_BYTES {
                return None;
            }
            bytes = out;
        }
        let valid =
            |w: u32, h: u32| w > 0 && h > 0 && u64::from(w) * u64::from(h) <= MAX_BYTES as u64 / 4;
        match cmd.format {
            100 => {
                let reader =
                    || ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
                let (w, h) = reader().into_dimensions().ok()?;
                if !valid(w, h) {
                    return None;
                }
                let mut png = reader();
                let mut limits = image::Limits::default();
                limits.max_alloc = Some(2 * MAX_BYTES as u64);
                png.limits(limits);
                Some(png.decode().ok()?.into_rgba8())
            }
            0 | 24 | 32 if valid(cmd.width, cmd.height) => {
                let channels = if cmd.format == 24 { 3 } else { 4 };
                if bytes.len() != (cmd.width * cmd.height) as usize * channels {
                    return None;
                }
                if channels == 3 {
                    let rgb = image::RgbImage::from_raw(cmd.width, cmd.height, bytes)?;
                    Some(image::DynamicImage::ImageRgb8(rgb).into_rgba8())
                } else {
                    RgbaImage::from_raw(cmd.width, cmd.height, bytes)
                }
            }
            _ => None,
        }
    }
}

impl Graphics {
    /// Hold ESC across reads. Feed ordinary output to vt100 in runs, placing
    /// each completed image at the cursor before processing subsequent text.
    pub(crate) fn process(
        &mut self,
        parser: &mut Parser,
        mut bytes: &[u8],
        mut reply: impl FnMut(&[u8]),
    ) {
        while let Some((&byte, rest)) = bytes.split_first() {
            if self.escape {
                self.escape = false;
                if let Some(packet) = self.apc.take() {
                    if byte == b'\\' {
                        if packet.len() <= MAX_PACKET
                            && let Some(body) = packet.strip_prefix(b"G")
                        {
                            self.packet(parser, body, &mut reply);
                        } else {
                            self.pending = None;
                        }
                        bytes = rest;
                        continue;
                    }
                    self.pending = None;
                }
                if byte == b'_' {
                    self.apc = Some(vec![]);
                    bytes = rest;
                    continue;
                }
                super::links::escape(parser);
            }
            if byte == 27 {
                self.escape = true;
                bytes = rest;
            } else if let Some(packet) = &mut self.apc {
                if matches!(byte, 0x18 | 0x1a) {
                    self.apc = None;
                    self.pending = None;
                } else if packet.len() <= MAX_PACKET {
                    packet.push(byte);
                }
                bytes = rest;
            } else {
                let end = bytes.iter().position(|b| *b == 27).unwrap_or(bytes.len());
                super::links::text(parser, &bytes[..end]);
                let responses = &mut parser.callbacks_mut().replies;
                if !responses.is_empty() {
                    reply(responses);
                    responses.clear();
                }
                bytes = &bytes[end..];
            }
        }
    }

    fn packet(&mut self, parser: &mut Parser, body: &[u8], reply: &mut impl FnMut(&[u8])) {
        let pending = self.pending.take();
        let Ok(body) = std::str::from_utf8(body) else {
            return;
        };
        let (header, data) = body.split_once(';').unwrap_or((body, ""));
        let Some(cmd) = Command::parse(header) else {
            return;
        };
        if cmd.action == b'd' {
            self.delete(&cmd);
            return;
        }
        let more = cmd.more;
        let mut transfer = pending.unwrap_or(Transfer {
            command: cmd,
            bytes: vec![],
        });
        let cmd = &transfer.command;
        let ok = !cmd.unsupported
            && STANDARD.decode_vec(data, &mut transfer.bytes).is_ok()
            && transfer.bytes.len() <= MAX_BYTES;
        if more && ok {
            self.pending = Some(transfer);
            return;
        }
        let (id, quiet, p) = (cmd.id, cmd.quiet, cmd.placement);
        let success = ok && self.apply(parser, transfer).is_some();
        if id != 0 && (quiet == 0 || (!success && quiet == 1)) {
            let status = if success {
                "OK"
            } else {
                "EINVAL:unsupported or invalid image"
            };
            let placement = if p == 0 {
                String::new()
            } else {
                format!(",p={p}")
            };
            reply(format!("\x1b_Gi={id}{placement};{status}\x1b\\").as_bytes());
        }
    }

    fn delete(&mut self, cmd: &Command) {
        let all = matches!(cmd.delete, 0 | b'a' | b'A');
        if !all && !matches!(cmd.delete, b'i' | b'I') {
            return;
        }
        self.placements.retain(|p| {
            !all && (p.image != cmd.id || (cmd.placement != 0 && cmd.placement != p.number))
        });
        if cmd.delete.is_ascii_uppercase() {
            self.images.retain(|img| {
                !all && (img.id != cmd.id || self.placements.iter().any(|p| p.image == img.id))
            });
        }
    }

    fn apply(&mut self, parser: &mut Parser, transfer: Transfer) -> Option<()> {
        let cmd = &transfer.command;
        let id = cmd.id;
        let action = cmd.action;
        let mut placement = Placement::new(cmd);
        match action {
            b'q' => return transfer.decode().map(drop),
            0 | b't' | b'T' => {
                let pixels = transfer.decode()?;
                self.images.retain(|img| img.id != id || id == 0);
                if id != 0 {
                    self.placements.retain(|p| p.image != id);
                }
                let mut used = self
                    .images
                    .iter()
                    .map(|img| img.pixels.len())
                    .sum::<usize>();
                while used + pixels.len() > MAX_BYTES || self.images.len() >= 128 {
                    let old = self.images.pop_front()?;
                    used -= old.pixels.len();
                    self.placements.retain(|p| p.key != old.key);
                }
                self.images.push_back(Picture {
                    id,
                    pixels,
                    key: placement.host,
                });
                if action != b'T' {
                    return Some(());
                }
            }
            b'p' => (),
            _ => return None,
        }
        let img = self.images.iter().rev().find(|img| img.id == id)?;
        placement.key = img.key;
        let placement = placement.place(parser, &img.pixels);
        if placement.number != 0 {
            self.placements
                .retain(|p| p.image != id || p.number != placement.number);
        }
        // A single stored picture can have many independent virtual placements.
        // Bound the bytes sent to the outer terminal as well as the local cache.
        let mut bytes = self
            .placements
            .iter()
            .map(|p| p.upload_bytes)
            .sum::<usize>();
        while bytes + placement.upload_bytes > MAX_BYTES || self.placements.len() >= 128 {
            bytes -= self.placements.pop_front()?.upload_bytes;
        }
        self.placements.push_back(placement);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{buffer::Cell, style::Color};

    #[test]
    fn split_probe_replies_before_device_attributes_and_rejects_file_access() {
        let mut parser = parser(4, 8, 0);
        let mut graphics = Graphics::default();
        let mut responses = vec![];
        for byte in
            b"hi\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c\x1b_Ga=T,t=f,i=42;L3RtcA==\x1b\\!"
        {
            graphics.process(&mut parser, &[*byte], |data| {
                responses.extend_from_slice(data)
            });
        }
        assert_eq!(parser.screen().contents(), "hi!");
        assert!(responses.starts_with(b"\x1b_Gi=31;OK\x1b\\\x1b[?1;2c\x1b_Gi=42;EINVAL"));
        assert!(graphics.images.is_empty());
    }

    #[test]
    fn chunked_png_can_be_placed_scrolled_and_deleted() {
        let mut parser = parser(2, 8, 10);
        let mut graphics = Graphics::default();
        let mut png = Cursor::new(Vec::new());
        RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let encoded = STANDARD.encode(png.into_inner());
        let (a, b) = encoded.split_at(8);
        let data = format!(
            "\x1b_Ga=t,f=100,i=9,m=1,q=2;{a}\x1b\\\x1b_Gm=0;{b}\x1b\\\x1b[31m\x1b_Ga=p,i=9,c=2,r=1,C=1,q=2\x1b\\"
        );
        for chunk in data.as_bytes().chunks(3) {
            graphics.process(&mut parser, chunk, |_| panic!("unexpected reply"));
        }
        assert_eq!(parser.screen().cursor_position(), (0, 0));
        assert_eq!(parser.screen().fgcolor(), vt100::Color::Idx(1));
        parser.process(b"\r\n\r\n");
        parser.screen_mut().set_scrollback(1);
        let cell = parser.screen().cell(0, 1).unwrap();
        let mut target = Cell::default();
        assert!(graphics.paint(cell, &mut target));
        assert_ne!(target.fg, Color::Reset);
        graphics.process(&mut parser, b"\x1b_Ga=d,d=I,i=9\x1b\\", |_| {});
        assert!(graphics.paint(parser.screen().cell(0, 1).unwrap(), &mut target));
        assert_eq!(target, Cell::default());
        assert!(graphics.images.is_empty());
    }

    #[test]
    fn oversized_packets_and_invalid_dimensions_do_not_poison_following_text() {
        let mut parser = parser(4, 8, 0);
        let mut graphics = Graphics::default();
        let data = format!(
            "\x1b_G{}\x1b\\\x1b_Ga=T,s=4294967295,v=4294967295;AAAA\x1b\\ok",
            "A".repeat(MAX_PACKET)
        );
        graphics.process(&mut parser, data.as_bytes(), |_| panic!());
        assert_eq!(parser.screen().contents(), "ok");
        assert!(graphics.images.is_empty());
    }
}
