//! The Commits pane's keys for changing commits, and the undo list.

use super::common::*;
use lg::git::{Move, UndoFiles, UndoPoint};

fn commit(sha: &str, subject: &str) -> Commit {
    Commit {
        sha: sha.into(),
        author: "Ada".into(),
        author_short: "A".into(),
        parents: Vec::new(),
        is_first_parent: true,
        subject: subject.into(),
    }
}

fn commits_app() -> lg::app::HeadlessApp<TestBackend> {
    let mut app = lg::app::HeadlessApp::new(TestBackend::new(140, 40)).unwrap();
    app.state.branch = Some("main".into());
    app.state.commits_ref = Some("main".into());
    app.state.commits = vec![commit("aaaaaaa", "newest"), commit("bbbbbbb", "older")];
    app.state.focus = Pane::Commits;
    app.state.commits_list.idx = 1;
    app.render().unwrap();
    app
}

#[test]
fn fixup_needs_something_staged_and_a_yes() {
    let mut app = commits_app();
    app.send_key(key(KeyCode::Char('x'))).unwrap();
    assert_eq!(app.state.modal, Modal::None);
    assert_eq!(app.state.pending_action, None);

    app.state.files = make_state_with_files().files;
    app.send_key(key(KeyCode::Char('x'))).unwrap();
    assert_eq!(app.state.pending_action, None, "nothing runs before yes");
    app.send_key(key(KeyCode::Char('y'))).unwrap();
    assert_eq!(
        app.state.pending_action,
        Some(PendingAction::FixupInto {
            sha: "bbbbbbb".into()
        })
    );
}

#[test]
fn dropping_asks_and_moving_does_not() {
    let mut app = commits_app();
    app.send_key(key(KeyCode::Char('d'))).unwrap();
    assert_eq!(app.state.pending_action, None);
    app.send_key(key(KeyCode::Char('y'))).unwrap();
    assert_eq!(
        app.state.pending_action.take(),
        Some(PendingAction::DropCommit {
            sha: "bbbbbbb".into()
        })
    );

    for (letter, way) in [('J', Move::Older), ('K', Move::Newer)] {
        app.send_key(key(KeyCode::Char(letter))).unwrap();
        assert_eq!(
            app.state.pending_action.take(),
            Some(PendingAction::MoveCommit {
                sha: "bbbbbbb".into(),
                way
            })
        );
    }
}

#[test]
fn another_branchs_commits_are_not_changed() {
    let mut app = commits_app();
    app.state.commits_ref = Some("feature".into());
    app.state.files = make_state_with_files().files;
    for letter in ['x', 'r', 'd', 'J', 'K'] {
        app.send_key(key(KeyCode::Char(letter))).unwrap();
        assert_eq!(app.state.modal, Modal::None, "{letter}");
        assert_eq!(app.state.pending_action, None, "{letter}");
    }
}

#[test]
fn rewording_saves_to_that_commit_and_gives_the_draft_back() {
    let mut app = commits_app();
    app.state.commit_amend_draft = Some("a draft".into());
    app.state.commit_amend = true;
    app.state.commit_reword = Some("bbbbbbb".into());
    app.state.commit_message = "better words".into();
    app.state.modal = Modal::Commit;
    app.send_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
        .unwrap();
    assert_eq!(
        app.state.pending_action.take(),
        Some(PendingAction::RewordCommit {
            sha: "bbbbbbb".into(),
            message: "better words".into()
        })
    );

    app.send_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL))
        .unwrap();
    assert_eq!(app.state.commit_message, "a draft");
    app.send_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
        .unwrap();
    assert_eq!(app.state.pending_action, Some(PendingAction::Commit));
}

#[test]
fn the_undo_list_goes_back_to_the_step_picked_once_confirmed() {
    for (press, files) in [
        (KeyCode::Enter, UndoFiles::GoBack),
        (KeyCode::Char('s'), UndoFiles::Stay),
    ] {
        let mut app = commits_app();
        let point = |sha: &str, undoes: &str| UndoPoint {
            sha: sha.into(),
            subject: "subject".into(),
            undoes: undoes.into(),
            age: "2 minutes ago".into(),
        };
        app.state.undo.head = "head".into();
        app.state.undo.points = vec![
            point("1111111", "commit (amend): x"),
            point("2222222", "merge side"),
        ];
        app.state.modal = Modal::Undo;
        app.render().unwrap();
        assert!(buffer_text(&app).contains("merge side"));

        app.send_key(key(KeyCode::Char('j'))).unwrap();
        app.send_key(key(press)).unwrap();
        assert_eq!(app.state.pending_action, None, "nothing runs before yes");
        app.send_key(key(KeyCode::Char('y'))).unwrap();
        assert_eq!(
            app.state.pending_action,
            Some(PendingAction::GoBack {
                head: "head".into(),
                sha: "2222222".into(),
                files
            })
        );
    }
}

/// Ctrl with a letter is not that letter: what a slip of the finger does has
/// to be nothing.
#[test]
fn a_letter_held_with_ctrl_or_alt_is_not_the_letter() {
    for held in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        for focus in [Pane::Files, Pane::Branches, Pane::Commits, Pane::Main] {
            for letter in "abefgijklmoqrstvwxyzJKASZ".chars() {
                let mut app = commits_app();
                app.state.files = make_state_with_files().files;
                app.state.focus = focus;
                app.send_key(KeyEvent::new(KeyCode::Char(letter), held))
                    .unwrap();
                let what = format!("{held:?} {letter} in {focus:?}");
                assert_eq!(app.state.modal, Modal::None, "{what}");
                assert_eq!(app.state.pending_action, None, "{what}");
                assert!(!app.state.should_quit, "{what}");
            }
        }
    }
}
