use anyhow::Result;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::panel::text_input::TextInput;
use ratatui::{
    Frame,
    layout::{Constraint, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};
use std::collections::HashSet;

use crate::{
    git::FileEntry,
    state::{AppState, Modal, PendingAction, SPINNER_FRAMES, TreeKind, build_tree_rows},
    ui,
};

use super::commit_art;
use super::files::code_span;
use super::scroll;

#[derive(Debug, Clone)]
struct VisualLine {
    text: String,
    start: usize,
    len: usize,
}

/// The modal's footprint: most of the screen. A commit message is written
/// here and the diff it describes is read beside it, and both want room.
/// The commit modal is widescreen: as wide as it can be, and no taller than
/// sixteen by nine on screen (cells being twice as tall as wide), so the
/// scene in the message pane has room to spread out sideways.
pub(crate) fn modal_area(area: Rect) -> Rect {
    let w = (area.width * 92 / 100).clamp(60, 180).min(area.width);
    let h = (area.height * 9 / 10)
        .clamp(14, 60)
        .min(area.height)
        .min((w * 9 / 32).max(14));
    ui::centered(area, w, h)
}

/// The modal's rooms: the message being written, the staged files beside it,
/// and the key hints along the bottom, with the dividers that tell them apart.
struct Regions {
    editor: Rect,
    staged: Rect,
    footer: Rect,
    dividers: Vec<Rect>,
}

fn regions(area: Rect) -> Regions {
    let inner = ui::modal_inner(modal_area(area));
    let (rows, row_gaps) = ui::modal_row_areas(inner, &[Constraint::Min(3), Constraint::Length(1)]);
    let (cols, col_gaps) = ui::modal_column_areas(
        rows[0],
        &[Constraint::Percentage(65), Constraint::Percentage(35)],
    );
    Regions {
        editor: cols[0],
        staged: cols[1],
        footer: rows[1],
        dividers: [row_gaps, col_gaps].concat(),
    }
}

pub fn render(state: &AppState, area: Rect, frame: &mut Frame) {
    let modal = modal_area(area);
    let regions = regions(area);

    // The title names the pane and what is happening in it. The keys are along
    // the foot of the modal and how far the model has got is beside them, both
    // of which would run off the right edge of the top border if they were put
    // there instead.
    let (msg_view, msg_cursor, title_text, editable) = match state.generation() {
        Some(g) => {
            let spinner = SPINNER_FRAMES[state.animation_tick % SPINNER_FRAMES.len()];
            let title = format!("Commit message  {spinner} generating\u{2026}");
            (g.output.clone(), g.output.chars().count(), title, false)
        }
        None => (
            state.commit_message.clone(),
            state.commit_cursor,
            if let Some(sha) = &state.commit_reword {
                format!("Reword {sha}")
            } else if state.commit_amend {
                "Amend last commit".to_owned()
            } else {
                "Commit message".to_owned()
            },
            true,
        ),
    };

    let body_area = regions.editor;
    let author = state.commit_author.as_str();
    let title_text = if author.is_empty() {
        title_text
    } else {
        format!("{title_text} · {author}")
    };
    ui::modal_frame(frame, modal, &title_text);
    ui::draw_dividers(frame, &regions.dividers);
    if let Some(generation) = state.generation()
        && state.decorative_animations
    {
        // While the model works the box is a stage: the language's mascot
        // feeding the diff into a network. Before the first token it has the
        // whole box; as the message streams in, the text takes the rows it
        // needs at the top and the show goes on underneath, until the box
        // is full or the message is done and handed over for editing.
        let lang = commit_art::Language::dominant(
            state
                .files
                .iter()
                .filter(|e| e.x != ' ' && e.x != '?')
                .map(|e| e.path.as_str()),
        );
        let text_rows = if generation.output.is_empty() {
            0
        } else {
            visual_lines(&generation.output, body_area.width.max(1) as usize).len()
        }
        .min(body_area.height as usize);
        // The text is scrolled to keep its end in view, as the message
        // grows from the end; the box takes it all when the text is long
        // enough to have pushed the scene out.
        let visible = scrolled_lines(
            &msg_view,
            msg_cursor,
            body_area.width,
            body_area.height,
            state.commit_scroll_offset,
        );
        let visible = if text_rows > 0 {
            &visible[..text_rows.min(visible.len())]
        } else {
            &[]
        };
        let text: Vec<String> = visible.iter().map(|line| line.text.clone()).collect();
        let flights = flights(&generation.arrivals, visible, state.animation_ms);
        let lines = commit_art::stage(
            commit_art::Show {
                lang,
                seed: generation.scene,
                ms: state.animation_ms,
                feed: &generation.feed,
                boom: generation.first_output_ms,
            },
            body_area.width,
            body_area.height,
            &text,
            &flights,
        );
        frame.render_widget(Paragraph::new(lines), body_area);
    } else {
        let (visible_text, cursor) = visible_message_view(
            &msg_view,
            msg_cursor,
            body_area.width,
            body_area.height,
            state.commit_scroll_offset,
        );
        frame.render_widget(Paragraph::new(visible_text), body_area);
        if editable && body_area.width > 0 && body_area.height > 0 {
            frame.set_cursor_position(Position::new(
                body_area.x.saturating_add(cursor.0),
                body_area.y.saturating_add(cursor.1),
            ));
        }
    }

    let generating = state.generating();
    let hints = if generating {
        // What the model is doing, how long it has been at it, and how fast:
        // a wait of a minute on a model is bearable when the reader
        // can see it moving.
        let progress = crate::llm::progress()
            .map(|p| format!("  \u{b7} {p}"))
            .unwrap_or_default();
        Paragraph::new(Line::from(vec![
            Span::styled("Ctrl+R", Style::default().fg(Color::Yellow)),
            Span::raw(" restart  "),
            Span::styled("Esc", Style::default().fg(Color::Gray)),
            Span::raw(" hide, keeps generating"),
            Span::styled(progress, Style::default().fg(Color::DarkGray)),
        ]))
    } else {
        let (commit, toggle) = if state.commit_reword.is_some() {
            (" save message  ", " leave it  ")
        } else if state.commit_amend {
            (" amend  ", " new commit  ")
        } else {
            (" commit  ", " amend  ")
        };
        Paragraph::new(Line::from(vec![
            Span::styled("Ctrl+S", Style::default().fg(Color::Green)),
            Span::raw(commit),
            Span::styled("Ctrl+P", Style::default().fg(Color::Green)),
            Span::raw(" commit&push  "),
            Span::styled("Ctrl+T", Style::default().fg(Color::Yellow)),
            Span::raw(toggle),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::raw(" newline  "),
            Span::styled("Ctrl+R", Style::default().fg(Color::Yellow)),
            Span::raw(" regenerate  "),
            Span::styled("Ctrl+U", Style::default().fg(Color::Yellow)),
            Span::raw(" clear  "),
            Span::styled("Esc", Style::default().fg(Color::Gray)),
            Span::raw(" back"),
        ]))
    };
    frame.render_widget(hints, regions.footer);

    let staged_entries: Vec<FileEntry> = state
        .files
        .iter()
        .filter(|e| e.x != ' ' && e.x != '?')
        .cloned()
        .collect();
    let rows = build_tree_rows(&staged_entries, &HashSet::new());
    let items: Vec<ListItem> = rows
        .iter()
        .skip(1) // drop synthetic AllChanges header
        .map(|row| {
            let indent = "  ".repeat(row.depth as usize);
            let line = match &row.kind {
                TreeKind::Folder { .. } => Line::from(vec![
                    Span::raw(indent),
                    Span::styled("\u{25be}", Style::default().fg(Color::Cyan)),
                    Span::raw(" "),
                    Span::styled(
                        format!("{}/", row.label),
                        Style::default()
                            .fg(Color::Blue)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                TreeKind::File { entry_idx } => {
                    let e = &staged_entries[*entry_idx];
                    Line::from(vec![
                        Span::raw(indent),
                        code_span(e.x),
                        Span::raw(" "),
                        Span::raw(row.label.clone()),
                    ])
                }
                TreeKind::AllChanges => unreachable!(),
            };
            ListItem::new(line)
        })
        .collect();

    // The list scrolls rather than stopping at the bottom of the pane; the
    // offset is clamped so the last rows are never scrolled out of sight.
    let visible = regions.staged.height as usize;
    let offset = files_scroll_clamped(state.commit_files_scroll, items.len(), visible);
    let items: Vec<ListItem> = items.into_iter().skip(offset).collect();
    let title = if offset > 0 {
        format!("Staged \u{2191}{offset}")
    } else {
        "Staged".to_owned()
    };
    frame.render_widget(List::new(items), regions.staged);
    ui::section_title(frame, regions.staged, &title);
    if state.decorative_animations {
        ui::animate_modal_border(state.animation_ms, modal, &regions.dividers, frame);
    }
}

/// The staged-files pane of the commit modal.
pub fn staged_area(area: Rect) -> Rect {
    regions(area).staged
}

fn files_scroll_clamped(offset: usize, rows: usize, visible: usize) -> usize {
    offset.min(rows.saturating_sub(visible))
}

fn staged_row_count(state: &AppState) -> usize {
    let staged: Vec<FileEntry> = state
        .files
        .iter()
        .filter(|e| e.x != ' ' && e.x != '?')
        .cloned()
        .collect();
    build_tree_rows(&staged, &HashSet::new())
        .len()
        .saturating_sub(1)
}

/// Scroll the staged-files list by `n` rows, stopping at either end.
pub fn scroll_files(state: &mut AppState, area: Rect, down: bool, n: usize) {
    let visible = staged_area(area).height as usize;
    let rows = staged_row_count(state);
    let offset = if down {
        state.commit_files_scroll.saturating_add(n)
    } else {
        state.commit_files_scroll.saturating_sub(n)
    };
    state.commit_files_scroll = files_scroll_clamped(offset, rows, visible);
}

pub(crate) fn sync_scroll_offset(state: &mut AppState, area: Rect) {
    let body = editor_body_area(area);
    if body.width == 0 || body.height == 0 {
        state.commit_scroll_offset = 0;
        return;
    }

    let (message, cursor) = match state.generation() {
        Some(generation) => (
            generation.output.as_str(),
            generation.output.chars().count(),
        ),
        None => (state.commit_message.as_str(), state.commit_cursor),
    };
    let lines = visual_lines(message, body.width.max(1) as usize);
    let (cursor_row, _) = cursor_visual_position(&lines, cursor);
    state.commit_scroll_offset = scroll::selection_scroll_offset(
        Some(cursor_row),
        lines.len(),
        body.height as usize,
        state.commit_scroll_offset,
    );
}

pub fn editor_body_area(area: Rect) -> Rect {
    regions(area).editor
}

fn visible_message_view(
    message: &str,
    cursor: usize,
    width: u16,
    height: u16,
    scroll_offset: usize,
) -> (String, (u16, u16)) {
    if width == 0 || height == 0 {
        return (String::new(), (0, 0));
    }

    let width = width as usize;
    let height = height as usize;
    let cursor = cursor.min(message.chars().count());
    let lines = visual_lines(message, width);
    let (cursor_row, cursor_col) = cursor_visual_position(&lines, cursor);

    let scroll =
        scroll::selection_scroll_offset(Some(cursor_row), lines.len(), height, scroll_offset);
    let visible = lines
        .iter()
        .skip(scroll)
        .take(height)
        .map(|line| line.text.clone())
        .collect::<Vec<_>>()
        .join("\n");
    let cursor_y = (cursor_row - scroll).min(height - 1) as u16;
    let cursor_x = cursor_col.min(width.saturating_sub(1)) as u16;

    (visible, (cursor_x, cursor_y))
}

/// The wrapped lines of `message` that fit in a box, scrolled so the cursor
/// is in view.
fn scrolled_lines(
    message: &str,
    cursor: usize,
    width: u16,
    height: u16,
    scroll_offset: usize,
) -> Vec<VisualLine> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let cursor = cursor.min(message.chars().count());
    let lines = visual_lines(message, width as usize);
    let (cursor_row, _) = cursor_visual_position(&lines, cursor);
    let scroll = scroll::selection_scroll_offset(
        Some(cursor_row),
        lines.len(),
        height as usize,
        scroll_offset,
    );
    lines
        .into_iter()
        .skip(scroll)
        .take(height as usize)
        .collect()
}

/// Where each chunk that has lately arrived lands in the `visible` lines:
/// one flight per visible line a chunk touches, since a chunk may wrap.
/// Chunks that have landed and cooled, or land on a line scrolled out of
/// view, are left out.
fn flights(
    arrivals: &[crate::state::Arrival],
    visible: &[VisualLine],
    now_ms: u64,
) -> Vec<commit_art::Flight> {
    let mut out = Vec::new();
    for arrival in arrivals {
        let age_ms = now_ms.saturating_sub(arrival.at_ms);
        if age_ms >= commit_art::FLIGHT_TOTAL_MS {
            continue;
        }
        let end = arrival.start + arrival.len;
        for (row, line) in visible.iter().enumerate() {
            let from = arrival.start.max(line.start);
            let to = end.min(line.start + line.len);
            if from >= to {
                continue;
            }
            let col = from - line.start;
            let text: String = line.text.chars().skip(col).take(to - from).collect();
            if text.trim().is_empty() {
                continue;
            }
            out.push(commit_art::Flight {
                row,
                col,
                text,
                age_ms,
            });
        }
    }
    out
}

fn cursor_visual_position(lines: &[VisualLine], cursor: usize) -> (usize, usize) {
    for (idx, line) in lines.iter().enumerate() {
        let end = line.start + line.len;
        if cursor >= line.start
            && cursor <= end
            && (cursor < end || line.len == 0 || idx + 1 == lines.len())
        {
            return (idx, cursor.saturating_sub(line.start));
        }
    }

    lines
        .iter()
        .enumerate()
        .take_while(|(_, line)| line.start <= cursor)
        .last()
        .map(|(idx, line)| (idx, line.len))
        .unwrap_or((0, 0))
}

fn visual_lines(message: &str, width: usize) -> Vec<VisualLine> {
    let width = width.max(1);
    let logical_lines: Vec<&str> = message.split('\n').collect();
    let mut lines = Vec::new();
    let mut consumed = 0usize;

    for (line_idx, logical_line) in logical_lines.iter().enumerate() {
        let chars: Vec<char> = logical_line.chars().collect();
        if chars.is_empty() {
            lines.push(VisualLine {
                text: String::new(),
                start: consumed,
                len: 0,
            });
        } else {
            push_wrapped_visual_lines(&mut lines, &chars, consumed, width);
        }
        consumed += chars.len();
        if line_idx + 1 < logical_lines.len() {
            consumed += 1;
        }
    }

    if lines.is_empty() {
        lines.push(VisualLine {
            text: String::new(),
            start: 0,
            len: 0,
        });
    }

    lines
}

fn push_wrapped_visual_lines(
    lines: &mut Vec<VisualLine>,
    chars: &[char],
    line_start: usize,
    width: usize,
) {
    let mut offset = 0usize;
    while offset < chars.len() {
        let remaining = chars.len() - offset;
        if remaining <= width {
            lines.push(VisualLine {
                text: chars[offset..].iter().collect(),
                start: line_start + offset,
                len: remaining,
            });
            break;
        }

        let limit = offset + width;
        let wrap_at = (offset + 1..limit)
            .rev()
            .find(|idx| chars[*idx].is_whitespace());

        let (end, next) = match wrap_at {
            Some(idx) if idx > offset => {
                let mut next = idx + 1;
                while next < chars.len() && chars[next].is_whitespace() {
                    next += 1;
                }
                (idx, next)
            }
            _ => (limit, limit),
        };

        lines.push(VisualLine {
            text: chars[offset..end].iter().collect(),
            start: line_start + offset,
            len: end - offset,
        });
        offset = next;
    }
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// Edit the message as a [`TextInput`]; the text is moved out and back, not
/// copied.
fn edit_message<R>(state: &mut AppState, edit: impl FnOnce(&mut TextInput) -> R) -> R {
    let mut input = TextInput {
        text: std::mem::take(&mut state.commit_message),
        cursor: state.commit_cursor,
    };
    let result = edit(&mut input);
    state.commit_message = input.text;
    state.commit_cursor = input.cursor;
    result
}

fn logical_lines(message: &str) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for line in message.split('\n') {
        let len = line.chars().count();
        lines.push((start, start + len));
        start += len + 1;
    }
    if lines.is_empty() {
        lines.push((0, 0));
    }
    lines
}

fn move_cursor_vertical(state: &mut AppState, up: bool) {
    let len = char_len(&state.commit_message);
    state.commit_cursor = state.commit_cursor.min(len);
    let lines = logical_lines(&state.commit_message);
    let current = lines
        .iter()
        .enumerate()
        .find_map(|(idx, (start, end))| {
            (state.commit_cursor >= *start && state.commit_cursor <= *end).then_some(idx)
        })
        .unwrap_or(lines.len().saturating_sub(1));

    let target = if up {
        current.saturating_sub(1)
    } else {
        current.saturating_add(1).min(lines.len().saturating_sub(1))
    };
    let col = state.commit_cursor.saturating_sub(lines[current].0);
    let (target_start, target_end) = lines[target];
    state.commit_cursor = target_start + col.min(target_end.saturating_sub(target_start));
}

pub fn place_cursor_at(state: &mut AppState, area: Rect, column: u16, row: u16) -> bool {
    if state.generating() {
        return false;
    }
    let body = editor_body_area(area);
    if column < body.x
        || column >= body.x.saturating_add(body.width)
        || row < body.y
        || row >= body.y.saturating_add(body.height)
    {
        return false;
    }

    let width = body.width.max(1) as usize;
    let lines = visual_lines(&state.commit_message, width);
    let visual_row = row.saturating_sub(body.y) as usize + state.commit_scroll_offset;
    let visual_col = column.saturating_sub(body.x) as usize;
    let line = &lines[visual_row.min(lines.len().saturating_sub(1))];
    state.commit_cursor =
        (line.start + visual_col.min(line.len)).min(char_len(&state.commit_message));
    true
}

/// What the footer says when the modal is put away mid-generation.
pub(crate) const BACKGROUND_NOTICE: &str =
    "generating in the background \u{b7} the commit row under the checkout leads back here";

/// What the status line says when the model is asked for something while
/// AI assist is switched off.
pub(crate) const AI_OFF_NOTICE: &str =
    "AI assist is off \u{b7} turn it on under Settings \u{203a} Models";

/// Ask before replacing the last commit, and say so outright when it has
/// already been pushed: the branch and its remote then diverge, and only a
/// force push puts the amended commit there.
fn confirm_amend(state: &mut AppState, push: bool) {
    let published = crate::git::head_published_on();
    if push && let Some(remote) = &published {
        state.set_status(
            format!(
                "the last commit is already on {remote}: amend with Ctrl+S, then P offers a force push with lease"
            ),
            true,
        );
        return;
    }
    state.push_after_commit = push;
    let staged = state
        .files
        .iter()
        .filter(|entry| entry.x != ' ' && entry.x != '?')
        .count();
    let staged = match staged {
        0 => "Nothing is staged, so only the message changes.".to_string(),
        1 => "The 1 staged file goes into it.".to_string(),
        n => format!("The {n} staged files go into it."),
    };
    match published {
        Some(remote) => state.confirm_action(
            "Amend pushed commit",
            format!("Amend the last commit? {remote} already has it."),
            format!(
                "{staged}\nAfter amending, this branch and {remote} have diverged: pushing it needs a force push (P offers --force-with-lease), which rewrites {remote} for everyone who has pulled it."
            ),
            PendingAction::AmendCommit,
        ),
        None => state.confirm_reversible_action(
            "Amend commit",
            "Replace the last commit with this message and the staged changes?",
            format!("{staged}\nIt has not been pushed anywhere yet."),
            PendingAction::AmendCommit,
        ),
    }
}

pub fn handle_key(state: &mut AppState, key: KeyEvent) -> Result<()> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let generating = state.generating();
    match key.code {
        // Closing the modal never stops the model: the message keeps being
        // written in the background and the workspace tree lists it under
        // its checkout, so other work can go on meanwhile.
        KeyCode::Esc => {
            if generating {
                state.set_status(BACKGROUND_NOTICE, false);
            }
            state.modal = Modal::None;
        }
        KeyCode::Char('s' | 'p') if ctrl && state.commit_reword.is_some() => {
            if let Some(sha) = state.commit_reword.clone()
                && !state.commit_message.trim().is_empty()
            {
                state.push_after_commit = false;
                state.pending_action = Some(PendingAction::RewordCommit {
                    sha,
                    message: state.commit_message.clone(),
                });
            }
        }
        KeyCode::Char('r') if ctrl && state.commit_reword.is_some() => {
            state.set_status(
                "the model writes messages for what is staged, not for an earlier commit",
                false,
            );
        }
        KeyCode::Char('s') if ctrl => {
            if !generating && !state.commit_message.trim().is_empty() {
                if state.commit_amend {
                    confirm_amend(state, false);
                } else {
                    state.push_after_commit = false;
                    state.pending_action = Some(PendingAction::Commit);
                }
            }
        }
        KeyCode::Char('p') if ctrl => {
            if !generating && !state.commit_message.trim().is_empty() {
                if state.commit_amend {
                    confirm_amend(state, true);
                } else {
                    state.push_after_commit = true;
                    state.pending_action = Some(PendingAction::Commit);
                }
            }
        }
        KeyCode::Char('t') if ctrl => {
            if state.commit_amend {
                state.leave_amend();
            } else {
                state.open_amend_modal();
            }
        }
        // Regenerating mid-generation starts over rather than doing nothing:
        // a reader who can see the answer going wrong should not have to
        // cancel first.
        KeyCode::Char('r') if ctrl => {
            if !state.ai_assist {
                state.set_status(AI_OFF_NOTICE, false);
                return Ok(());
            }
            state.cancel_generation();
            state.commit_message.clear();
            state.commit_cursor = 0;
            state.set_status("generating\u{2026}", false);
            state.pending_action = Some(PendingAction::GenerateMessage);
        }
        KeyCode::Char('u') if ctrl => {
            if !generating {
                state.commit_message.clear();
                state.commit_cursor = 0;
                state.commit_scroll_offset = 0;
            }
        }
        KeyCode::Char('a') if ctrl => {
            if !generating {
                state.commit_cursor = 0;
            }
        }
        KeyCode::Char('e') if ctrl => {
            if !generating {
                state.commit_cursor = char_len(&state.commit_message);
            }
        }
        KeyCode::Enter => {
            if !generating {
                edit_message(state, |input| input.insert_char('\n'));
            }
        }
        KeyCode::Up => {
            if !generating {
                move_cursor_vertical(state, true);
            }
        }
        KeyCode::Down => {
            if !generating {
                move_cursor_vertical(state, false);
            }
        }
        KeyCode::PageDown => {
            // The pane's height is not known here, so this stops at the last
            // row; the render clamps the rest so the list never over-scrolls.
            let last = staged_row_count(state).saturating_sub(1);
            state.commit_files_scroll = state.commit_files_scroll.saturating_add(10).min(last);
        }
        KeyCode::PageUp => {
            state.commit_files_scroll = state.commit_files_scroll.saturating_sub(10);
        }
        _ if !generating => {
            edit_message(state, |input| input.handle_key(key));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_lines_wrap_at_words_when_possible() {
        let lines = visual_lines("complete the saga immediately", 24);

        assert_eq!(lines[0].text, "complete the saga");
        assert_eq!(lines[1].text, "immediately");
    }

    #[test]
    fn ctrl_p_commits_and_pushes_while_plain_p_types() {
        let mut state = AppState::default();
        state.commit_message = "feat: add".into();
        state.commit_cursor = char_len(&state.commit_message);

        handle_key(
            &mut state,
            KeyEvent::new(KeyCode::Char('P'), KeyModifiers::SHIFT),
        )
        .unwrap();
        assert_eq!(state.commit_message, "feat: addP");
        assert!(state.pending_action.is_none());

        handle_key(
            &mut state,
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL),
        )
        .unwrap();
        assert!(state.push_after_commit);
        assert_eq!(state.pending_action, Some(PendingAction::Commit));
    }

    /// A message going wrong is visible while it is still being written, so
    /// asking for another one must not wait for the first to finish.
    #[test]
    fn ctrl_r_restarts_a_generation_already_running() {
        let mut state = AppState::default();
        let (_tx, rx) = std::sync::mpsc::channel();
        state.start_generation(rx, std::thread::spawn(|| {}), Default::default());

        handle_key(
            &mut state,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        )
        .unwrap();

        assert!(!state.generating(), "the old generation is dropped");
        assert_eq!(state.pending_action, Some(PendingAction::GenerateMessage));
    }

    #[test]
    fn visual_lines_hard_wrap_oversized_words() {
        let lines = visual_lines("immediately", 5);

        assert_eq!(lines[0].text, "immed");
        assert_eq!(lines[1].text, "iatel");
        assert_eq!(lines[2].text, "y");
    }
}
