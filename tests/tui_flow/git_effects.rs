//! What is shown for a moment after the history has been changed.

use super::common::*;
use lg::state::{GitEffect, GitEffectKind};
use std::time::Duration;

fn app() -> lg::app::HeadlessApp<TestBackend> {
    let mut app = lg::app::HeadlessApp::new(TestBackend::new(140, 40)).unwrap();
    let commit = |sha: &str, subject: &str| Commit {
        sha: sha.into(),
        author: "Ada".into(),
        author_short: "A".into(),
        parents: Vec::new(),
        is_first_parent: true,
        subject: subject.into(),
    };
    app.state.branch = Some("main".into());
    app.state.commits_ref = Some("main".into());
    app.state.commits = vec![commit("aaaaaaa", "newest"), commit("ccccccc", "oldest")];
    app.state.decorative_animations = true;
    app.render().unwrap();
    app
}

fn effects() -> [GitEffectKind; 2] {
    [
        GitEffectKind::Rewind,
        GitEffectKind::Crumble {
            sha: "bbbbbbb".into(),
            row: 1,
            text: "bbbbbbb A  dropped".into(),
        },
    ]
}

#[test]
fn an_effect_plays_and_then_leaves_the_panes_as_they_were() {
    for kind in effects() {
        let mut app = app();
        let still = buffer_text(&app);
        app.state.git_effect = Some(GitEffect {
            kind,
            started_ms: app.state.animation_ms,
        });
        app.state.skip_animation(Duration::from_millis(120));
        app.render().unwrap();
        assert_ne!(buffer_text(&app), still, "it can be seen");
        app.state.skip_animation(Duration::from_secs(2));
        app.render().unwrap();
        assert_eq!(buffer_text(&app), still, "and is over");
    }
}

#[test]
fn nothing_plays_with_animations_off() {
    for kind in effects() {
        let mut app = app();
        app.state.decorative_animations = false;
        app.render().unwrap();
        let still = buffer_text(&app);
        app.state.git_effect = Some(GitEffect {
            kind,
            started_ms: app.state.animation_ms,
        });
        app.state.skip_animation(Duration::from_millis(120));
        app.render().unwrap();
        assert_eq!(buffer_text(&app), still);
    }
}

#[test]
fn an_effect_survives_any_size_of_screen_and_row() {
    for (width, height) in [(20, 8), (60, 14), (200, 60)] {
        for row in [0, 1, 500] {
            let mut app = lg::app::HeadlessApp::new(TestBackend::new(width, height)).unwrap();
            for kind in [
                GitEffectKind::Rewind,
                GitEffectKind::Crumble {
                    sha: "bbbbbbb".into(),
                    row,
                    text: "\u{5e73}\u{4eee} dropped ".repeat(30),
                },
            ] {
                app.state.git_effect = Some(GitEffect {
                    kind,
                    started_ms: app.state.animation_ms,
                });
                for _ in 0..20 {
                    app.state.skip_animation(Duration::from_millis(45));
                    app.render().unwrap();
                }
            }
        }
    }
}
