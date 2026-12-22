//! Changing commits that are not pushed, and going back afterwards.

use super::common::*;
use lg::git::{Move, UndoFiles, with_repo};

/// Four commits, each adding a file of its own and the first a shared one.
fn four_commits() -> TempDir {
    let dir = init_repo();
    fs::write(dir.path().join("shared.txt"), "top\nmiddle\nbottom\n").unwrap();
    for name in ["one", "two", "three", "four"] {
        fs::write(dir.path().join(name), format!("{name}\n")).unwrap();
        commit_all(dir.path(), name);
    }
    dir
}

fn subjects(dir: &Path) -> Vec<String> {
    stdout_of(dir, &["log", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn sha(dir: &Path, rev: &str) -> String {
    stdout_of(dir, &["rev-parse", "--short", rev])
        .trim()
        .to_string()
}

fn write(dir: &Path, path: &str, text: &str) {
    fs::write(dir.join(path), text).unwrap();
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap()
}

#[test]
fn staged_changes_go_into_an_earlier_commit_and_unstaged_ones_stay() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "two", "two, fixed\n");
    stage_in(dir, "two");
    write(dir, "three", "three, being edited\n");

    with_repo(dir, || lg::git::fixup_into(&sha(dir, "HEAD~2"))).unwrap();

    assert_eq!(subjects(dir), ["four", "three", "two", "one"]);
    assert_eq!(stdout_of(dir, &["show", "HEAD~2:two"]), "two, fixed\n");
    assert_eq!(stdout_of(dir, &["show", "HEAD~3:one"]), "one\n");
    assert_eq!(read(dir, "three"), "three, being edited\n");
    assert_eq!(stdout_of(dir, &["status", "--porcelain"]), " M three\n");
}

#[test]
fn the_first_and_the_last_commit_take_a_fixup_too() {
    for rev in ["HEAD", "HEAD~3"] {
        let dir = four_commits();
        let dir = dir.path();
        write(dir, "extra", "extra\n");
        stage_in(dir, "extra");
        with_repo(dir, || lg::git::fixup_into(&sha(dir, rev))).unwrap();
        assert_eq!(subjects(dir), ["four", "three", "two", "one"]);
        assert_eq!(
            stdout_of(dir, &["show", &format!("{rev}:extra")]),
            "extra\n"
        );
        assert_eq!(stdout_of(dir, &["status", "--porcelain"]), "");
    }
}

#[test]
fn a_rewritten_commit_keeps_its_author_and_date() {
    let dir = four_commits();
    let dir = dir.path();
    git_ok(
        dir,
        &[
            "commit",
            "--amend",
            "--no-edit",
            "--author=Ada L <ada@example.com>",
            "--date=2020-02-03T04:05:06+0200",
        ],
    );
    let authored = |rev: &str| stdout_of(dir, &["log", "-1", "--format=%an %ae %aI", rev]);
    let before = authored("HEAD");

    with_repo(dir, || {
        lg::git::reword_commit(&sha(dir, "HEAD~1"), "third\n\nwith a body")
    })
    .unwrap();

    assert_eq!(subjects(dir), ["four", "third", "two", "one"]);
    assert_eq!(authored("HEAD"), before);
    assert_eq!(
        stdout_of(dir, &["log", "-1", "--format=%b", "HEAD~1"]).trim(),
        "with a body"
    );
}

#[test]
fn a_commit_moves_past_its_neighbour_either_way() {
    let dir = four_commits();
    let dir = dir.path();
    with_repo(dir, || {
        lg::git::move_commit(&sha(dir, "HEAD~1"), Move::Older)
    })
    .unwrap();
    assert_eq!(subjects(dir), ["four", "two", "three", "one"]);
    with_repo(dir, || {
        lg::git::move_commit(&sha(dir, "HEAD~1"), Move::Newer)
    })
    .unwrap();
    assert_eq!(subjects(dir), ["two", "four", "three", "one"]);
    assert_eq!(stdout_of(dir, &["status", "--porcelain"]), "");
}

#[test]
fn dropping_a_commit_takes_its_change_out_and_leaves_edits_alone() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "four", "four, being edited\n");

    with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD~2"))).unwrap();

    assert_eq!(subjects(dir), ["four", "three", "one"]);
    assert!(!dir.join("two").exists());
    assert_eq!(read(dir, "four"), "four, being edited\n");
}

/// What a rewrite could break: the branch, the index and the files.
fn everything(dir: &Path) -> (String, String, String) {
    (
        stdout_of(dir, &["rev-parse", "HEAD"]),
        stdout_of(dir, &["status", "--porcelain"]),
        stdout_of(dir, &["diff", "HEAD"]),
    )
}

#[test]
fn a_rewrite_that_conflicts_changes_nothing() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "shared.txt", "top\nlater\nbottom\n");
    commit_all(dir, "change the middle");
    write(dir, "shared.txt", "top\nlater still\nbottom\n");
    commit_all(dir, "change it again");
    write(dir, "four", "edited\n");
    let before = everything(dir);

    let conflict = with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD~1"))).unwrap_err();
    assert!(conflict.to_string().contains("shared.txt"), "{conflict}");
    assert_eq!(everything(dir), before);
    assert!(with_repo(dir, || lg::git::move_commit(&sha(dir, "HEAD"), Move::Older)).is_err());
    assert_eq!(everything(dir), before);

    write(dir, "shared.txt", "top\nstaged\nbottom\n");
    stage_in(dir, "shared.txt");
    let before = everything(dir);
    assert!(with_repo(dir, || lg::git::fixup_into(&sha(dir, "HEAD~3"))).is_err());
    assert_eq!(everything(dir), before);
}

#[test]
fn pushed_and_merged_history_is_left_alone() {
    let (dir, _bare) = repo_with_origin();
    let dir = dir.path();
    let before = everything(dir);
    assert!(with_repo(dir, || lg::git::reword_commit(&sha(dir, "HEAD"), "x")).is_err());
    assert_eq!(everything(dir), before);

    let dir = four_commits();
    let dir = dir.path();
    git_ok(dir, &["checkout", "-q", "-b", "side", "HEAD~1"]);
    write(dir, "side", "side\n");
    commit_all(dir, "side");
    git_ok(dir, &["checkout", "-q", "main"]);
    git_ok(dir, &["merge", "-q", "--no-edit", "side"]);
    let before = everything(dir);
    assert!(with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD~2"))).is_err());
    assert_eq!(everything(dir), before);
}

fn undo_latest(dir: &Path, files: UndoFiles) -> anyhow::Result<String> {
    with_repo(dir, || {
        let (head, points) = lg::git::undo_points()?;
        lg::git::go_back(&head, &points[0].sha, files)
    })
}

#[test]
fn undo_goes_back_to_before_a_commit_amend_reset_merge_and_rewrite() {
    type Step = fn(&Path);
    let steps: [(&str, Step); 5] = [
        ("commit", |dir| {
            write(dir, "five", "five\n");
            commit_all(dir, "five");
        }),
        ("amend", |dir| {
            write(dir, "four", "amended\n");
            git_ok(dir, &["commit", "-q", "-a", "--amend", "-m", "amended"]);
        }),
        ("reset", |dir| {
            git_ok(dir, &["reset", "-q", "--hard", "HEAD~2"])
        }),
        ("merge", |dir| {
            git_ok(dir, &["checkout", "-q", "-b", "side", "HEAD~1"]);
            write(dir, "side", "side\n");
            commit_all(dir, "side");
            git_ok(dir, &["checkout", "-q", "main"]);
            git_ok(dir, &["merge", "-q", "--no-edit", "side"]);
        }),
        ("rewrite", |dir| {
            with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD~1"))).unwrap();
        }),
    ];
    for (name, step) in steps {
        let dir = four_commits();
        let dir = dir.path();
        let before = everything(dir);
        step(dir);
        assert_ne!(everything(dir), before, "{name}");
        undo_latest(dir, UndoFiles::GoBack).unwrap();
        assert_eq!(everything(dir), before, "{name}");
    }
}

#[test]
fn undo_can_leave_the_files_and_can_itself_be_undone() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "five", "five\n");
    commit_all(dir, "five");
    let after = everything(dir);

    undo_latest(dir, UndoFiles::Stay).unwrap();
    assert_eq!(subjects(dir)[0], "four");
    assert_eq!(stdout_of(dir, &["status", "--porcelain"]), "A  five\n");

    undo_latest(dir, UndoFiles::Stay).unwrap();
    assert_eq!(everything(dir), after);
}

#[test]
fn undo_never_overwrites_an_edit() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "one", "committed\n");
    commit_all(dir, "change one");
    write(dir, "one", "being edited\n");
    let before = everything(dir);
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert_eq!(everything(dir), before);
}

/// Switching branches is not a step of the branch switched to.
#[test]
fn undo_stays_on_the_branch_it_is_asked_on() {
    let dir = four_commits();
    let dir = dir.path();
    git_ok(dir, &["checkout", "-q", "-b", "side", "HEAD~2"]);
    write(dir, "side", "side\n");
    commit_all(dir, "side");
    let main = sha(dir, "main");
    undo_latest(dir, UndoFiles::GoBack).unwrap();
    assert_eq!(head_branch(dir), "side");
    assert_eq!(subjects(dir), ["two", "one"]);
    assert_eq!(sha(dir, "main"), main);
}

/// A file taken out of git and ignored is only on disk: nothing can bring an
/// edit to it back.
#[test]
fn an_edited_ignored_file_is_never_overwritten() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, ".env", "old\n");
    commit_all(dir, "track the settings");
    git_ok(dir, &["rm", "-q", "--cached", ".env"]);
    write(dir, ".gitignore", ".env\n");
    git_ok(dir, &["add", ".gitignore"]);
    git_ok(dir, &["commit", "-q", "-m", "stop tracking them"]);

    write(dir, ".env", "my edit\n");
    let before = everything(dir);
    assert!(with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD"))).is_err());
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert_eq!(read(dir, ".env"), "my edit\n");
    assert_eq!(everything(dir), before);

    // Nothing is lost by writing the same thing over it.
    write(dir, ".env", "old\n");
    undo_latest(dir, UndoFiles::GoBack).unwrap();
    assert_eq!(subjects(dir)[0], "track the settings");
}

#[test]
fn an_ignored_file_where_a_folder_has_to_go_is_kept() {
    let dir = four_commits();
    let dir = dir.path();
    fs::create_dir(dir.join("out")).unwrap();
    write(dir, "out/log", "tracked\n");
    commit_all(dir, "track a log");
    git_ok(dir, &["rm", "-q", "-r", "out"]);
    write(dir, ".gitignore", "out\n");
    commit_all(dir, "ignore it");
    write(dir, "out", "only here\n");
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert_eq!(read(dir, "out"), "only here\n");
}

#[test]
fn undo_never_throws_away_what_is_staged() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "one", "staged\n");
    stage_in(dir, "one");
    write(dir, "one", "worked on since\n");
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert_eq!(stdout_of(dir, &["show", ":one"]), "staged\n");

    undo_latest(dir, UndoFiles::Stay).unwrap();
    assert_eq!(subjects(dir)[0], "three");
    assert_eq!(stdout_of(dir, &["show", ":one"]), "staged\n");
    assert_eq!(read(dir, "one"), "worked on since\n");
}

#[test]
fn an_ignored_file_is_kept_when_only_the_case_of_its_name_differs() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "Env", "old\n");
    commit_all(dir, "track the settings");
    git_ok(dir, &["rm", "-q", "Env"]);
    write(dir, ".gitignore", "env\n");
    commit_all(dir, "stop tracking them");
    write(dir, "env", "mine\n");
    if !dir.join("ENV").exists() {
        return; // The disk tells the two apart, so neither is in the way.
    }
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert!(with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD"))).is_err());
    assert_eq!(read(dir, "env"), "mine\n");
}

#[test]
fn undo_goes_ahead_when_the_ignored_link_in_the_way_is_the_same() {
    let dir = four_commits();
    let dir = dir.path();
    std::os::unix::fs::symlink("one", dir.join("link")).unwrap();
    commit_all(dir, "track a link");
    git_ok(dir, &["rm", "-q", "--cached", "link"]);
    write(dir, ".gitignore", "link\n");
    git_ok(dir, &["add", ".gitignore"]);
    git_ok(dir, &["commit", "-q", "-m", "stop tracking it"]);
    undo_latest(dir, UndoFiles::GoBack).unwrap();
    assert_eq!(subjects(dir)[0], "track a link");
    assert_eq!(fs::read_link(dir.join("link")).unwrap(), Path::new("one"));
}

#[test]
fn undo_brings_back_a_submodule_whose_folder_is_still_there() {
    let inner = four_commits();
    let dir = four_commits();
    let dir = dir.path();
    let from = inner.path().to_string_lossy().into_owned();
    let allow = "protocol.file.allow=always";
    git_ok(
        dir,
        &["-c", allow, "submodule", "--quiet", "add", &from, "sub"],
    );
    git_ok(dir, &["commit", "-q", "-m", "add sub"]);
    git_ok(dir, &["rm", "-q", "--cached", "sub"]);
    git_ok(dir, &["commit", "-q", "-m", "forget sub"]);
    write(dir, "sub/one", "edited inside\n");
    undo_latest(dir, UndoFiles::GoBack).unwrap();
    assert_eq!(subjects(dir)[0], "add sub");
    assert_eq!(read(dir, "sub/one"), "edited inside\n");
}

#[test]
fn an_ignored_file_is_kept_where_a_folder_still_partly_tracked_was() {
    let dir = four_commits();
    let dir = dir.path();
    fs::create_dir(dir.join("out")).unwrap();
    write(dir, "out/log", "log\n");
    write(dir, "out/kept", "kept\n");
    commit_all(dir, "track a folder");
    git_ok(dir, &["rm", "-q", "out/log"]);
    write(dir, ".gitignore", "out\n");
    commit_all(dir, "drop the log");
    fs::remove_dir_all(dir.join("out")).unwrap();
    write(dir, "out", "only here\n");
    assert!(undo_latest(dir, UndoFiles::GoBack).is_err());
    assert!(with_repo(dir, || lg::git::drop_commit(&sha(dir, "HEAD"))).is_err());
    assert_eq!(read(dir, "out"), "only here\n");
}

#[test]
fn undo_leaves_a_file_announced_to_git_announced() {
    let dir = four_commits();
    let dir = dir.path();
    write(dir, "soon", "not yet\n");
    git_ok(dir, &["add", "-N", "soon"]);
    let before = stdout_of(dir, &["status", "--porcelain"]);
    undo_latest(dir, UndoFiles::GoBack).unwrap();
    assert_eq!(subjects(dir)[0], "three");
    assert_eq!(stdout_of(dir, &["status", "--porcelain"]), before);
    assert_eq!(read(dir, "soon"), "not yet\n");
}
