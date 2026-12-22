//! Undo: the places the branch has been, and going back to one.

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};

use crate::{
    git::UndoFiles,
    state::{AppState, Modal, PendingAction},
    ui,
};

const ROWS: [Constraint; 2] = [Constraint::Min(1), Constraint::Length(1)];

pub fn open(state: &mut AppState) {
    match crate::git::undo_points() {
        Ok((_, points)) if points.is_empty() => {
            state.set_status("nothing to undo on this branch", false);
        }
        Ok((head, points)) => {
            state.undo.head = head;
            state.undo.points = points;
            state.undo.idx = 0;
            state.modal = Modal::Undo;
        }
        Err(err) => state.set_status(format!("cannot undo here: {err}"), true),
    }
}

fn modal_area(state: &AppState, area: Rect) -> Rect {
    let rows = state.undo.points.len().max(1) as u16;
    let height = rows.saturating_add(4).min(area.height * 3 / 4).max(6);
    ui::centered(area, 100.min(area.width), height.min(area.height))
}

fn first_shown(state: &AppState, height: u16) -> usize {
    (state.undo.idx + 1).saturating_sub(height.max(1) as usize)
}

/// A click selects a step and the wheel moves through them; going back stays
/// on its keys.
pub fn handle_mouse(state: &mut AppState, area: Rect, m: &MouseEvent) {
    if let Some(down) = super::pointer::wheel(m) {
        step(state, down);
    } else if super::pointer::left_click(m) {
        let inner = ui::modal_inner(modal_area(state, area));
        let (rows, _) = ui::modal_row_areas(inner, &ROWS);
        let first = first_shown(state, rows[0].height);
        let len = state.undo.points.len();
        if let Some(at) = super::pointer::list_row(rows[0], first, len, m.column, m.row) {
            state.undo.idx = at;
        }
    }
}

pub fn render(state: &AppState, area: Rect, frame: &mut Frame) {
    let modal = modal_area(state, area);
    let branch = state.branch.as_deref().unwrap_or("HEAD");
    let inner = ui::modal_frame(frame, modal, &format!("Undo on {branch}"));
    let (rows, dividers) = ui::modal_rows(frame, inner, &ROWS);
    let quiet = Style::default().fg(Color::DarkGray);
    let items: Vec<ListItem> = state
        .undo
        .points
        .iter()
        .map(|point| {
            ListItem::new(Line::from(vec![
                Span::styled("before ", quiet),
                Span::raw(point.undoes.clone()),
                Span::styled(format!("  {}  ", point.age), quiet),
                Span::styled(
                    point.sha.get(..7).unwrap_or(&point.sha).to_string(),
                    Style::default().fg(Color::Yellow),
                ),
                Span::styled(format!(" {}", point.subject), quiet),
            ]))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(ui::palette::selection())
        .highlight_symbol("\u{203a} ");
    let mut list_state =
        super::scroll::list_state(Some(state.undo.idx), first_shown(state, rows[0].height));
    frame.render_stateful_widget(list, rows[0], &mut list_state);
    frame.render_widget(
        Paragraph::new(ui::key_hints(&super::keys::footer_pairs("Undo"))),
        rows[1],
    );
    if state.decorative_animations {
        ui::animate_modal_border(state.animation_ms, modal, &dividers, frame);
    }
}

fn step(state: &mut AppState, down: bool) {
    let last = state.undo.points.len().saturating_sub(1);
    state.undo.idx = if down {
        (state.undo.idx + 1).min(last)
    } else {
        state.undo.idx.saturating_sub(1)
    };
}

pub fn handle_key(state: &mut AppState, key: KeyEvent) {
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => step(state, true),
        KeyCode::Char('k') | KeyCode::Up => step(state, false),
        KeyCode::Enter => confirm(state, UndoFiles::GoBack),
        KeyCode::Char('s') => confirm(state, UndoFiles::Stay),
        KeyCode::Esc | KeyCode::Char('q') => state.modal = Modal::None,
        _ => {}
    }
}

fn confirm(state: &mut AppState, files: UndoFiles) {
    let Some(point) = state.undo.points.get(state.undo.idx).cloned() else {
        return;
    };
    let short = point.sha.get(..7).unwrap_or(&point.sha);
    let mut detail = match files {
        UndoFiles::GoBack => {
            "The files go back too. Edits that are not staged stay, and it is refused if one is in the way or anything is staged.".to_string()
        }
        UndoFiles::Stay => {
            "The files stay as they are, with the difference staged.".to_string()
        }
    };
    if let Some(remote) = crate::git::head_published_on() {
        detail.push_str(&format!(
            "\n{remote} has the commits here now: a pull brings them back, and replacing them there takes a force push."
        ));
    }
    detail.push_str("\nThis is a step of its own, so it can be undone here too.");
    state.confirm_reversible_action(
        "Undo",
        format!("Go back to {short}, before {}?", point.undoes),
        detail,
        PendingAction::GoBack {
            head: state.undo.head.clone(),
            sha: point.sha,
            files,
        },
    );
}
