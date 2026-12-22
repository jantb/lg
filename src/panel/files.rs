use anyhow::Result;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem},
};

use crate::{
    state::{AppState, DiffAt, DiffSource, PendingAction, TreeKind, clamp_index},
    ui,
};

use super::scroll;

/// Map a porcelain status char to a colored Span.
pub(crate) fn code_span(c: char) -> Span<'static> {
    let style = match c {
        'M' => Style::default().fg(Color::Yellow),
        'A' => Style::default().fg(Color::Green),
        'D' => Style::default().fg(Color::Red),
        'R' | 'C' => Style::default().fg(Color::Magenta),
        'U' => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        '?' => Style::default().fg(Color::Cyan),
        ' ' => Style::default().fg(Color::DarkGray),
        _ => Style::default().fg(Color::Gray),
    };
    Span::styled(c.to_string(), style)
}

pub fn render(state: &AppState, area: Rect, frame: &mut Frame, focused: bool) {
    let rows = state.tree_rows();
    let total = rows.len();
    let selected_idx = clamp_index(state.files_list.idx, total);
    let count = selected_idx.map(|idx| (idx + 1, total));
    let title = format!("Files{}", state.filter_title(crate::state::Pane::Files));
    let block = ui::framed_with_activity(
        2,
        &title,
        focused,
        count,
        state.animation_ms,
        state.activity_label().is_some(),
    );

    // Only the rows on screen are turned into items.
    let offset = visible_scroll_offset(state, area);
    let window = scroll::visible_window(total, offset, area.height);
    let mut items: Vec<ListItem> = Vec::with_capacity(window.len());
    for row in &rows[window.clone()] {
        let indent = "  ".repeat(row.depth as usize);
        let line = match &row.kind {
            TreeKind::AllChanges => Line::from(Span::styled(
                "(all changes)",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            TreeKind::Folder {
                expanded,
                total,
                staged,
            } => {
                let chev = if *expanded { "\u{25be}" } else { "\u{25b8}" };
                let stats = format!(" [{staged}/{total}]");
                Line::from(vec![
                    Span::raw(indent),
                    Span::styled(chev, Style::default().fg(Color::Cyan)),
                    Span::raw(" "),
                    Span::styled(
                        format!("{}/", row.label),
                        Style::default()
                            .fg(Color::Blue)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(stats, Style::default().fg(Color::DarkGray)),
                ])
            }
            TreeKind::File { entry_idx } => {
                let e = &state.files[*entry_idx];
                let fully_staged = e.x != ' ' && e.x != '?' && e.y == ' ';
                if e.x == '?' && e.y == '?' {
                    let marker = Style::default().fg(Color::DarkGray);
                    let label = Style::default().fg(Color::Gray);
                    Line::from(vec![
                        Span::raw(indent),
                        Span::styled("unstaged ", marker),
                        Span::styled(row.label.clone(), label),
                    ])
                } else if fully_staged {
                    let green = Style::default().fg(Color::Green);
                    Line::from(vec![
                        Span::raw(indent),
                        Span::styled(e.x.to_string(), green),
                        Span::styled(e.y.to_string(), green),
                        Span::raw(" "),
                        Span::styled(row.label.clone(), green),
                    ])
                } else {
                    Line::from(vec![
                        Span::raw(indent),
                        code_span(e.x),
                        code_span(e.y),
                        Span::raw(" "),
                        Span::raw(row.label.clone()),
                    ])
                }
            }
        };
        items.push(ListItem::new(line));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(crate::ui::palette::selection())
        .highlight_symbol("\u{203a} ");

    let mut list_state =
        scroll::window_list_state(focused.then_some(selected_idx).flatten(), &window);

    frame.render_stateful_widget(list, area, &mut list_state);
}

pub(crate) fn sync_scroll_offset(state: &mut AppState, area: Rect) {
    let rows = state.tree_rows();
    let selected_idx = clamp_index(state.files_list.idx, rows.len());
    state.files_list.scroll = scroll::selection_scroll_offset(
        selected_idx,
        rows.len(),
        scroll::list_viewport_height(area.height),
        state.files_list.scroll,
    );
}

fn visible_scroll_offset(state: &AppState, area: Rect) -> usize {
    let rows = state.tree_rows();
    let selected_idx = clamp_index(state.files_list.idx, rows.len());
    scroll::selection_scroll_offset(
        selected_idx,
        rows.len(),
        scroll::list_viewport_height(area.height),
        state.files_list.scroll,
    )
}

fn confirm_rollback(state: &mut AppState, path: String, is_dir: bool) {
    let label = if is_dir { "folder" } else { "file" };
    state.confirm_action(
        "Roll back",
        format!("Discard all changes in this {label}?"),
        path.clone(),
        PendingAction::RollbackPath { path, is_dir },
    );
}

fn confirm_delete(state: &mut AppState, path: String, is_dir: bool) {
    let label = if is_dir { "folder" } else { "file" };
    state.confirm_action(
        "Delete",
        format!("Delete this {label} from disk?"),
        path.clone(),
        PendingAction::DeletePath { path, is_dir },
    );
}

pub fn handle_key(state: &mut AppState, key: KeyEvent) -> Result<bool> {
    let rows = state.tree_rows();
    let total = rows.len();
    state.files_list.idx = clamp_index(state.files_list.idx, total).unwrap_or(0);
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            state.files_list.idx = state
                .files_list
                .idx
                .saturating_add(1)
                .min(total.saturating_sub(1));
        }
        KeyCode::Char('k') | KeyCode::Up => {
            state.files_list.idx = state.files_list.idx.saturating_sub(1);
        }
        KeyCode::Char(' ') | KeyCode::Char('y') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match &row.kind {
                    TreeKind::AllChanges => {
                        state.pending_action = Some(PendingAction::StageAll);
                    }
                    TreeKind::Folder { .. } => {
                        let path = row.path.clone();
                        state.pending_action = Some(PendingAction::StagePath(path));
                    }
                    TreeKind::File { entry_idx } => {
                        let path = state.files[*entry_idx].path.clone();
                        state.pending_action = Some(PendingAction::StagePath(path));
                    }
                }
            }
        }
        KeyCode::Char('u') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match &row.kind {
                    TreeKind::AllChanges => {
                        state.pending_action = Some(PendingAction::UnstageAll);
                    }
                    TreeKind::Folder { .. } => {
                        let path = row.path.clone();
                        state.pending_action = Some(PendingAction::UnstagePath(path));
                    }
                    TreeKind::File { entry_idx } => {
                        let path = state.files[*entry_idx].path.clone();
                        state.pending_action = Some(PendingAction::UnstagePath(path));
                    }
                }
            }
        }
        KeyCode::Char('A') => {
            state.pending_action = Some(PendingAction::StageAll);
        }
        KeyCode::Char(key @ ('t' | 'b')) => match rows.get(state.files_list.idx) {
            Some(row) if matches!(row.kind, TreeKind::File { .. }) => {
                let source = if key == 't' {
                    DiffSource::History(row.path.clone())
                } else {
                    DiffSource::Blame(row.path.clone())
                };
                super::main::open_view(state, source, DiffAt::Top);
            }
            _ => state.set_status("select a file first", false),
        },
        KeyCode::Char('s') => super::stash::open_new(state),
        KeyCode::Char('S') => super::stash::open(state),
        KeyCode::Char('U') => {
            state.pending_action = Some(PendingAction::UnstageAll);
        }
        KeyCode::Char('r') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match &row.kind {
                    TreeKind::Folder { .. } => {
                        let path = row.path.clone();
                        confirm_rollback(state, path, true);
                    }
                    TreeKind::File { entry_idx } => {
                        let path = state.files[*entry_idx].path.clone();
                        confirm_rollback(state, path, false);
                    }
                    TreeKind::AllChanges => {
                        state.set_status("select a file or folder to roll back", false);
                    }
                }
            }
        }
        KeyCode::Char('i') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match &row.kind {
                    TreeKind::Folder { .. } => {
                        state.pending_action = Some(PendingAction::IgnorePath {
                            path: row.path.clone(),
                            is_dir: true,
                        });
                    }
                    TreeKind::File { entry_idx } => {
                        state.pending_action = Some(PendingAction::IgnorePath {
                            path: state.files[*entry_idx].path.clone(),
                            is_dir: false,
                        });
                    }
                    TreeKind::AllChanges => {
                        state.set_status("select a file or folder to ignore", false);
                    }
                }
            }
        }
        KeyCode::Char('d') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match &row.kind {
                    TreeKind::Folder { .. } => {
                        let path = row.path.clone();
                        confirm_delete(state, path, true);
                    }
                    TreeKind::File { entry_idx } => {
                        let path = state.files[*entry_idx].path.clone();
                        confirm_delete(state, path, false);
                    }
                    TreeKind::AllChanges => {
                        state.set_status("select a file or folder to delete", false);
                    }
                }
            }
        }
        KeyCode::Char('o') => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match row.kind {
                    TreeKind::AllChanges | TreeKind::Folder { .. } => {
                        state.pending_action = Some(PendingAction::OpenProject);
                    }
                    TreeKind::File { entry_idx } => {
                        let path = state.files[entry_idx].path.clone();
                        state.pending_action = Some(PendingAction::OpenFile(path));
                    }
                }
            }
        }
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
            if let Some(row) = rows.get(state.files_list.idx) {
                match row.kind {
                    TreeKind::Folder { expanded, .. } => {
                        if expanded {
                            state.collapsed_dirs.insert(row.path.clone());
                        } else {
                            state.collapsed_dirs.remove(&row.path);
                        }
                    }
                    // An unmerged file opens in the conflict dialog: that is
                    // where it gets settled.
                    TreeKind::File { entry_idx } if is_unmerged(&state.files[entry_idx]) => {
                        let path = state.files[entry_idx].path.clone();
                        if !crate::app::reopen_conflicts(state, Some(&path)) {
                            state.set_status("no unmerged files left; refresh to update", false);
                        }
                    }
                    TreeKind::File { .. } | TreeKind::AllChanges => {}
                }
            }
        }
        KeyCode::Char('h') | KeyCode::Left => {
            if let Some(row) = rows.get(state.files_list.idx)
                && let TreeKind::Folder { expanded: true, .. } = row.kind
            {
                state.collapsed_dirs.insert(row.path.clone());
            }
        }
        // `c` and `p` are global: the dispatcher answers them before any
        // pane is asked, so the Files pane has no handler of its own for them.
        _ => return Ok(false),
    }
    Ok(true)
}

/// Whether git's status codes for `entry` mark it unmerged: either side `U`,
/// or both sides adding or both deleting.
fn is_unmerged(entry: &crate::git::FileEntry) -> bool {
    entry.x == 'U' || entry.y == 'U' || (entry.x == entry.y && matches!(entry.x, 'A' | 'D'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmerged_status_codes_are_recognised() {
        let entry = |x, y| crate::git::FileEntry {
            path: "f".into(),
            x,
            y,
        };
        for (x, y) in [('U', 'U'), ('A', 'U'), ('U', 'D'), ('A', 'A'), ('D', 'D')] {
            assert!(is_unmerged(&entry(x, y)), "{x}{y}");
        }
        for (x, y) in [('M', ' '), (' ', 'M'), ('A', ' '), ('D', ' '), ('?', '?')] {
            assert!(!is_unmerged(&entry(x, y)), "{x}{y}");
        }
    }
}
