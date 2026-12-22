//! Nothing the user has not committed is lost by what lg does around it.

use super::common::*;
use lg::git::with_repo;

fn write(dir: &Path, path: &str, text: impl AsRef<[u8]>) {
    let file = dir.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|_| format!("{path} is gone"))
}

fn commit(dir: &Path, path: &str, text: &str) {
    write(dir, path, text);
    git_ok(dir, &["add", "-f", "--", path]);
    git_ok(dir, &["commit", "-m", path]);
}

fn repo() -> TempDir {
    let dir = init_repo();
    commit(dir.path(), "notes.txt", "one\n");
    dir
}

/// `main`, which ignores `.env` and has one, and `other`, which tracks it.
fn env_ignored_here_and_tracked_on_other() -> TempDir {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, ".env", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    commit(at, ".gitignore", ".env\n");
    write(at, ".env", "mine\n");
    dir
}

#[test]
fn rolling_back_a_folder_keeps_what_its_gitignore_was_hiding() {
    let dir = repo();
    let at = dir.path();
    commit(at, "sub/.gitignore", "target\n");
    write(at, "sub/.gitignore", "target\nsecret\n");
    write(at, "sub/secret", "only copy\n");
    write(at, "sub/scratch", "listed in Files\n");
    with_repo(at, || lg::git::rollback_worktree_path("sub")).unwrap();
    assert_eq!(read(at, "sub/secret"), "only copy\n");
    assert_eq!(read(at, "sub/.gitignore"), "target\n");
    assert!(!at.join("sub/scratch").exists());
}

#[test]
fn rolling_back_a_new_file_or_folder_removes_it() {
    let dir = repo();
    let at = dir.path();
    write(at, "new/staged", "a\n");
    git_ok(at, &["add", "new"]);
    write(at, "new/loose", "b\n");
    with_repo(at, || lg::git::rollback_worktree_path("new")).unwrap();
    assert!(!at.join("new").exists());
    assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
}

#[test]
fn rolling_back_a_rename_brings_the_old_name_back() {
    for announced_only in [false, true] {
        let dir = repo();
        let at = dir.path();
        if announced_only {
            fs::rename(at.join("notes.txt"), at.join("moved.txt")).unwrap();
            git_ok(at, &["add", "-N", "moved.txt"]);
        } else {
            git_ok(at, &["mv", "notes.txt", "moved.txt"]);
        }
        with_repo(at, || lg::git::rollback_worktree_path("moved.txt")).unwrap();
        assert_eq!(read(at, "notes.txt"), "one\n");
        assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
    }
}

#[test]
fn rolling_back_a_rename_leaves_a_new_file_under_the_old_name() {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["mv", "notes.txt", "moved.txt"]);
    write(at, "notes.txt", "something new\n");
    with_repo(at, || lg::git::rollback_worktree_path("moved.txt")).unwrap();
    assert_eq!(read(at, "notes.txt"), "something new\n");
}

/// Staged edits whose file has since been put back as it was.
fn staged_and_reverted(at: &Path) {
    write(at, "notes.txt", "staged\n");
    git_ok(at, &["add", "notes.txt"]);
    write(at, "notes.txt", "one\n");
}

#[test]
fn popping_a_stash_brings_staged_changes_back() {
    let dir = repo();
    let at = dir.path();
    staged_and_reverted(at);
    with_repo(at, || lg::git::stash_push("")).unwrap();
    let sha = with_repo(at, lg::git::stash_list).unwrap()[0].sha.clone();
    with_repo(at, || lg::git::stash_pop(&sha)).unwrap();
    assert_eq!(stdout_of(at, &["show", ":notes.txt"]), "staged\n");
    assert_eq!(read(at, "notes.txt"), "one\n");
}

#[test]
fn a_stash_whose_staged_changes_no_longer_fit_is_kept() {
    let dir = repo();
    let at = dir.path();
    staged_and_reverted(at);
    write(at, "loose", "untracked\n");
    with_repo(at, || lg::git::stash_push("")).unwrap();
    commit(at, "notes.txt", "moved on\n");
    let sha = with_repo(at, lg::git::stash_list).unwrap()[0].sha.clone();
    let _ = with_repo(at, || lg::git::stash_pop(&sha));
    let staged = stdout_of(at, &["show", ":notes.txt"]);
    let kept = with_repo(at, lg::git::stash_list).unwrap();
    assert!(
        staged == "staged\n" || kept.iter().any(|entry| entry.sha == sha),
        "{staged}"
    );
    assert_eq!(read(at, "notes.txt"), "moved on\n");
}

#[test]
fn a_new_branch_and_a_merge_of_main_keep_what_is_staged() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    commit(at, "notes.txt", "one\n");
    git_ok(at, &["push"]);
    staged_and_reverted(at);
    with_repo(at, || lg::git::flow_create_feature_branch("main", "feat/a")).unwrap();
    assert_eq!(stdout_of(at, &["show", ":notes.txt"]), "staged\n");
    with_repo(at, || lg::git::flow_merge_main_into_current("feat/a")).unwrap();
    assert_eq!(stdout_of(at, &["show", ":notes.txt"]), "staged\n");
}

#[test]
fn an_ignored_file_is_not_overwritten_by_what_comes_in() {
    type Op = fn() -> anyhow::Result<String>;
    let ops: [(&str, Op); 3] = [
        ("checkout", || lg::git::checkout_branch("other")),
        ("cherry-pick", || lg::git::cherry_pick_commit("other")),
        ("pull", lg::git::pull),
    ];
    for (name, op) in ops {
        let dir = env_ignored_here_and_tracked_on_other();
        let at = dir.path();
        git_ok(at, &["branch", "--set-upstream-to", "other"]);
        write(at, "notes.txt", "edited\n");
        let result = with_repo(at, op);
        assert_eq!(read(at, ".env"), "mine\n", "{name}");
        assert_eq!(read(at, "notes.txt"), "edited\n", "{name}");
        assert!(result.is_err(), "{name} says it did not go through");
    }
}

/// Untracking a file is how it comes to be ignored; the other side still
/// having it must not block every merge from then on.
#[test]
fn a_file_untracked_here_does_not_stop_a_merge_from_a_side_that_still_has_it() {
    let dir = repo();
    let at = dir.path();
    commit(at, ".env", "shared\n");
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, "theirs.txt", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["rm", "--cached", ".env"]);
    commit(at, ".gitignore", ".env\n");
    write(at, ".env", "mine\n");
    git_ok(at, &["branch", "--set-upstream-to", "other"]);
    with_repo(at, lg::git::pull).unwrap();
    assert_eq!(read(at, "theirs.txt"), "theirs\n");
    assert_eq!(read(at, ".env"), "mine\n");
}

#[test]
fn bringing_a_branch_home_keeps_both_an_ignored_file_and_the_worktree() {
    let dir = env_ignored_here_and_tracked_on_other();
    let at = dir.path();
    let elsewhere = tempfile::tempdir().unwrap();
    let linked = elsewhere.path().join("other");
    git_ok(at, &["worktree", "add", linked.to_str().unwrap(), "other"]);
    let moved = with_repo(at, || lg::git::worktree_bring_home(&linked, "other"));
    assert!(moved.is_err());
    assert_eq!(read(at, ".env"), "mine\n");
    assert!(linked.exists());
}

fn conflicted(ours: &[u8], theirs: &[u8]) -> TempDir {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "other"]);
    write(at, "notes.txt", theirs);
    commit_all(at, "theirs");
    git_ok(at, &["checkout", "main"]);
    write(at, "notes.txt", ours);
    commit_all(at, "ours");
    assert!(!git(at, &["merge", "other"]).status.success());
    dir
}

#[test]
fn a_conflict_in_a_file_that_is_not_utf8_is_still_a_conflict() {
    let dir = conflicted(b"bl\xe5\n", b"gr\xf8nn\n");
    let at = dir.path();
    let head = stdout_of(at, &["rev-parse", "HEAD"]);
    let done = with_repo(at, || {
        lg::git::validate_conflict_resolution(lg::git::Followup::default())
    });
    assert!(done.is_err());
    assert_eq!(stdout_of(at, &["rev-parse", "HEAD"]), head);
}

#[test]
fn finishing_a_merge_commits_the_resolution_and_not_unrelated_files() {
    let dir = conflicted(b"ours\n", b"theirs\n");
    let at = dir.path();
    write(at, "notes.txt", "both\n");
    write(at, "private", "not for the merge\n");
    with_repo(at, || {
        lg::git::validate_conflict_resolution(lg::git::Followup::default())
    })
    .unwrap();
    assert_eq!(stdout_of(at, &["show", "HEAD:notes.txt"]), "both\n");
    let committed = stdout_of(at, &["ls-tree", "--name-only", "HEAD"]);
    assert!(!committed.contains("private"), "{committed}");
    assert_eq!(read(at, "private"), "not for the merge\n");
}

#[test]
fn an_unfinished_merge_is_not_forgotten_by_what_stashes() {
    let dir = conflicted(b"ours\n", b"theirs\n");
    let at = dir.path();
    write(at, "notes.txt", "both\n");
    git_ok(at, &["add", "notes.txt"]);
    git_ok(at, &["branch", "--set-upstream-to", "other"]);
    let results = with_repo(at, || {
        [
            lg::git::pull(),
            lg::git::stash_push(""),
            lg::git::checkout_branch("other"),
            lg::git::flow_create_feature_branch("main", "feat/b"),
        ]
    });
    assert!(results.iter().all(Result::is_err), "{results:?}");
    assert!(at.join(".git/MERGE_HEAD").exists());
    assert_eq!(read(at, "notes.txt"), "both\n");
}

#[test]
fn a_transferred_diff_keeps_text_that_is_not_utf8() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "feat/old"]);
    write(at, "latin", b"bl\xe5b\xe6r\n");
    commit_all(at, "latin");
    with_repo(at, || {
        lg::git::flow_transfer_diff_to_feature_branch("feat/old", "feat/new")
    })
    .unwrap();
    assert_eq!(fs::read(at.join("latin")).unwrap(), b"bl\xe5b\xe6r\n");
}

#[test]
fn a_worktree_with_work_only_it_has_is_not_removed() {
    let dir = repo();
    let at = dir.path();
    let elsewhere = tempfile::tempdir().unwrap();
    let linked = elsewhere.path().join("loose");
    git_ok(
        at,
        &["worktree", "add", "--detach", linked.to_str().unwrap()],
    );
    git_ok(at, &["config", "status.showUntrackedFiles", "no"]);
    write(&linked, "draft", "untracked\n");
    assert!(with_repo(at, || lg::git::worktree_remove(&linked, false)).is_err());
    assert_eq!(read(&linked, "draft"), "untracked\n");
    let listed = with_repo(at, lg::git::worktrees).unwrap();
    assert!(listed.iter().any(|tree| tree.has_changes), "{listed:?}");

    commit_all(&linked, "on no branch");
    assert!(with_repo(at, || lg::git::worktree_remove(&linked, true)).is_err());
    assert!(linked.exists());
    git_ok(&linked, &["branch", "kept"]);
    with_repo(at, || lg::git::worktree_remove(&linked, false)).unwrap();
    assert!(!linked.exists());
}

#[test]
fn refusing_to_delete_the_current_branch_leaves_it_checked_out() {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "feat/c"]);
    commit(at, "work", "work\n");
    assert!(with_repo(at, || lg::git::delete_local_branch("feat/c", false)).is_err());
    assert_eq!(
        stdout_of(at, &["branch", "--show-current"]).trim(),
        "feat/c"
    );
}

#[test]
fn a_hunk_of_a_file_renamed_but_not_staged_can_be_staged() {
    use lg::git::hunk::{HunkOp, HunkSide, apply_hunk, shown_hunks};
    let dir = thirty_lines_repo();
    let at = dir.path();
    fs::rename(at.join("notes.txt"), at.join("moved.txt")).unwrap();
    let edited = read(at, "moved.txt")
        .replace("line 2\n", "line two\n")
        .replace("line 28\n", "line twenty-eight\n");
    write(at, "moved.txt", &edited);
    git_ok(at, &["add", "-N", "moved.txt"]);
    let text = with_repo(at, lg::git::all_diffs).unwrap();
    let first = shown_hunks(&text, true)
        .into_iter()
        .find(|hunk| hunk.side == HunkSide::Worktree)
        .unwrap();
    with_repo(at, || apply_hunk(HunkOp::Stage, &first)).unwrap();
    let index = stdout_of(at, &["show", ":moved.txt"]);
    assert!(index.contains("line two\n"), "{index}");
    assert!(index.contains("line 28\n"), "{index}");
    assert_eq!(read(at, "moved.txt"), edited);
}
