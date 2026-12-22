//! Staging, unstaging and discarding single hunks.

use super::common::*;

/// The hunks the diff pane shows for `path`, read the way lg reads them.
fn pane_hunks(dir: &Path, path: &str) -> Vec<lg::git::hunk::ShownHunk> {
    let text = lg::git::with_repo(dir, || lg::git::file_diff(path)).expect("file diff");
    lg::git::hunk::shown_hunks(&text, true)
}

fn side_hunks(
    hunks: &[lg::git::hunk::ShownHunk],
    side: lg::git::hunk::HunkSide,
) -> Vec<lg::git::hunk::ShownHunk> {
    hunks.iter().filter(|h| h.side == side).cloned().collect()
}

#[test]
fn staging_one_of_two_hunks_leaves_the_other_unstaged() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    edit_two_places(dir.path());

    let worktree = side_hunks(&pane_hunks(dir.path(), "notes.txt"), HunkSide::Worktree);
    assert_eq!(worktree.len(), 2, "{worktree:?}");
    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Stage, &worktree[1])).unwrap();

    let staged = stdout_of(dir.path(), &["diff", "--cached"]);
    let unstaged = stdout_of(dir.path(), &["diff"]);
    assert!(staged.contains("+line twenty-eight"), "{staged}");
    assert!(!staged.contains("+line two\n"), "{staged}");
    assert!(unstaged.contains("+line two\n"), "{unstaged}");
    assert!(!unstaged.contains("+line twenty-eight"), "{unstaged}");
    // The pane read again shows one hunk on each side.
    let hunks = pane_hunks(dir.path(), "notes.txt");
    assert_eq!(side_hunks(&hunks, HunkSide::Staged).len(), 1);
    assert_eq!(side_hunks(&hunks, HunkSide::Worktree).len(), 1);
}

#[test]
fn unstaging_a_staged_hunk_puts_it_back_in_the_worktree_only() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    edit_two_places(dir.path());
    stage_in(dir.path(), "notes.txt");

    let staged = side_hunks(&pane_hunks(dir.path(), "notes.txt"), HunkSide::Staged);
    assert_eq!(staged.len(), 2, "{staged:?}");
    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Unstage, &staged[0])).unwrap();

    let cached = stdout_of(dir.path(), &["diff", "--cached"]);
    let unstaged = stdout_of(dir.path(), &["diff"]);
    assert!(!cached.contains("+line two\n"), "{cached}");
    assert!(cached.contains("+line twenty-eight"), "{cached}");
    assert!(unstaged.contains("+line two\n"), "{unstaged}");
    let file = fs::read_to_string(dir.path().join("notes.txt")).unwrap();
    assert!(
        file.contains("line two\n"),
        "unstaging leaves the file alone"
    );
}

#[test]
fn discarding_a_hunk_undoes_only_that_hunk_in_the_file() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    edit_two_places(dir.path());

    let worktree = side_hunks(&pane_hunks(dir.path(), "notes.txt"), HunkSide::Worktree);
    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Discard, &worktree[0])).unwrap();

    let file = fs::read_to_string(dir.path().join("notes.txt")).unwrap();
    assert!(file.contains("line 2\n"), "{file}");
    assert!(!file.contains("line two"), "{file}");
    assert!(file.contains("line twenty-eight"), "the other hunk stays");
}

#[test]
fn a_hunk_is_refused_once_its_file_changed_under_it() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    edit_two_places(dir.path());
    let worktree = side_hunks(&pane_hunks(dir.path(), "notes.txt"), HunkSide::Worktree);

    // Edited again after the pane read it: the shown hunk is no longer there.
    let file = fs::read_to_string(dir.path().join("notes.txt")).unwrap();
    fs::write(
        dir.path().join("notes.txt"),
        file.replace("line two", "line TWO"),
    )
    .unwrap();

    let err = lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Stage, &worktree[0]))
        .expect_err("a stale hunk must not be applied");
    assert!(err.to_string().contains("changed since"), "{err}");
    assert!(
        stdout_of(dir.path(), &["diff", "--cached"]).is_empty(),
        "nothing was staged"
    );
}

#[test]
fn staging_the_hunk_of_an_untracked_file_adds_the_file() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    fs::write(dir.path().join("fresh.txt"), "new\nfile\n").unwrap();

    let worktree = side_hunks(&pane_hunks(dir.path(), "fresh.txt"), HunkSide::Worktree);
    assert_eq!(worktree.len(), 1, "{worktree:?}");
    let discard = lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Discard, &worktree[0]));
    assert!(
        discard.is_err(),
        "an untracked file is deleted, not discarded"
    );
    assert!(dir.path().join("fresh.txt").exists());

    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Stage, &worktree[0])).unwrap();
    let staged = stdout_of(dir.path(), &["diff", "--cached", "--name-only"]);
    assert_eq!(staged.trim(), "fresh.txt");
}

/// Diff settings the user chose for their own terminal: the pane still has
/// to read hunks it can stage.
#[test]
fn hunks_stage_whatever_the_users_diff_settings() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    git_ok(dir.path(), &["config", "diff.mnemonicPrefix", "true"]);
    git_ok(dir.path(), &["config", "color.ui", "always"]);
    edit_two_places(dir.path());
    fs::write(dir.path().join("fresh.txt"), "new\n").unwrap();

    let text = lg::git::with_repo(dir.path(), lg::git::all_diffs).expect("all diffs");
    let worktree = side_hunks(&lg::git::hunk::shown_hunks(&text, true), HunkSide::Worktree);
    let notes: Vec<_> = worktree.iter().filter(|h| h.path == "notes.txt").collect();
    let fresh: Vec<_> = worktree.iter().filter(|h| h.path == "fresh.txt").collect();
    assert!(!notes.is_empty() && !fresh.is_empty(), "{text}");
    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Stage, notes[0])).unwrap();
    lg::git::with_repo(dir.path(), || apply_hunk(HunkOp::Stage, fresh[0])).unwrap();

    let staged = stdout_of(dir.path(), &["diff", "--cached", "--name-only"]);
    assert!(staged.contains("notes.txt"), "{staged}");
    assert!(staged.contains("fresh.txt"), "{staged}");
    // What a commit message is written from is plain text too.
    let text = lg::git::with_repo(dir.path(), lg::git::staged_diff).expect("staged diff");
    assert!(text.contains("+++ b/notes.txt\n"), "{text}");
    assert!(!text.contains('\x1b'), "{text}");
}

/// The positions in a hunk of the lines reading `texts`, markers included.
fn lines_reading(
    hunk: &lg::git::hunk::ShownHunk,
    texts: &[&str],
) -> std::collections::BTreeSet<usize> {
    let picked: std::collections::BTreeSet<usize> = hunk
        .hunk
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| texts.contains(&line.to_patch_line().as_str()))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(picked.len(), texts.len(), "{:?}", hunk.hunk.lines);
    picked
}

/// `a b c` committed, with `a` and `b` replaced and a line added at the end.
fn three_lines_edited() -> TempDir {
    let dir = init_repo();
    fs::write(dir.path().join("abc.txt"), "a\nb\nc\n").unwrap();
    commit_all(dir.path(), "base");
    fs::write(dir.path().join("abc.txt"), "A\nB\nc\nd\n").unwrap();
    dir
}

fn index_text(dir: &Path, path: &str) -> String {
    stdout_of(dir, &["show", &format!(":{path}")])
}

fn apply_reading(
    dir: &Path,
    op: lg::git::hunk::HunkOp,
    side: lg::git::hunk::HunkSide,
    path: &str,
    texts: &[&str],
) -> anyhow::Result<String> {
    let hunk = side_hunks(&pane_hunks(dir, path), side).remove(0);
    let picked = lines_reading(&hunk, texts);
    lg::git::with_repo(dir, || lg::git::hunk::apply_lines(op, &hunk, &picked))
}

#[test]
fn staging_picked_lines_stages_those_and_no_others() {
    use lg::git::hunk::{HunkOp, HunkSide};
    for (picked, staged) in [
        (&["-a", "+A"][..], "A\nb\nc\n"),
        (&["-b", "+B"], "a\nB\nc\n"),
        (&["+d"], "a\nb\nc\nd\n"),
        (&["-b"], "a\nc\n"),
        (&["+B"], "a\nb\nB\nc\n"),
        (&["-a", "-b", "+A", "+B"], "A\nB\nc\n"),
    ] {
        let dir = three_lines_edited();
        apply_reading(
            dir.path(),
            HunkOp::Stage,
            HunkSide::Worktree,
            "abc.txt",
            picked,
        )
        .unwrap();
        assert_eq!(index_text(dir.path(), "abc.txt"), staged, "{picked:?}");
        assert_eq!(
            fs::read_to_string(dir.path().join("abc.txt")).unwrap(),
            "A\nB\nc\nd\n",
            "staging leaves the file alone"
        );
    }
}

#[test]
fn unstaging_and_discarding_picked_lines_undoes_only_them() {
    use lg::git::hunk::{HunkOp, HunkSide};
    for (picked, left) in [
        (&["-a", "+A"][..], "a\nB\nc\nd\n"),
        (&["-b", "+B"], "A\nb\nc\nd\n"),
        (&["+d"], "A\nB\nc\n"),
    ] {
        let dir = three_lines_edited();
        apply_reading(
            dir.path(),
            HunkOp::Discard,
            HunkSide::Worktree,
            "abc.txt",
            picked,
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("abc.txt")).unwrap(),
            left,
            "{picked:?}"
        );

        let dir = three_lines_edited();
        stage_in(dir.path(), "abc.txt");
        apply_reading(
            dir.path(),
            HunkOp::Unstage,
            HunkSide::Staged,
            "abc.txt",
            picked,
        )
        .unwrap();
        assert_eq!(index_text(dir.path(), "abc.txt"), left, "{picked:?}");
    }
}

#[test]
fn part_of_a_new_or_deleted_file_can_be_staged() {
    use lg::git::hunk::{HunkOp, HunkSide};
    let dir = three_lines_edited();
    fs::write(dir.path().join("new.txt"), "one\ntwo\nthree\n").unwrap();
    apply_reading(
        dir.path(),
        HunkOp::Stage,
        HunkSide::Worktree,
        "new.txt",
        &["+two"],
    )
    .unwrap();
    assert_eq!(index_text(dir.path(), "new.txt"), "two\n");

    apply_reading(
        dir.path(),
        HunkOp::Stage,
        HunkSide::Worktree,
        "new.txt",
        &["+one"],
    )
    .unwrap();
    apply_reading(
        dir.path(),
        HunkOp::Unstage,
        HunkSide::Staged,
        "new.txt",
        &["+two"],
    )
    .unwrap();
    assert_eq!(index_text(dir.path(), "new.txt"), "one\n");

    fs::remove_file(dir.path().join("abc.txt")).unwrap();
    apply_reading(
        dir.path(),
        HunkOp::Stage,
        HunkSide::Worktree,
        "abc.txt",
        &["-b"],
    )
    .unwrap();
    assert_eq!(index_text(dir.path(), "abc.txt"), "a\nc\n");
}

/// Adding behind a last line that has no newline changes that line too, so
/// the added line cannot be staged without it.
#[test]
fn a_missing_last_newline_never_corrupts_what_is_staged() {
    use lg::git::hunk::{HunkOp, HunkSide};
    let dir = init_repo();
    fs::write(dir.path().join("end.txt"), "a\nlast").unwrap();
    commit_all(dir.path(), "base");
    fs::write(dir.path().join("end.txt"), "A\nlast\nmore\n").unwrap();

    let refused = apply_reading(
        dir.path(),
        HunkOp::Stage,
        HunkSide::Worktree,
        "end.txt",
        &["+more"],
    );
    assert!(refused.is_err());
    assert_eq!(index_text(dir.path(), "end.txt"), "a\nlast");

    apply_reading(
        dir.path(),
        HunkOp::Stage,
        HunkSide::Worktree,
        "end.txt",
        &["-a", "+A"],
    )
    .unwrap();
    assert_eq!(index_text(dir.path(), "end.txt"), "A\nlast");
}

/// Eight blocks that read the same, with lines added at the top so that every
/// hunk below has another number on each side.
fn repeating_blocks() -> (TempDir, Vec<String>) {
    let dir = init_repo();
    let lines: Vec<String> = (0..8)
        .flat_map(|_| (1..=9).map(|n| format!("row {n}")))
        .collect();
    fs::write(dir.path().join("rows.txt"), lines.join("\n") + "\n").unwrap();
    commit_all(dir.path(), "rows");
    (dir, lines)
}

fn with_top(lines: &[String]) -> String {
    let top = (0..18).map(|n| format!("top {n}"));
    top.chain(lines.iter().cloned())
        .map(|line| line + "\n")
        .collect()
}

#[test]
fn a_hunk_lands_where_it_is_shown_among_identical_blocks() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk, apply_lines};
    let (dir, original) = repeating_blocks();
    let dir = dir.path();
    let mut edited = original.clone();
    edited.splice(33..33, ["X".to_string(), "Y".to_string()]);
    fs::write(dir.join("rows.txt"), with_top(&edited)).unwrap();
    let hunk = |side| {
        side_hunks(&pane_hunks(dir, "rows.txt"), side)
            .into_iter()
            .find(|shown| shown.hunk.lines.iter().any(|line| line.text == "X"))
            .expect("the hunk with X")
    };
    let index_with = |added: &[&str]| {
        let mut lines = original.clone();
        lines.splice(33..33, added.iter().map(|line| line.to_string()));
        lines.join("\n") + "\n"
    };
    let apply = |op, side, only: Option<&str>| {
        let shown = hunk(side);
        lg::git::with_repo(dir, || match only {
            Some(text) => apply_lines(op, &shown, &lines_reading(&shown, &[&format!("+{text}")])),
            None => apply_hunk(op, &shown),
        })
        .unwrap();
    };

    apply(HunkOp::Stage, HunkSide::Worktree, Some("X"));
    assert_eq!(index_text(dir, "rows.txt"), index_with(&["X"]));
    git_ok(dir, &["reset", "-q"]);
    apply(HunkOp::Stage, HunkSide::Worktree, None);
    assert_eq!(index_text(dir, "rows.txt"), index_with(&["X", "Y"]));

    stage_in(dir, "rows.txt");
    apply(HunkOp::Unstage, HunkSide::Staged, None);
    assert_eq!(index_text(dir, "rows.txt"), with_top(&original));

    git_ok(dir, &["reset", "-q"]);
    apply(HunkOp::Discard, HunkSide::Worktree, None);
    let file = fs::read_to_string(dir.join("rows.txt")).unwrap();
    assert_eq!(file, with_top(&original));
}

#[test]
fn text_that_is_not_utf8_is_never_rewritten() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = init_repo();
    let dir = dir.path();
    let rows: String = (0..30).map(|n| format!("row {n}\n")).collect();
    fs::write(dir.join("menu.txt"), &rows).unwrap();
    commit_all(dir, "menu");
    let mut edited = b"plain\n".to_vec();
    edited.extend(rows.as_bytes());
    edited.extend(b"caf\xe9\n");
    fs::write(dir.join("menu.txt"), &edited).unwrap();

    let hunks = side_hunks(&pane_hunks(dir, "menu.txt"), HunkSide::Worktree);
    let latin = hunks.last().unwrap();
    for op in [HunkOp::Stage, HunkOp::Discard] {
        assert!(lg::git::with_repo(dir, || apply_hunk(op, latin)).is_err());
    }
    assert_eq!(index_text(dir, "menu.txt"), rows);
    assert_eq!(fs::read(dir.join("menu.txt")).unwrap(), edited);

    // A hunk of the same file that is plain text is still fine.
    lg::git::with_repo(dir, || apply_hunk(HunkOp::Stage, &hunks[0])).unwrap();
    assert_eq!(index_text(dir, "menu.txt"), format!("plain\n{rows}"));
}

/// The lines a hunk has on one side, each with the newline it has or lacks.
fn side_of(hunk: &lg::git::patch::Hunk, other: lg::git::patch::LineKind) -> Vec<String> {
    use lg::git::patch::LineKind;
    let mut out = Vec::new();
    for (at, line) in hunk.lines.iter().enumerate() {
        if line.kind == LineKind::NoNewline || line.kind == other {
            continue;
        }
        let bare = hunk
            .lines
            .get(at + 1)
            .is_some_and(|next| next.kind == LineKind::NoNewline);
        out.push(format!("{}{}", line.text, if bare { "" } else { "\n" }));
    }
    out
}

/// `text` with the `len` lines from number `start` on replaced.
fn replaced(text: &str, start: usize, len: usize, with: Vec<String>) -> String {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let from = if len == 0 { start } else { start - 1 };
    lines.splice(from..from + len, with);
    lines.concat()
}

/// Files full of repeated lines, changed at random: every hunk goes exactly
/// where the diff says it is, however much context the user's git shows.
#[test]
fn every_hunk_goes_where_the_diff_says_with_any_amount_of_context() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    use lg::git::patch::LineKind;
    let mut state = 7u64;
    let mut below = move |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as usize % n
    };
    for context in ["0", "1", "3"] {
        let dir = init_repo();
        let dir = dir.path();
        git_ok(dir, &["config", "diff.context", context]);
        for round in 0..12 {
            let mut lines: Vec<String> = (0..30).map(|_| format!("row {}\n", below(3))).collect();
            let old = lines.concat();
            for _ in 0..4 {
                let at = below(lines.len());
                match below(3) {
                    0 => drop(lines.remove(at)),
                    1 => lines.insert(at, format!("row {}\n", below(3))),
                    _ => lines[at] = format!("new {}\n", below(3)),
                }
            }
            let mut new = lines.concat();
            if round % 3 == 0 {
                new.pop();
            }
            fs::write(dir.join("rows"), &old).unwrap();
            commit_all(dir, "old");
            fs::write(dir.join("rows"), &new).unwrap();
            let hunks = side_hunks(&pane_hunks(dir, "rows"), HunkSide::Worktree);
            if hunks.is_empty() {
                continue;
            }
            let shown = &hunks[below(hunks.len())];
            let hunk = &shown.hunk;
            let about = format!("context {context}, {} of\n{old}--\n{new}", hunk.header);

            lg::git::with_repo(dir, || apply_hunk(HunkOp::Stage, shown)).expect(&about);
            let added = side_of(hunk, LineKind::Removed);
            let staged = replaced(&old, hunk.old_start, hunk.old_len, added);
            assert_eq!(index_text(dir, "rows"), staged, "staged: {about}");
            git_ok(dir, &["reset", "-q"]);

            lg::git::with_repo(dir, || apply_hunk(HunkOp::Discard, shown)).expect(&about);
            let removed = side_of(hunk, LineKind::Added);
            let kept = replaced(&new, hunk.new_start, hunk.new_len, removed);
            let file = fs::read_to_string(dir.join("rows")).unwrap();
            assert_eq!(file, kept, "discarded: {about}");
            git_ok(dir, &["reset", "-q", "--hard"]);
        }
    }
}

#[test]
fn unstaging_a_hunk_of_a_renamed_file_keeps_the_rename() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk};
    let dir = thirty_lines_repo();
    let dir = dir.path();
    git_ok(dir, &["mv", "notes.txt", "moved.txt"]);
    let edited = fs::read_to_string(dir.join("moved.txt"))
        .unwrap()
        .replace("line 2\n", "line two\n")
        .replace("line 28\n", "line twenty-eight\n");
    fs::write(dir.join("moved.txt"), &edited).unwrap();
    stage_in(dir, "moved.txt");

    let text = lg::git::with_repo(dir, lg::git::all_diffs).unwrap();
    let staged = side_hunks(&lg::git::hunk::shown_hunks(&text, true), HunkSide::Staged);
    assert_eq!(staged[0].old_path, "notes.txt", "shown as a rename");
    lg::git::with_repo(dir, || apply_hunk(HunkOp::Unstage, &staged[0])).unwrap();

    let index = index_text(dir, "moved.txt");
    assert!(index.contains("line 2\n"), "{index}");
    assert!(index.contains("line twenty-eight\n"), "{index}");
    let tracked = stdout_of(dir, &["ls-files"]);
    assert!(!tracked.contains("notes.txt"), "{tracked}");
    assert_eq!(fs::read_to_string(dir.join("moved.txt")).unwrap(), edited);
}
