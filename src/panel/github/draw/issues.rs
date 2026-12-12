//! The issue list, the selected issue with what has been said on it, and the
//! answer being written under it.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};

use crate::github::Issue;
use crate::panel::github::GitHub;
use crate::panel::keys;
use crate::panel::text_input::TextInput;
use crate::state::AppState;
use crate::ui::palette;

use super::forms::body_window;
use super::{LABEL, draw_placeholder, truncate};

fn state_style(open: bool) -> Style {
    Style::default().fg(if open { Color::Green } else { Color::Magenta })
}

fn is_me(gh: &GitHub, login: &str) -> bool {
    gh.owners
        .as_ref()
        .is_some_and(|owners| !owners.login.is_empty() && owners.login == login)
}

/// Whether an open issue's last word is someone else's: the ones an answer
/// is still owed on. Unknown until the user's login is read.
fn awaits_answer(gh: &GitHub, issue: &Issue) -> bool {
    issue.open && gh.owners.is_some() && !is_me(gh, issue.last_speaker())
}

/// The day of an RFC 3339 time, which is as close as a list needs it.
fn day(time: &str) -> &str {
    time.split('T').next().unwrap_or_default()
}

fn name_span(gh: &GitHub, login: &str) -> Span<'static> {
    if is_me(gh, login) {
        Span::styled(
            format!("{login} (you)"),
            Style::default()
                .fg(palette::ACCENT)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            login.to_string(),
            Style::default().fg(palette::author(login)),
        )
    }
}

pub(super) fn draw_issue_list(state: &AppState, area: Rect, frame: &mut Frame) {
    let gh = &state.github;
    let issues = &gh.issues;
    if issues.list.is_empty() {
        let (text, error) = match (&issues.error, issues.loading.is_some()) {
            (Some(err), _) => (err.clone(), true),
            (None, true) => ("reading issues\u{2026}".to_string(), false),
            (None, false) => (format!("no issues under {}", issues.filter.label()), false),
        };
        draw_placeholder(&text, error, area, frame);
        return;
    }
    let width = area.width.saturating_sub(2) as usize;
    // Every number gets the room of the longest, so the titles line up.
    let digits = issues
        .list
        .iter()
        .map(|issue| issue.number.to_string().len())
        .max()
        .unwrap_or(1);
    let author_width = issues
        .list
        .iter()
        .map(|issue| issue.author.chars().count())
        .max()
        .unwrap_or(0)
        .min(14);
    let items: Vec<ListItem> = issues
        .list
        .iter()
        .map(|issue| {
            let waiting = awaits_answer(gh, issue);
            let mut marks = vec![Span::styled(
                format!(" {:<author_width$}", truncate(&issue.author, author_width)),
                Style::default().fg(palette::author(&issue.author)),
            )];
            if !issue.comments.is_empty() {
                marks.push(Span::styled(
                    format!(" \u{25c6}{}", issue.comments.len()),
                    LABEL,
                ));
            }
            let used = 2 + digits + 2 + marks.iter().map(Span::width).sum::<usize>();
            let room = width.saturating_sub(used + 1);
            let title_style = if !issue.open {
                Style::default().fg(palette::TEXT_IDLE)
            } else if waiting {
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let mut spans = vec![
                Span::styled(
                    if waiting { "\u{25cf} " } else { "  " },
                    Style::default().fg(Color::Yellow),
                ),
                Span::styled(
                    format!("#{:<digits$} ", issue.number),
                    state_style(issue.open),
                ),
                Span::styled(
                    format!("{:<room$}", truncate(&issue.title, room)),
                    title_style,
                ),
            ];
            spans.extend(marks);
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(palette::selection())
        .highlight_symbol("\u{203a}");
    let visible = area.height as usize;
    let offset = issues.idx.saturating_sub(visible.saturating_sub(1));
    let mut list_state = crate::panel::scroll::list_state(Some(issues.idx), offset);
    frame.render_stateful_widget(list, area, &mut list_state);
}

/// The issue as lines: what it is, what it says, then every comment under
/// who wrote it and when.
fn issue_lines(gh: &GitHub, issue: &Issue, width: u16) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("#{} ", issue.number), state_style(issue.open)),
        Span::styled(
            issue.title.clone(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ])];
    let mut status = vec![
        Span::styled(
            if issue.open { "open" } else { "closed" },
            state_style(issue.open),
        ),
        Span::styled(" \u{b7} opened by ", LABEL),
        name_span(gh, &issue.author),
        Span::styled(format!(" on {}", day(&issue.created_at)), LABEL),
    ];
    if awaits_answer(gh, issue) {
        status.push(Span::styled(
            " \u{b7} awaits an answer",
            Style::default().fg(Color::Yellow),
        ));
    }
    lines.push(Line::from(status));
    if !issue.labels.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("labels ", LABEL),
            Span::styled(issue.labels.join(", "), Style::default().fg(Color::Cyan)),
        ]));
    }
    if !issue.assignees.is_empty() {
        let mut spans = vec![Span::styled("assigned to ", LABEL)];
        for (i, assignee) in issue.assignees.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(", ", LABEL));
            }
            spans.push(name_span(gh, assignee));
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::from(""));
    if issue.body.trim().is_empty() {
        lines.push(Line::from(Span::styled("No description.", LABEL)));
    } else {
        lines.extend(crate::panel::markdown::render(&issue.body, "", width));
    }
    for comment in &issue.comments {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("\u{2500}\u{2500} ", LABEL),
            name_span(gh, &comment.author),
            Span::styled(format!(" on {}", day(&comment.created_at)), LABEL),
        ]));
        lines.extend(crate::panel::markdown::render(&comment.body, "", width));
    }
    lines
}

pub(super) fn draw_issue_detail(state: &AppState, area: Rect, frame: &mut Frame) {
    let Some(issue) = state.github.issues.selected() else {
        return;
    };
    let width = area.width.saturating_sub(1);
    frame.render_widget(
        Paragraph::new(issue_lines(&state.github, issue, width))
            .wrap(Wrap { trim: false })
            .scroll((state.github.issues.scroll, 0)),
        Rect {
            x: area.x + 1,
            width,
            ..area
        },
    );
}

/// The issue above, the answer being written below it: what is answered
/// stays in sight, and the page keys still scroll it.
pub(super) fn draw_answer(
    state: &AppState,
    number: u64,
    text: &TextInput,
    area: Rect,
    frame: &mut Frame,
) {
    let editor = (area.height / 2).clamp(3, 14);
    let [issue, heading, body] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(editor),
    ])
    .areas(area);
    draw_issue_detail(state, issue, frame);
    let inner = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        ..heading
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("Answer #{number}"),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("  Markdown, as on GitHub", LABEL),
        ])),
        inner,
    );
    let body = Rect {
        x: inner.x,
        width: inner.width,
        ..body
    };
    let (rows, (x, y)) = body_window(text, body.width.max(1) as usize, body.height as usize);
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|row| Line::from(Span::styled(row, Style::default().fg(Color::White))))
        .collect();
    frame.render_widget(Paragraph::new(lines), body);
    if (y as u16) < body.height && (x as u16) < body.width {
        frame.set_cursor_position(Position::new(body.x + x as u16, body.y + y as u16));
    }
}

/// The issue tab's keys; a closed issue is reopened by the key that closes
/// an open one.
pub(super) fn issue_hints(state: &AppState) -> Vec<(&'static str, &'static str)> {
    let closed = state
        .github
        .issues
        .selected()
        .is_some_and(|issue| !issue.open);
    keys::footer_pairs("GitHub issues")
        .into_iter()
        .map(|(key, label)| match key {
            "X" if closed => (key, "reopen"),
            _ => (key, label),
        })
        .collect()
}
