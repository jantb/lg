//! A file's history and blame.

use super::common::*;

/// `poem.txt` written over two commits, the second under a new name.
fn renamed_poem() -> TempDir {
    let dir = init_repo();
    fs::write(
        dir.path().join("draft.txt"),
        "roses\nviolets\nsugar\nhoney\n",
    )
    .unwrap();
    commit_all(dir.path(), "write the draft");
    git_ok(dir.path(), &["mv", "draft.txt", "poem.txt"]);
    fs::write(dir.path().join("poem.txt"), "roses\nviolets\nsugar\nsalt\n").unwrap();
    commit_all(dir.path(), "name the poem");
    fs::write(dir.path().join("other.txt"), "x\n").unwrap();
    commit_all(dir.path(), "unrelated work");
    dir
}

fn short_sha(dir: &Path, rev: &str) -> String {
    stdout_of(dir, &["rev-parse", rev])[..8].to_string()
}

#[test]
fn a_files_history_follows_it_through_a_rename() {
    let dir = renamed_poem();
    let log =
        lg::git::with_repo(dir.path(), || lg::git::file_history("poem.txt", 50)).expect("history");
    assert!(log.contains("name the poem"), "{log}");
    assert!(log.contains("write the draft"), "{log}");
    assert!(!log.contains("unrelated work"), "{log}");
}

#[test]
fn blame_names_the_commit_each_line_is_from() {
    let dir = renamed_poem();
    fs::write(
        dir.path().join("poem.txt"),
        "roses\nviolets\nsugar\nsalt\nunsaved\n",
    )
    .unwrap();
    let blame = lg::git::with_repo(dir.path(), || lg::git::file_blame("poem.txt")).expect("blame");
    let origin = |code: &str| {
        blame
            .lines()
            .take_while(|line| !line.ends_with(code))
            .chain(blame.lines().find(|line| line.ends_with(code)))
            .filter_map(lg::git::blamed_commit)
            .last()
            .map(str::to_string)
    };
    assert_eq!(origin("sugar"), Some(short_sha(dir.path(), "HEAD~2")));
    assert_eq!(origin("salt"), Some(short_sha(dir.path(), "HEAD~1")));
    assert_eq!(origin("unsaved"), Some(lg::git::UNCOMMITTED.to_string()));
}

#[test]
fn a_file_in_no_commit_has_a_history_that_says_so() {
    let dir = renamed_poem();
    fs::write(dir.path().join("new.txt"), "x\n").unwrap();
    let log = lg::git::with_repo(dir.path(), || lg::git::file_history("new.txt", 50)).unwrap();
    assert!(log.contains("new.txt"), "{log}");
}
