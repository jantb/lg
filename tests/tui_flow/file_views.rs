//! Going from a diff to a file's history or blame, on to a commit, and back.

use super::common::*;
use lg::state::{DiffPlace, DiffSource};

const BLAME: &str = "\
1111aaaa 2026-01-02 AB     1\u{2502}fn main() {
                           2\u{2502}    old();
2222bbbb 2026-02-03 CD     3\u{2502}    new();
00000000 2026-03-04 NC     4\u{2502}}
";

fn app_showing(source: DiffSource, text: &str) -> lg::app::HeadlessApp<TestBackend> {
    let mut app = lg::app::HeadlessApp::new(TestBackend::new(120, 40)).unwrap();
    app.state.focus = Pane::Main;
    show(&mut app, source, text);
    app
}

fn show(app: &mut lg::app::HeadlessApp<TestBackend>, source: DiffSource, text: &str) {
    app.state.diff_source = source;
    app.state.set_diff_text(text.to_string());
    panel::main::arrive(&mut app.state);
    app.render().unwrap();
}

fn asked_for(state: &mut AppState) -> Option<DiffSource> {
    match state.pending_action.take() {
        Some(PendingAction::ShowInMain(DiffPlace { source, .. })) => Some(source),
        _ => None,
    }
}

#[test]
fn a_file_opens_its_history_and_its_blame() {
    for focus in [Pane::Files, Pane::Main] {
        for (letter, wanted) in [
            ('t', DiffSource::History("a.rs".into())),
            ('b', DiffSource::Blame("a.rs".into())),
        ] {
            let mut app = app_showing(DiffSource::File("a.rs".into()), "");
            app.state.files = make_state_with_files().files;
            app.state.files_list.idx = 1;
            app.state.focus = focus;
            app.send_key(key(KeyCode::Char(letter))).unwrap();
            assert_eq!(asked_for(&mut app.state), Some(wanted), "{focus:?}");
        }
    }
}

#[test]
fn enter_in_a_blame_opens_the_commit_the_line_is_from() {
    let mut app = app_showing(DiffSource::Blame("a.rs".into()), BLAME);
    app.send_key(key(KeyCode::Char(']'))).unwrap();
    app.send_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        asked_for(&mut app.state),
        Some(DiffSource::Commit("2222bbbb".into()))
    );

    app.send_key(key(KeyCode::Char(']'))).unwrap();
    app.send_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        asked_for(&mut app.state),
        None,
        "uncommitted lines have no commit to open"
    );
}

#[test]
fn backspace_goes_back_to_the_line_a_commit_was_opened_from() {
    let mut app = app_showing(DiffSource::Blame("a.rs".into()), BLAME);
    app.send_key(key(KeyCode::Char(']'))).unwrap();
    app.send_key(key(KeyCode::Enter)).unwrap();
    app.state.pending_action = None;
    show(
        &mut app,
        DiffSource::Commit("2222bbbb".into()),
        "commit 2222bbbb\n",
    );

    app.send_key(key(KeyCode::Backspace)).unwrap();
    let Some(PendingAction::ShowInMain(place)) = app.state.pending_action.take() else {
        panic!("Backspace asks for the blame again");
    };
    assert_eq!(place.source, DiffSource::Blame("a.rs".into()));
    app.state.log_commit = 0;
    app.state.diff_arrival = Some(place);
    show(&mut app, DiffSource::Blame("a.rs".into()), BLAME);

    app.send_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        asked_for(&mut app.state),
        Some(DiffSource::Commit("2222bbbb".into()))
    );
}

#[test]
fn blame_shows_the_code_with_where_it_came_from() {
    let app = app_showing(DiffSource::Blame("a.rs".into()), BLAME);
    let text = buffer_text(&app);
    for shown in ["1111aaaa", "2026-02-03", "fn main()", "new();"] {
        assert!(text.contains(shown), "{shown} is on screen: {text}");
    }
}
