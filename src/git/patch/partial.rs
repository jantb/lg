//! Cutting a hunk down to some of its changed lines.

use std::collections::BTreeSet;

use super::{Hunk, LineKind, PatchLine};

/// Which side of the hunk is what the patch will be applied to, and so has to
/// be described in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The side before the change: the patch is applied forwards.
    Old,
    /// The side after the change: the patch is applied in reverse.
    New,
}

impl Hunk {
    /// The positions in `lines` that add or remove something.
    pub fn changed_lines(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| matches!(line.kind, LineKind::Added | LineKind::Removed))
            .map(|(at, _)| at)
    }

    /// This hunk with only the changes at `picked`, or `None` when that leaves
    /// no change, or one git has no way to write down.
    ///
    /// A change left out is dropped where `base` does not have the line, and
    /// is plain context where it does. Where the pick replaces lines, the ones
    /// left out beside them go behind it, so that picking the first of several
    /// replaced lines puts its replacement where it was, not after the rest.
    pub fn only(&self, picked: &BTreeSet<usize>, base: Base) -> Option<Hunk> {
        let (in_base, off_base) = match base {
            Base::Old => (LineKind::Removed, LineKind::Added),
            Base::New => (LineKind::Added, LineKind::Removed),
        };
        let replaces = self.runs_picking(picked, in_base);
        let mut lines: Vec<PatchLine> = Vec::new();
        // Lines held back until the run of changes they stand in moves on:
        // those of `base` left out going forwards, the picked ones it lacks
        // going in reverse.
        let mut held: Vec<PatchLine> = Vec::new();
        for (line, note, at) in self.lines_with_notes() {
            let is_picked = picked.contains(&at);
            let original = line.kind;
            let mut line = line.clone();
            if !is_picked && original == off_base {
                continue;
            }
            if !is_picked && original == in_base {
                line.kind = LineKind::Context;
            }
            let hold = replaces[at]
                && match base {
                    Base::Old => original == in_base && !is_picked,
                    Base::New => original == off_base,
                };
            let passes_held = match base {
                Base::Old => original == off_base,
                Base::New => original == in_base && !is_picked,
            };
            if !hold && !passes_held {
                lines.append(&mut held);
            }
            let target = if hold { &mut held } else { &mut lines };
            target.push(line);
            target.extend(note.cloned());
        }
        lines.append(&mut held);

        let hunk = self.with_lines(lines);
        (hunk.changed_lines().next().is_some() && hunk.newlines_make_sense()).then_some(hunk)
    }

    /// This hunk numbered to be applied on its own to its `base` side. Both
    /// sides start where that one does: git looks for the place from the start
    /// of the side the patch makes, which is off by whatever the file's other
    /// hunks add, and would settle for an identical block it finds there.
    pub fn placed_on(&self, base: Base) -> Hunk {
        // An empty side is numbered by the line before it.
        let beside = |start: usize, len: usize, other_len: usize| {
            if len == 0 {
                start + 1
            } else if other_len == 0 {
                start.saturating_sub(1)
            } else {
                start
            }
        };
        let (old_len, new_len) = (self.old_len, self.new_len);
        let (old_start, new_start) = match base {
            Base::Old => (self.old_start, beside(self.old_start, old_len, new_len)),
            Base::New => (beside(self.new_start, new_len, old_len), self.new_start),
        };
        if (old_start, new_start) == (self.old_start, self.new_start) {
            return self.clone();
        }
        Hunk {
            old_start,
            new_start,
            header: format!("@@ -{old_start},{old_len} +{new_start},{new_len} @@"),
            ..self.clone()
        }
    }

    /// For every line, whether the unbroken run of changes it is in has a
    /// picked line of `kind`.
    fn runs_picking(&self, picked: &BTreeSet<usize>, kind: LineKind) -> Vec<bool> {
        let mut out = Vec::with_capacity(self.lines.len());
        for run in self
            .lines
            .chunk_by(|a, b| (a.kind == LineKind::Context) == (b.kind == LineKind::Context))
        {
            let start = out.len();
            let picks = run
                .iter()
                .enumerate()
                .any(|(at, line)| line.kind == kind && picked.contains(&(start + at)));
            out.extend(std::iter::repeat_n(picks, run.len()));
        }
        out
    }

    /// Every real line with its position and the "no newline" note about it.
    fn lines_with_notes(&self) -> impl Iterator<Item = (&PatchLine, Option<&PatchLine>, usize)> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.kind != LineKind::NoNewline)
            .map(|(at, line)| {
                let note = self
                    .lines
                    .get(at + 1)
                    .filter(|next| next.kind == LineKind::NoNewline);
                (line, note, at)
            })
    }

    fn with_lines(&self, lines: Vec<PatchLine>) -> Hunk {
        let count = |side: LineKind| {
            lines
                .iter()
                .filter(|line| line.kind == LineKind::Context || line.kind == side)
                .count()
        };
        let (old_len, new_len) = (count(LineKind::Removed), count(LineKind::Added));
        // An empty side starts at line 0; one with lines in it cannot.
        let start = |start: usize, len: usize| if len > 0 { start.max(1) } else { start };
        let (old_start, new_start) = (
            start(self.old_start, old_len),
            start(self.new_start, new_len),
        );
        Hunk {
            old_start,
            old_len,
            new_start,
            new_len,
            header: format!("@@ -{old_start},{old_len} +{new_start},{new_len} @@"),
            lines,
        }
    }

    /// Whether every line without a newline is the last of the sides it is on.
    fn newlines_make_sense(&self) -> bool {
        self.lines.windows(2).enumerate().all(|(at, pair)| {
            if pair[1].kind != LineKind::NoNewline {
                return true;
            }
            self.lines[at + 2..].iter().all(|later| {
                matches!(
                    (pair[0].kind, later.kind),
                    (LineKind::Removed, LineKind::Added | LineKind::NoNewline)
                        | (LineKind::Added, LineKind::Removed | LineKind::NoNewline)
                )
            })
        })
    }
}
