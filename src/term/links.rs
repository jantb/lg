//! OSC 8 links. vt100 has no hyperlink attribute, so use an internal
//! foreground colour for linked text. This lets the grid handle wrapping,
//! erasing, alternate screens and scrollback without a second screen model.
use super::graphics::Parser;
use std::collections::VecDeque;

const LIMIT: usize = 1024;

#[derive(Default)]
pub(crate) struct Links {
    targets: VecDeque<(u32, String)>,
    active: Option<u32>,
    next: u32,
    restore: Vec<u8>,
    sequence: Sequence,
}

#[derive(Default)]
enum Sequence {
    #[default]
    Text,
    Escape,
    Csi,
    String,
}

impl Links {
    pub fn osc(&mut self, params: &[&[u8]]) {
        let [b"8", _, parts @ ..] = params else {
            return;
        };
        self.active = None;
        let bytes = parts.join(&b';');
        if bytes.is_empty() || bytes.len() > 8192 {
            return;
        }
        let Ok(value) = String::from_utf8(bytes) else {
            return;
        };
        if value.chars().any(char::is_control) {
            return;
        }
        if let Some((id, _)) = self.targets.iter().find(|(_, s)| s == &value) {
            self.active = Some(*id);
            return;
        }
        if self.targets.len() == LIMIT {
            self.targets.pop_front();
        }
        self.next = (self.next + 1) % 0x100000;
        let id = 0x900000 | self.next;
        self.targets.push_back((id, value));
        self.active = Some(id);
    }

    pub fn target(&self, cell: &vt100::Cell) -> Option<&str> {
        let vt100::Color::Rgb(r, g, b) = cell.fgcolor() else {
            return None;
        };
        if r >> 4 != 0x9 || !cell.underline() || !cell.has_contents() {
            return None;
        }
        let key = u32::from_be_bytes([0, r, g, b]);
        // Entries are consecutive even as the oldest ones fall out.
        let age = self.next.wrapping_sub(key) & 0xfffff;
        self.targets
            .iter()
            .rev()
            .nth(age as usize)
            .filter(|(id, _)| *id == key)
            .map(|(_, s)| s.as_str())
    }
}

pub(super) fn escape(parser: &mut Parser) {
    let restore = std::mem::take(&mut parser.callbacks_mut().links.restore);
    if !restore.is_empty() {
        parser.process(&restore);
    }
    parser.process(b"\x1b");
    // OSC terminated by ST is dispatched on ESC, before its trailing backslash.
    parser.callbacks_mut().links.sequence = Sequence::Escape;
}

/// The PTY reader already splits on ESC. Keep the marker out of escape
/// sequences, including SGR changes made in the middle of a label.
pub(super) fn text(parser: &mut Parser, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let links = &parser.callbacks().links;
        if links.active.is_none() || matches!(links.sequence, Sequence::String) {
            let n = bytes
                .iter()
                .position(|b| *b == 7)
                .map_or(bytes.len(), |i| i + 1);
            parser.process(&bytes[..n]);
            if bytes[n - 1] == 7 {
                parser.callbacks_mut().links.sequence = Sequence::Text;
            }
            bytes = &bytes[n..];
            continue;
        }
        match links.sequence {
            Sequence::Text => {
                if links.restore.is_empty() {
                    let [_, r, g, b] = links.active.unwrap().to_be_bytes();
                    parser.callbacks_mut().links.restore = parser.screen().attributes_formatted();
                    parser.process(format!("\x1b[4;38;2;{r};{g};{b}m").as_bytes());
                }
                parser.process(bytes);
                return;
            }
            Sequence::Escape => {
                parser.callbacks_mut().links.sequence = match bytes[0] {
                    b'[' => Sequence::Csi,
                    b']' | b'P' | b'^' | b'X' => Sequence::String,
                    0x20..=0x2f => Sequence::Escape,
                    _ => Sequence::Text,
                };
            }
            Sequence::Csi => {
                if (0x40..=0x7e).contains(&bytes[0]) {
                    parser.callbacks_mut().links.sequence = Sequence::Text;
                }
            }
            Sequence::String => unreachable!(),
        }
        parser.process(&bytes[..1]);
        bytes = &bytes[1..];
    }
}

#[cfg(test)]
mod tests {
    use crate::term::graphics::{Graphics, parser};

    #[test]
    fn split_links_follow_wrapped_text_and_scrollback_and_restore_style() {
        for end in ["\x07", "\x1b\\"] {
            let mut parser = parser(2, 4, 10);
            let mut graphics = Graphics::default();
            let url = "https://example.org/a;b";
            let data = format!("\x1b[32mab\x1b]8;id=3;{url}{end}cd\x1b[1me\x1b]8;;{end}f\r\n");
            for byte in data.as_bytes() {
                graphics.process(&mut parser, &[*byte], |_| panic!());
            }
            parser.screen_mut().set_scrollback(1);
            let links = &parser.callbacks().links;
            let cell = |row, col| parser.screen().cell(row, col).unwrap();
            assert_eq!(links.target(cell(0, 1)), None);
            assert_eq!(links.target(cell(0, 2)), Some(url));
            assert_eq!(links.target(cell(1, 0)), Some(url));
            assert_eq!(links.target(cell(1, 1)), None);
            assert_eq!(cell(1, 1).fgcolor(), vt100::Color::Idx(2));
            assert!(cell(1, 1).bold());
            assert!(!cell(1, 1).underline());
            parser.screen_mut().set_scrollback(0);
            graphics.process(&mut parser, b"\x1b[Hnew", |_| panic!());
            assert_eq!(
                parser
                    .callbacks()
                    .links
                    .target(parser.screen().cell(0, 0).unwrap()),
                None
            );
        }
    }
}
