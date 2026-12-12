//! The issues tab: the issues of the checkout's repository, each with what
//! has been said on it, and an answer written beside the issue it answers.
//!
//! An answer is kept as a draft until GitHub has taken it: leaving the form,
//! or a send that fails, loses nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::browse::{dispatch, switch_tab};
use super::load::load_owners;
use super::work::{Pending, spawn_read, take_answer};
use super::{Mode, Tab};
use crate::github::{Issue, IssueFilter};
use crate::panel::text_input::TextInput;
use crate::state::{AppState, GitHubAction};

/// How far a page key scrolls the issue being read.
const PAGE: u16 = 10;

#[derive(Debug, Default)]
pub struct Issues {
    pub list: Vec<Issue>,
    pub idx: usize,
    pub error: Option<String>,
    pub loading: Option<Pending<Vec<Issue>>>,
    /// The checkout the issues were read from, so another checkout's list is
    /// never shown as this one's.
    pub dir: Option<PathBuf>,
    pub filter: IssueFilter,
    /// How far the selected issue and its comments are scrolled.
    pub scroll: u16,
    /// The issue to land on once the list is in, when it was asked for by
    /// number.
    pub wanted: Option<u64>,
    /// Answers written and not yet taken by GitHub, by issue number.
    pub drafts: HashMap<u64, String>,
    /// The issue whose answer is on its way to GitHub.
    pub sending: Option<u64>,
}

impl Issues {
    pub fn selected(&self) -> Option<&Issue> {
        self.list.get(self.idx)
    }
}

/// Read the issue list again.
pub fn load(state: &mut AppState) {
    let issues = &mut state.github.issues;
    if state.repo_root.is_none() {
        issues.error =
            Some("lg is not pointed at a Git checkout; Tab lists repositories to clone".into());
        return;
    }
    let filter = issues.filter;
    issues.loading = Some(spawn_read(move || crate::github::issues(filter)));
    issues.dir = crate::git::active_repo();
    issues.error = None;
    // Who the user is, so the issues still waiting on an answer from someone
    // else's last word can be told apart.
    if state.github.owners.is_none() {
        load_owners(state);
    }
}

/// Drop what was read from a checkout other than `dir`: its issues, and the
/// drafts answering them, belong to another repository.
pub(super) fn forget_other_checkout(state: &mut AppState, dir: Option<&Path>) {
    let issues = &mut state.github.issues;
    if issues.dir.as_deref() == dir {
        return;
    }
    *issues = Issues {
        filter: issues.filter,
        ..Issues::default()
    };
}

pub(super) fn poll(state: &mut AppState) {
    let issues = &mut state.github.issues;
    let Some(answer) = take_answer(&mut issues.loading) else {
        return;
    };
    let list = match answer {
        Ok(list) => list,
        Err(err) => {
            issues.error = Some(err);
            issues.wanted = None;
            return;
        }
    };
    let wanted = issues.wanted.take();
    let selected = wanted.or_else(|| issues.selected().map(|issue| issue.number));
    issues.list = list;
    issues.error = None;
    let found = selected.and_then(|number| issues.list.iter().position(|i| i.number == number));
    match found {
        Some(idx) if idx != issues.idx => {
            issues.idx = idx;
            issues.scroll = 0;
        }
        Some(_) => {}
        None => {
            issues.idx = issues.idx.min(issues.list.len().saturating_sub(1));
            issues.scroll = 0;
        }
    }
    if let Some(number) = wanted
        && found.is_none()
    {
        let filter = issues.filter.label();
        state.set_status(
            format!("#{number} is not among the {filter} issues; s changes the filter"),
            false,
        );
    }
}

pub(super) fn select(state: &mut AppState, idx: usize) {
    let issues = &mut state.github.issues;
    let idx = idx.min(issues.list.len().saturating_sub(1));
    if idx != issues.idx {
        issues.scroll = 0;
    }
    issues.idx = idx;
}

pub(super) fn next_filter(state: &mut AppState) {
    let issues = &mut state.github.issues;
    issues.filter = issues.filter.next();
    issues.idx = 0;
    issues.scroll = 0;
    load(state);
}

/// Show issue `number` of the checkout on screen, reading the list if it is
/// not in the one already here.
pub(super) fn show(state: &mut AppState, number: u64) {
    state.github.tab = Tab::Issues;
    let listed = state
        .github
        .issues
        .list
        .iter()
        .position(|issue| issue.number == number);
    match listed {
        Some(idx) => select(state, idx),
        None => {
            state.github.issues.wanted = Some(number);
            load(state);
        }
    }
}

fn scroll(state: &mut AppState, down: bool, by: u16) {
    let scroll = &mut state.github.issues.scroll;
    *scroll = if down {
        scroll.saturating_add(by)
    } else {
        scroll.saturating_sub(by)
    };
}

/// Start writing an answer to issue `number`, from the draft if one was left.
fn start_answer(state: &mut AppState, number: u64) {
    let draft = state.github.issues.drafts.get(&number).cloned();
    state.github.mode = Mode::Answer {
        number,
        text: TextInput::with_text(draft.unwrap_or_default()),
    };
}

pub(super) fn handle_key(state: &mut AppState, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let idx = state.github.issues.idx;
    match key.code {
        KeyCode::Esc => state.show_diff(),
        KeyCode::Tab => switch_tab(state, true),
        KeyCode::BackTab => switch_tab(state, false),
        KeyCode::Char('d') if ctrl => scroll(state, true, 5),
        KeyCode::Char('u') if ctrl => scroll(state, false, 5),
        KeyCode::PageDown => scroll(state, true, PAGE),
        KeyCode::PageUp => scroll(state, false, PAGE),
        KeyCode::Char('j') | KeyCode::Down => select(state, idx + 1),
        KeyCode::Char('k') | KeyCode::Up => select(state, idx.saturating_sub(1)),
        KeyCode::Char('g') | KeyCode::Home => select(state, 0),
        KeyCode::Char('G') | KeyCode::End => select(state, usize::MAX),
        KeyCode::Char('r') => load(state),
        KeyCode::Char('s') => next_filter(state),
        KeyCode::Char('o') => {
            let url = match state.github.issues.selected() {
                Some(issue) => Some(issue.url.clone()),
                None => state
                    .github
                    .repo
                    .as_ref()
                    .map(|repo| format!("{}/issues", repo.url)),
            };
            match url.filter(|url| !url.is_empty()) {
                Some(url) => dispatch(state, GitHubAction::OpenInBrowser { url }),
                None => state.set_status("nothing to open yet", false),
            }
        }
        KeyCode::Char('c') | KeyCode::Enter | KeyCode::Char('X') => {
            let Some((number, open)) = state
                .github
                .issues
                .selected()
                .map(|issue| (issue.number, issue.open))
            else {
                state.set_status("no issue selected", false);
                return;
            };
            match (key.code, open) {
                (KeyCode::Char('X'), true) => {
                    state.github.mode = Mode::ConfirmCloseIssue { number }
                }
                (KeyCode::Char('X'), false) => {
                    dispatch(state, GitHubAction::ReopenIssue { number })
                }
                _ => start_answer(state, number),
            }
        }
        _ => {}
    }
}

/// The keys while an answer is being written. Enter is a new line, since an
/// answer worth giving is rarely one line; Ctrl-S sends it.
pub(super) fn answer_key(state: &mut AppState, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let Mode::Answer { number, text } = &mut state.github.mode else {
        return;
    };
    let number = *number;
    match key.code {
        KeyCode::Esc => {
            let written = text.to_string();
            state.github.mode = Mode::Browse;
            if written.trim().is_empty() {
                state.github.issues.drafts.remove(&number);
            } else {
                state.github.issues.drafts.insert(number, written);
                state.set_status(
                    format!("kept your answer to #{number} as a draft; c picks it up"),
                    false,
                );
            }
        }
        KeyCode::Char('s') if ctrl => {
            let body = text.trim().to_string();
            if body.is_empty() {
                state.set_status("write something first; Esc cancels", false);
                return;
            }
            state.github.mode = Mode::Browse;
            let issues = &mut state.github.issues;
            issues.drafts.insert(number, body.clone());
            issues.sending = Some(number);
            dispatch(state, GitHubAction::IssueComment { number, body });
        }
        KeyCode::Char('u') if ctrl => text.clear(),
        KeyCode::Enter => text.insert_char('\n'),
        KeyCode::PageDown => scroll(state, true, PAGE),
        KeyCode::PageUp => scroll(state, false, PAGE),
        _ => {
            text.handle_key(key);
        }
    }
}

pub(super) fn confirm_close_key(state: &mut AppState, number: u64, key: KeyEvent) {
    match key.code {
        KeyCode::Char('y' | 'Y') => {
            state.github.mode = Mode::Browse;
            dispatch(state, GitHubAction::CloseIssue { number });
        }
        KeyCode::Char('n' | 'N') | KeyCode::Esc => state.github.mode = Mode::Browse,
        _ => {}
    }
}

/// A GitHub operation has ended. If it was an answer on its way, the draft
/// it was sent from is dropped once GitHub has it, and kept when it failed.
pub fn after_answer(state: &mut AppState, succeeded: bool) {
    let issues = &mut state.github.issues;
    if let Some(number) = issues.sending.take()
        && succeeded
    {
        issues.drafts.remove(&number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PendingAction;

    fn issue(number: u64) -> Issue {
        Issue {
            number,
            title: format!("Issue {number}"),
            author: "marit".into(),
            open: true,
            labels: Vec::new(),
            assignees: Vec::new(),
            comments: Vec::new(),
            body: "How do we register?".into(),
            url: format!("https://github.com/acme/app/issues/{number}"),
            created_at: "2026-11-18T20:48:25Z".into(),
            updated_at: "2026-11-18T20:48:25Z".into(),
        }
    }

    /// GitHub open on the issues of a checkout, as if the list had just come
    /// back.
    fn with_issues(list: Vec<Issue>) -> AppState {
        let mut state = AppState::new();
        state.repo_root = Some("/work/app".into());
        state.show_github();
        state.github.tab = Tab::Issues;
        state.github.issues.list = list;
        state
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn press(state: &mut AppState, key: KeyEvent) {
        crate::panel::github::handle_key(state, key).unwrap();
    }

    fn type_text(state: &mut AppState, text: &str) {
        for c in text.chars() {
            press(state, key(KeyCode::Char(c)));
        }
    }

    fn send(state: &mut AppState) {
        press(
            state,
            KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        );
    }

    fn github_action(state: &AppState) -> Option<GitHubAction> {
        match &state.pending_action {
            Some(PendingAction::GitHub(action)) => Some(action.clone()),
            _ => None,
        }
    }

    fn arrive(state: &mut AppState, list: Vec<Issue>) {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(list)).unwrap();
        state.github.issues.loading = Some(rx);
        poll(state);
    }

    #[test]
    fn an_answer_goes_out_with_its_lines_as_written() {
        let mut state = with_issues(vec![issue(7), issue(6)]);

        press(&mut state, key(KeyCode::Char('c')));
        assert!(crate::panel::github::typing(&state));
        type_text(&mut state, "By mail.");
        press(&mut state, key(KeyCode::Enter));
        type_text(&mut state, "It takes a week.");
        send(&mut state);

        assert_eq!(
            github_action(&state),
            Some(GitHubAction::IssueComment {
                number: 7,
                body: "By mail.\nIt takes a week.".into(),
            })
        );
        assert_eq!(state.github.mode, Mode::Browse);
    }

    fn screen(state: &AppState) -> Vec<String> {
        let area = ratatui::layout::Rect::new(0, 0, 120, 30);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| crate::panel::github::render(state, area, frame, true))
            .unwrap();
        let buf = terminal.backend().buffer();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    #[test]
    fn an_issue_is_shown_with_its_comments_and_the_answer_under_it() {
        let mut asked = issue(7);
        asked.comments.push(crate::github::IssueComment {
            author: "exsitec".into(),
            body: "We wonder about this too.".into(),
            created_at: "2026-11-19T08:00:00Z".into(),
        });
        let mut state = with_issues(vec![asked, issue(6)]);

        let browsing = screen(&state).join("\n");
        for shown in [
            "#7 Issue 7",
            "opened by marit on 2026-11-18",
            "How do we register?",
            "exsitec on 2026-11-19",
            "We wonder about this too.",
            "#6",
            "c answer",
        ] {
            assert!(browsing.contains(shown), "{shown}: {browsing}");
        }

        press(&mut state, key(KeyCode::Char('c')));
        type_text(&mut state, "By mail.");
        let answering = screen(&state).join("\n");
        for shown in [
            "Answer #7",
            "By mail.",
            "How do we register?",
            "Ctrl-S send",
        ] {
            assert!(answering.contains(shown), "{shown}: {answering}");
        }
    }

    #[test]
    fn an_empty_answer_is_not_sent() {
        let mut state = with_issues(vec![issue(7)]);

        press(&mut state, key(KeyCode::Enter));
        send(&mut state);

        assert_eq!(github_action(&state), None);
        assert!(matches!(state.github.mode, Mode::Answer { .. }));
    }

    #[test]
    fn an_answer_left_half_written_is_there_on_coming_back() {
        let mut state = with_issues(vec![issue(7)]);
        press(&mut state, key(KeyCode::Char('c')));
        type_text(&mut state, "By mail");

        press(&mut state, key(KeyCode::Esc));
        assert_eq!(state.github.mode, Mode::Browse);
        press(&mut state, key(KeyCode::Char('c')));

        let Mode::Answer { number, text } = &state.github.mode else {
            panic!("not answering: {:?}", state.github.mode);
        };
        assert_eq!((*number, text.as_str()), (7, "By mail"));
    }

    #[test]
    fn an_answer_github_refused_is_kept_and_one_it_took_is_not() {
        let mut state = with_issues(vec![issue(7)]);
        press(&mut state, key(KeyCode::Char('c')));
        type_text(&mut state, "By mail.");
        send(&mut state);

        after_answer(&mut state, false);
        assert_eq!(
            state.github.issues.drafts.get(&7).map(String::as_str),
            Some("By mail.")
        );

        press(&mut state, key(KeyCode::Char('c')));
        send(&mut state);
        after_answer(&mut state, true);
        assert!(state.github.issues.drafts.is_empty());
    }

    #[test]
    fn another_operation_ending_leaves_a_draft_alone() {
        let mut state = with_issues(vec![issue(7)]);
        press(&mut state, key(KeyCode::Char('c')));
        type_text(&mut state, "By mail");
        press(&mut state, key(KeyCode::Esc));

        after_answer(&mut state, true);

        assert_eq!(state.github.issues.drafts.len(), 1);
    }

    #[test]
    fn closing_an_issue_asks_first_and_a_closed_one_reopens() {
        let mut state = with_issues(vec![issue(7)]);

        press(&mut state, key(KeyCode::Char('X')));
        assert_eq!(state.github.mode, Mode::ConfirmCloseIssue { number: 7 });
        assert_eq!(github_action(&state), None);
        press(&mut state, key(KeyCode::Char('y')));
        assert_eq!(
            github_action(&state),
            Some(GitHubAction::CloseIssue { number: 7 })
        );

        state.pending_action = None;
        state.github.issues.list[0].open = false;
        press(&mut state, key(KeyCode::Char('X')));
        assert_eq!(
            github_action(&state),
            Some(GitHubAction::ReopenIssue { number: 7 })
        );
    }

    #[test]
    fn a_list_read_again_stays_on_the_issue_being_read() {
        let mut state = with_issues(vec![issue(7), issue(6)]);
        press(&mut state, key(KeyCode::Char('j')));
        state.github.issues.scroll = 4;

        arrive(&mut state, vec![issue(8), issue(7), issue(6)]);

        let issues = &state.github.issues;
        assert_eq!(issues.selected().map(|issue| issue.number), Some(6));
        assert_eq!(issues.idx, 2);
    }

    #[test]
    fn an_issue_asked_for_by_number_is_the_one_shown_once_the_list_is_in() {
        let mut state = with_issues(vec![issue(7)]);
        state.github.tab = Tab::Inbox;
        // No checkout, so nothing is asked of GitHub: the list is handed in.
        state.repo_root = None;

        show(&mut state, 5);
        assert_eq!(state.github.tab, Tab::Issues);
        arrive(&mut state, vec![issue(7), issue(6), issue(5)]);

        let issues = &state.github.issues;
        assert_eq!(issues.selected().map(|issue| issue.number), Some(5));
    }

    #[test]
    fn an_issue_the_filter_leaves_out_says_where_it_went() {
        let mut state = with_issues(vec![issue(7)]);
        state.repo_root = None;

        show(&mut state, 5);
        arrive(&mut state, vec![issue(7)]);

        let status = state.status.as_ref().map(|status| status.text.as_str());
        assert!(
            status.is_some_and(|text| text.contains("#5") && text.contains("open")),
            "{status:?}"
        );
    }

    #[test]
    fn another_checkouts_issues_and_drafts_are_not_carried_over() {
        let mut state = with_issues(vec![issue(7)]);
        state.github.issues.dir = Some("/work/app".into());
        state.github.issues.filter = IssueFilter::All;
        state.github.issues.drafts.insert(7, "By mail".into());

        forget_other_checkout(&mut state, Some(Path::new("/work/app")));
        assert_eq!(state.github.issues.list.len(), 1);

        forget_other_checkout(&mut state, Some(Path::new("/work/lib")));
        let issues = &state.github.issues;
        assert!(issues.list.is_empty() && issues.drafts.is_empty());
        assert_eq!(issues.filter, IssueFilter::All);
    }
}
