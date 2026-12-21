use lg::{
    session::{SessionKind, SessionSpec, Sessions},
    term::Spawn,
};
use ratatui::{buffer::Buffer, layout::Rect};
use std::time::{Duration, Instant};

#[test]
fn shell_and_agents_paint_inline_images_in_their_own_panes() {
    let dir = tempfile::tempdir().unwrap();
    let mut sessions = Sessions::new();
    let spawn = Spawn {
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            r"printf 'A\033_Ga=T,f=24,s=1,v=1,c=2,r=2,i=7,q=2;/wAA\033\\B'; read -r line".into(),
        ],
        cwd: dir.path().into(),
        env: vec![],
        env_remove: vec![],
    };
    for kind in [
        SessionKind::Terminal,
        SessionKind::Codex,
        SessionKind::Claude,
        SessionKind::Pi,
    ] {
        let id = sessions
            .start_with(
                SessionSpec {
                    label: "graphics".into(),
                    cwd: dir.path().into(),
                    sandboxed: false,
                    kind,
                    prompt: None,
                },
                &spawn,
                (4, 10),
            )
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !sessions.get(id).unwrap().screen().contents().contains('B') {
            sessions.pump();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut buf = Buffer::empty(Rect::new(0, 0, 12, 6));
        sessions
            .get(id)
            .unwrap()
            .render(Rect::new(1, 1, 10, 4), &mut buf);
        assert_eq!(buf[(1, 1)].symbol(), "A");
        assert_eq!(buf[(4, 2)].symbol(), "B");
        for x in 2..=3 {
            for y in 1..=2 {
                let cell = &buf[(x, y)];
                if cell.symbol() == "▀" {
                    assert_eq!(cell.fg, ratatui::style::Color::Rgb(255, 0, 0));
                } else {
                    assert!(cell.symbol().starts_with('\u{10eeee}'), "{cell:?}");
                }
            }
        }
    }
}
