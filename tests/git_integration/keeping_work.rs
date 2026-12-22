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

fn finish(at: &Path) -> anyhow::Result<String> {
    with_repo(at, || {
        lg::git::validate_conflict_resolution(lg::git::Followup::default())
    })
}

/// `notes.txt` deleted on main and changed on `other`, mid-merge.
fn deleted_here_and_changed_there() -> TempDir {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, "notes.txt", "changed\n");
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["rm", "notes.txt"]);
    git_ok(at, &["commit", "-m", "delete"]);
    assert!(!git(at, &["merge", "other"]).status.success());
    dir
}

#[test]
fn a_file_only_one_side_deleted_waits_for_a_side_to_be_taken() {
    use lg::git::ConflictSide;
    for (side, kept) in [(ConflictSide::Ours, false), (ConflictSide::Theirs, true)] {
        let dir = deleted_here_and_changed_there();
        let at = dir.path();
        assert!(finish(at).is_err(), "nobody has chosen yet");
        assert!(at.join(".git/MERGE_HEAD").exists());
        with_repo(at, || lg::git::take_conflict_side("notes.txt", side)).unwrap();
        finish(at).unwrap();
        assert!(!at.join(".git/MERGE_HEAD").exists());
        assert_eq!(at.join("notes.txt").exists(), kept);
        assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
    }
}

/// Editing the file or removing it outside lg is an answer too.
#[test]
fn a_file_only_one_side_deleted_can_be_settled_on_disk() {
    let dir = deleted_here_and_changed_there();
    write(dir.path(), "notes.txt", "written by hand\n");
    finish(dir.path()).unwrap();
    assert_eq!(
        stdout_of(dir.path(), &["show", "HEAD:notes.txt"]),
        "written by hand\n"
    );

    let dir = deleted_here_and_changed_there();
    fs::remove_file(dir.path().join("notes.txt")).unwrap();
    finish(dir.path()).unwrap();
    assert_eq!(stdout_of(dir.path(), &["status", "--porcelain"]), "");
}

#[test]
fn a_binary_conflict_waits_for_a_side_to_be_taken() {
    let dir = conflicted(b"ours\0", b"theirs\0");
    let at = dir.path();
    assert!(finish(at).is_err());
    with_repo(at, || {
        lg::git::take_conflict_side("notes.txt", lg::git::ConflictSide::Theirs)
    })
    .unwrap();
    finish(at).unwrap();
    assert_eq!(fs::read(at.join("notes.txt")).unwrap(), b"theirs\0");
}

#[test]
fn taking_a_whole_side_is_refused_where_git_merged_part_of_the_file() {
    let dir = conflicted(b"ours\n", b"theirs\n");
    let at = dir.path();
    let before = read(at, "notes.txt");
    assert!(
        with_repo(at, || {
            lg::git::take_conflict_side("notes.txt", lg::git::ConflictSide::Ours)
        })
        .is_err()
    );
    assert_eq!(read(at, "notes.txt"), before);
}

#[test]
fn finishing_a_conflict_leaves_a_stash_from_something_else_alone() {
    let dir = repo();
    let at = dir.path();
    write(at, "older", "from another day\n");
    git_ok(
        at,
        &["stash", "push", "-u", "-m", "lg: auto-stash before pull"],
    );
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, "notes.txt", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    commit(at, "notes.txt", "ours\n");
    assert!(with_repo(at, || lg::git::cherry_pick_commit("other")).is_err());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    assert!(!at.join("older").exists());
    assert!(stash_list(at).contains("auto-stash before pull"));
}

#[test]
fn finishing_a_conflict_brings_back_what_its_own_pull_stashed() {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, "notes.txt", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    commit(at, "notes.txt", "ours\n");
    git_ok(at, &["branch", "--set-upstream-to", "other"]);
    write(at, "loose", "in progress\n");
    assert!(with_repo(at, lg::git::pull).is_err());
    assert!(!at.join("loose").exists());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    assert_eq!(read(at, "loose"), "in progress\n");
    assert_eq!(read(at, "notes.txt"), "both\n");
    assert_eq!(stash_list(at).trim(), "");
}

/// `.env` ignored here since the last commit, and changed on `other`.
fn env_untracked_here_and_changed_on_other() -> TempDir {
    let dir = repo();
    let at = dir.path();
    commit(at, ".env", "shared\n");
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, ".env", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["rm", "--cached", ".env"]);
    commit(at, ".gitignore", ".env\n");
    write(at, ".env", "mine\n");
    git_ok(at, &["branch", "--set-upstream-to", "other"]);
    dir
}

#[test]
fn an_ignored_file_the_other_side_changed_is_kept() {
    type Op = fn() -> anyhow::Result<String>;
    let ops: [Op; 2] = [lg::git::pull, || lg::git::cherry_pick_commit("other")];
    for op in ops {
        let dir = env_untracked_here_and_changed_on_other();
        assert!(with_repo(dir.path(), op).is_err());
        assert_eq!(read(dir.path(), ".env"), "mine\n");
    }
}

#[test]
fn an_ignored_file_survives_what_follows_a_renamed_folder() {
    let dir = repo();
    let at = dir.path();
    commit(at, "x/a", "a\nb\nc\n");
    git_ok(at, &["checkout", "-b", "other"]);
    commit(at, "x/new", "theirs\n");
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["mv", "x", "y"]);
    git_ok(at, &["commit", "-m", "rename"]);
    commit(at, ".gitignore", "y/new\n");
    write(at, "y/new", "mine\n");
    git_ok(at, &["branch", "--set-upstream-to", "other"]);
    let _ = with_repo(at, lg::git::pull);
    assert_eq!(read(at, "y/new"), "mine\n");
}

/// Origin's main tracks `.env` and has moved on; here it is untracked by a
/// commit nobody has pushed.
fn env_untracked_by_an_unpushed_commit() -> (TempDir, TempDir) {
    let (dir, origin) = repo_with_origin();
    let at = dir.path();
    commit(at, ".env", "shared\n");
    git_ok(at, &["push"]);
    commit(at, "more", "more\n");
    git_ok(at, &["push"]);
    git_ok(at, &["reset", "--hard", "HEAD~1"]);
    git_ok(at, &["rm", "--cached", ".env"]);
    commit(at, ".gitignore", ".env\n");
    write(at, ".env", "mine\n");
    (dir, origin)
}

#[test]
fn a_rebase_onto_a_main_that_tracks_an_ignored_file_keeps_it() {
    type Op = fn() -> anyhow::Result<String>;
    let ops: [Op; 2] = [
        || lg::git::flow_create_feature_branch("main", "feat/d"),
        lg::git::flow_merge_main_into_all_local_branches,
    ];
    for op in ops {
        let (dir, _origin) = env_untracked_by_an_unpushed_commit();
        let _ = with_repo(dir.path(), op);
        assert_eq!(read(dir.path(), ".env"), "mine\n");
    }
}

#[test]
fn work_in_a_worktree_keeps_ignored_files_in_the_main_checkout() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    git_ok(at, &["branch", "feat/e"]);
    git_ok(at, &["branch", "side"]);
    commit(at, ".env", "theirs\n");
    git_ok(at, &["push"]);
    git_ok(at, &["reset", "--hard", "HEAD~1"]);
    write(at, ".git/info/exclude", ".env\n");
    write(at, ".env", "mine\n");
    let elsewhere = tempfile::tempdir().unwrap();
    let linked = elsewhere.path().join("feat");
    git_ok(at, &["worktree", "add", linked.to_str().unwrap(), "feat/e"]);
    with_repo(&linked, || lg::git::flow_merge_main_into_current("feat/e")).unwrap();
    assert_eq!(read(at, ".env"), "mine\n", "main moved in its own checkout");

    git_ok(at, &["checkout", "side"]);
    git_ok(at, &["branch", "-f", "main", "origin/main"]);
    let _ = with_repo(at, || lg::git::worktree_land(&linked, "feat/e"));
    assert_eq!(read(at, ".env"), "mine\n", "main checked out to land on");
}

#[test]
fn the_first_commit_can_be_reverted_and_picked() {
    let dir = repo();
    let at = dir.path();
    let first = stdout_of(at, &["rev-parse", "HEAD"]).trim().to_string();
    with_repo(at, || lg::git::revert_commit(&first)).unwrap();
    assert!(!at.join("notes.txt").exists());
    git_ok(at, &["checkout", "--orphan", "fresh"]);
    commit(at, "own", "own\n");
    with_repo(at, || lg::git::cherry_pick_commit(&first)).unwrap();
    assert_eq!(read(at, "notes.txt"), "one\n");
}

#[test]
fn a_merged_branch_can_be_deleted_when_only_the_remote_has_main() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    git_ok(at, &["checkout", "--no-track", "-b", "feat/f"]);
    git_ok(at, &["branch", "-D", "main"]);
    with_repo(at, || lg::git::delete_local_branch("feat/f", false)).unwrap();
    assert!(!branch_list(at).contains("feat/f"));
}

/// Main changed lines beside the staged ones, so the staged part no longer
/// applies as it was; the commit still has to hold everything staged.
#[test]
fn a_commit_on_a_deploy_branch_holds_everything_that_was_staged() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    git_ok(at, &["checkout", "-b", "develop"]);
    git_ok(at, &["push", "-u", "origin", "develop"]);
    git_ok(at, &["checkout", "main"]);
    let base = read(at, "notes.txt");
    commit(at, "notes.txt", &base.replace("line 8\n", "line eight\n"));
    git_ok(at, &["push"]);
    git_ok(at, &["checkout", "develop"]);
    write(at, "notes.txt", base.replace("line 10\n", "line ten\n"));
    write(at, "newfile", "new\n");
    git_ok(at, &["add", "-A"]);
    with_repo(at, || lg::git::commit("both files")).unwrap();
    assert!(stdout_of(at, &["show", "HEAD:notes.txt"]).contains("line ten"));
    assert_eq!(stdout_of(at, &["show", "HEAD:newfile"]), "new\n");
    assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
}

#[test]
fn a_commit_can_be_made_on_a_detached_head() {
    let dir = repo();
    let at = dir.path();
    git_ok(at, &["checkout", "--detach"]);
    write(at, "notes.txt", "two\n");
    git_ok(at, &["add", "-A"]);
    with_repo(at, || lg::git::commit("detached")).unwrap();
    assert_eq!(stdout_of(at, &["show", "HEAD:notes.txt"]), "two\n");
}

#[test]
fn a_discard_refused_over_an_ignored_file_discards_nothing() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    commit(at, ".env", "theirs\n");
    git_ok(at, &["push"]);
    git_ok(at, &["reset", "--hard", "HEAD~1"]);
    write(at, ".git/info/exclude", ".env\n");
    write(at, ".env", "mine\n");
    write(at, "loose", "untracked\n");
    let discard = || with_repo(at, || lg::git::flow_discard_checkout_from_remote("main"));
    assert!(discard().is_err());
    assert_eq!(read(at, ".env"), "mine\n");
    assert_eq!(read(at, "loose"), "untracked\n");
    fs::remove_file(at.join(".env")).unwrap();
    discard().unwrap();
    assert!(!at.join("loose").exists());
}

#[test]
fn a_discard_keeps_a_folder_with_an_ignored_file_where_a_file_would_go() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    commit(at, "a", "a file\n");
    git_ok(at, &["push"]);
    git_ok(at, &["reset", "--hard", "HEAD~1"]);
    write(at, ".git/info/exclude", "secret\n");
    write(at, "a/secret", "mine\n");
    let done = with_repo(at, || lg::git::flow_discard_checkout_from_remote("main"));
    assert_eq!(read(at, "a/secret"), "mine\n");
    assert!(done.is_err());
}

#[test]
fn an_untracked_file_does_not_stop_a_flow_with_nothing_to_pull() {
    let (dir, _origin) = repo_with_origin();
    let at = dir.path();
    commit(at, ".env", "shared\n");
    git_ok(at, &["push"]);
    git_ok(at, &["rm", "--cached", ".env"]);
    commit(at, ".gitignore", ".env\n");
    write(at, ".env", "mine\n");
    with_repo(at, lg::git::flow_merge_main_into_all_local_branches).unwrap();
    with_repo(at, || lg::git::flow_create_feature_branch("main", "feat/g")).unwrap();
    assert_eq!(read(at, ".env"), "mine\n");
}

/// `topic` with two commits that both conflict with main.
fn two_conflicting_commits() -> TempDir {
    let dir = repo();
    let at = dir.path();
    commit(at, "other.txt", "one\n");
    git_ok(at, &["checkout", "-b", "topic"]);
    commit(at, "notes.txt", "topic\n");
    commit(at, "other.txt", "topic\n");
    git_ok(at, &["checkout", "main"]);
    commit(at, "notes.txt", "main\n");
    commit(at, "other.txt", "main\n");
    git_ok(at, &["checkout", "topic"]);
    dir
}

/// Git opens an editor on the message of every commit it goes on with, and
/// nobody can see one behind lg.
#[test]
fn a_rebase_conflict_is_finished_without_an_editor() {
    let dir = two_conflicting_commits();
    let at = dir.path();
    git_ok(at, &["config", "core.editor", "false"]);
    assert!(!git(at, &["rebase", "main"]).status.success());
    write(at, "notes.txt", "both\n");
    assert!(finish(at).is_err(), "stops on the second commit");
    write(at, "other.txt", "both\n");
    finish(at).unwrap();
    assert_eq!(head_branch(at), "topic");
    assert_eq!(stdout_of(at, &["show", "HEAD:other.txt"]), "both\n");
}

/// A merge of `other` into `main` that conflicts after stashing `loose`.
fn stopped_after_stashing() -> TempDir {
    let dir = two_conflicting_commits();
    let at = dir.path();
    // A rebase that is over leaves REBASE_HEAD behind.
    assert!(!git(at, &["rebase", "main"]).status.success());
    git_ok(at, &["rebase", "--abort"]);
    fs::write(
        at.join(".git/REBASE_HEAD"),
        stdout_of(at, &["rev-parse", "topic"]),
    )
    .unwrap();
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["branch", "--set-upstream-to", "topic"]);
    write(at, "loose", "in progress\n");
    assert!(with_repo(at, lg::git::pull).is_err());
    assert!(!at.join("loose").exists());
    dir
}

#[test]
fn a_stash_waits_for_its_own_conflict_and_not_a_later_one() {
    for through_lg in [true, false] {
        let dir = stopped_after_stashing();
        let at = dir.path();
        if through_lg {
            with_repo(at, lg::git::abort_in_progress_operation).unwrap();
        } else {
            git_ok(at, &["merge", "--abort"]);
        }
        git_ok(at, &["checkout", "topic"]);
        assert!(!git(at, &["merge", "main"]).status.success());
        write(at, "notes.txt", "both\n");
        write(at, "other.txt", "both\n");
        finish(at).unwrap();
        assert!(!at.join("loose").exists());
        assert!(!stash_list(at).is_empty());
    }
}

#[test]
fn a_stash_is_not_put_back_on_a_branch_it_was_not_made_on() {
    let dir = stopped_after_stashing();
    let at = dir.path();
    git_ok(at, &["reset", "--hard"]);
    git_ok(at, &["checkout", "topic"]);
    finish(at).unwrap();
    assert!(!at.join("loose").exists());
    assert!(!stash_list(at).is_empty());
}

#[test]
fn a_file_both_sides_renamed_and_changed_is_not_settled_with_markers_in_it() {
    let body = |line: &str| format!("a\nb\nc\nd\n{line}\ne\nf\ng\nh\n");
    let dir = repo();
    let at = dir.path();
    commit(at, "old", &body("base"));
    git_ok(at, &["checkout", "-b", "other"]);
    git_ok(at, &["mv", "old", "theirs"]);
    commit(at, "theirs", &body("their line"));
    git_ok(at, &["checkout", "main"]);
    git_ok(at, &["mv", "old", "ours"]);
    commit(at, "ours", &body("our line"));
    assert!(!git(at, &["merge", "other"]).status.success());
    for path in ["ours", "theirs"] {
        assert!(read(at, path).contains("<<<<<<<"), "{}", read(at, path));
        let _ = with_repo(at, || {
            lg::git::take_conflict_side(path, lg::git::ConflictSide::Ours)
        });
    }
    let head = stdout_of(at, &["rev-parse", "HEAD"]);
    if finish(at).is_ok() {
        let committed = git(at, &["show", "HEAD:ours"]).stdout;
        assert!(!String::from_utf8_lossy(&committed).contains("<<<<<<<"));
    } else {
        assert_eq!(stdout_of(at, &["rev-parse", "HEAD"]), head);
    }
    write(at, "ours", body("both"));
    let _ = fs::remove_file(at.join("theirs"));
    finish(at).unwrap();
    assert_eq!(stdout_of(at, &["show", "HEAD:ours"]), body("both"));
}

#[test]
fn a_file_git_is_told_not_to_merge_waits_for_a_side_to_be_taken() {
    let dir = conflicted(b"ours\n", b"theirs\n");
    let at = dir.path();
    git_ok(at, &["merge", "--abort"]);
    commit(at, ".gitattributes", "notes.txt -merge\n");
    assert!(!git(at, &["merge", "other"]).status.success());
    assert!(finish(at).is_err());
    with_repo(at, || {
        lg::git::take_conflict_side("notes.txt", lg::git::ConflictSide::Theirs)
    })
    .unwrap();
    finish(at).unwrap();
    assert_eq!(read(at, "notes.txt"), "theirs\n");
}

#[test]
fn a_submodule_both_sides_moved_waits_for_a_side_to_be_taken() {
    use lg::git::ConflictSide;
    for side in [ConflictSide::Ours, ConflictSide::Theirs] {
        let library = repo();
        let lib = library.path();
        let dir = repo();
        let at = dir.path();
        git_ok(
            at,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                lib.to_str().unwrap(),
                "sub",
            ],
        );
        commit_all(at, "sub");
        let sub = at.join("sub");
        let start = stdout_of(&sub, &["rev-parse", "HEAD"]);
        let moved_to = |branch: &str| {
            git_ok(at, &["checkout", "-B", branch]);
            git_ok(&sub, &["checkout", "-b", branch, start.trim()]);
            commit_all_with(&sub, branch);
            commit_all(at, branch);
            stdout_of(&sub, &["rev-parse", "HEAD"])
        };
        let ours = moved_to("mine");
        git_ok(at, &["checkout", "main"]);
        let theirs = moved_to("yours");
        git_ok(at, &["checkout", "mine"]);
        git_ok(&sub, &["checkout", "mine"]);
        assert!(!git(at, &["merge", "yours"]).status.success());

        assert!(finish(at).is_err());
        with_repo(at, || lg::git::take_conflict_side("sub", side)).unwrap();
        finish(at).unwrap();
        let want = if side == ConflictSide::Ours {
            ours
        } else {
            theirs
        };
        assert_eq!(stdout_of(at, &["rev-parse", "HEAD:sub"]), want);
        assert_eq!(stdout_of(&sub, &["rev-parse", "HEAD"]), want);
    }
}

fn commit_all_with(dir: &Path, name: &str) {
    write(dir, name, name);
    commit_all(dir, name);
}

/// Git takes a line that starts with # for a comment when it goes on after a
/// conflict, and an issue number is a common way to start a subject.
#[test]
fn a_subject_that_starts_with_a_hash_survives_a_conflict() {
    for op in ["rebase", "cherry-pick"] {
        let dir = repo();
        let at = dir.path();
        git_ok(at, &["checkout", "-b", "topic"]);
        write(at, "notes.txt", "topic\n");
        git_ok(at, &["commit", "-am", "#12 fix\n\nbody"]);
        commit(at, "later", "later\n");
        git_ok(at, &["checkout", "main"]);
        commit(at, "notes.txt", "main\n");
        if op == "rebase" {
            git_ok(at, &["checkout", "topic"]);
            assert!(!git(at, &["rebase", "main"]).status.success());
        } else {
            assert!(
                !git(at, &["cherry-pick", "topic~1", "topic"])
                    .status
                    .success()
            );
        }
        write(at, "notes.txt", "both\n");
        finish(at).unwrap();
        assert_eq!(
            stdout_of(at, &["log", "--format=%s", "-3"]),
            "later\n#12 fix\nnotes.txt\n",
            "{op}"
        );
        assert_eq!(
            stdout_of(at, &["log", "-1", "--format=%b", "HEAD~1"]).trim(),
            "body"
        );
        assert_eq!(stdout_of(at, &["show", "HEAD:notes.txt"]), "both\n");
        assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
    }
}

#[test]
fn a_submodule_only_one_side_deleted_waits_for_a_side_to_be_taken() {
    use lg::git::ConflictSide;
    for deleted_here in [true, false] {
        for side in [ConflictSide::Ours, ConflictSide::Theirs] {
            let library = repo();
            let dir = repo();
            let at = dir.path();
            let url = library.path().to_str().unwrap();
            git_ok(
                at,
                &[
                    "-c",
                    "protocol.file.allow=always",
                    "submodule",
                    "add",
                    url,
                    "sub",
                ],
            );
            commit_all(at, "sub");
            let sub = at.join("sub");
            git_ok(at, &["checkout", "-b", "moved"]);
            commit_all_with(&sub, "news");
            commit_all(at, "moved");
            git_ok(at, &["checkout", "-b", "deleted", "main"]);
            git_ok(at, &["submodule", "update"]);
            git_ok(at, &["rm", "sub"]);
            git_ok(at, &["commit", "-m", "deleted"]);
            let (here, there) = if deleted_here {
                ("deleted", "moved")
            } else {
                ("moved", "deleted")
            };
            git_ok(at, &["checkout", here]);
            if !deleted_here {
                git_ok(at, &["submodule", "update"]);
            }
            assert!(!git(at, &["merge", there]).status.success());

            let waiting = finish(at).unwrap_err().to_string();
            assert!(
                waiting.contains("sub") && waiting.contains("press 1"),
                "{waiting}"
            );
            with_repo(at, || lg::git::take_conflict_side("sub", side)).unwrap();
            finish(at).unwrap();
            let kept = deleted_here == (side == ConflictSide::Theirs);
            let tracked = stdout_of(at, &["ls-tree", "--name-only", "HEAD"]);
            assert_eq!(tracked.lines().any(|name| name == "sub"), kept);
        }
    }
}

#[test]
fn a_deleted_file_about_conflicts_can_be_settled_either_way() {
    use lg::git::ConflictSide;
    let about = "How a conflict looks:\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> other\n";
    for (side, kept) in [(ConflictSide::Ours, false), (ConflictSide::Theirs, true)] {
        let dir = repo();
        let at = dir.path();
        git_ok(at, &["checkout", "-b", "other"]);
        commit(at, "notes.txt", about);
        git_ok(at, &["checkout", "main"]);
        git_ok(at, &["rm", "notes.txt"]);
        git_ok(at, &["commit", "-m", "delete"]);
        assert!(!git(at, &["merge", "other"]).status.success());
        assert!(finish(at).is_err());
        with_repo(at, || lg::git::take_conflict_side("notes.txt", side)).unwrap();
        finish(at).unwrap();
        assert_eq!(at.join("notes.txt").exists(), kept);
    }
}

/// Main and `topic`, whose last commit is "#12 fix", in conflict.
fn hash_subject_in_conflict() -> TempDir {
    let dir = repo();
    let at = dir.path();
    commit(at, "other.txt", "one\n");
    git_ok(at, &["checkout", "-b", "topic"]);
    write(at, "notes.txt", "topic\n");
    git_ok(at, &["commit", "-am", "#12 fix"]);
    git_ok(at, &["checkout", "main"]);
    commit(at, "notes.txt", "main\n");
    dir
}

#[test]
fn a_rebase_that_cannot_go_on_yet_makes_one_commit_of_the_step() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    git_ok(at, &["checkout", "topic"]);
    assert!(!git(at, &["rebase", "main"]).status.success());
    write(at, "notes.txt", "both\n");
    write(at, "other.txt", "edited as well\n");
    assert!(finish(at).is_err(), "an edit is not staged");
    git_ok(at, &["add", "other.txt"]);
    finish(at).unwrap();
    assert_eq!(
        stdout_of(at, &["log", "--format=%s", "main..HEAD"]),
        "#12 fix\n"
    );
    assert_eq!(read(at, "other.txt"), "edited as well\n");
    assert_eq!(stdout_of(at, &["status", "--porcelain"]), "");
}

#[cfg(unix)]
#[test]
fn a_cherry_pick_asks_the_pre_commit_hook_whatever_its_subject() {
    use std::os::unix::fs::PermissionsExt;
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    let hook = at.join(".git/hooks/pre-commit");
    write(at, ".git/hooks/pre-commit", "#!/bin/sh\nexit 1\n");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!git(at, &["cherry-pick", "topic"]).status.success());
    write(at, "notes.txt", "both\n");
    let head = stdout_of(at, &["rev-parse", "HEAD"]);
    assert!(finish(at).is_err());
    assert_eq!(stdout_of(at, &["rev-parse", "HEAD"]), head);

    fs::remove_file(hook).unwrap();
    finish(at).unwrap();
    assert_eq!(stdout_of(at, &["log", "-1", "--format=%s"]), "#12 fix\n");
}

#[test]
fn a_hash_subject_survives_a_configured_message_cleanup() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    git_ok(at, &["config", "commit.cleanup", "strip"]);
    assert!(!git(at, &["cherry-pick", "topic"]).status.success());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    assert_eq!(stdout_of(at, &["log", "-1", "--format=%s"]), "#12 fix\n");
}

fn rebase_with_step(at: &Path, step: &str) -> bool {
    let editor = format!("sed -i.bak '1s/^pick/{step}/'");
    let sequence = format!("sequence.editor={editor}");
    git(at, &["-c", &sequence, "rebase", "-i", "main"])
        .status
        .success()
}

#[test]
fn a_hash_subject_survives_a_conflict_on_a_reword_or_edit_step() {
    for step in ["reword", "edit"] {
        let dir = hash_subject_in_conflict();
        let at = dir.path();
        git_ok(at, &["checkout", "topic"]);
        assert!(!rebase_with_step(at, step));
        write(at, "notes.txt", "both\n");
        finish(at).unwrap();
        assert_eq!(
            stdout_of(at, &["log", "--format=%s", "main..HEAD"]),
            "#12 fix\n",
            "{step}"
        );
        assert_eq!(head_branch(at), "topic");
    }
}

#[test]
fn what_is_staged_at_an_edit_step_goes_into_the_commit_being_edited() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    git_ok(at, &["checkout", "-B", "topic", "main"]);
    write(at, "new", "new\n");
    git_ok(at, &["add", "-A"]);
    git_ok(at, &["commit", "-m", "#13 new"]);
    rebase_with_step(at, "edit");
    write(at, "new", "edited\n");
    git_ok(at, &["add", "-A"]);
    finish(at).unwrap();
    assert_eq!(
        stdout_of(at, &["log", "--format=%s", "main..HEAD"]),
        "#13 new\n"
    );
    assert_eq!(stdout_of(at, &["show", "HEAD:new"]), "edited\n");
}

#[cfg(unix)]
fn hook(at: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let file = format!(".git/hooks/{name}");
    write(at, &file, format!("#!/bin/sh\n{script}\n"));
    fs::set_permissions(at.join(file), fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_cherry_pick_whose_hook_stages_a_file_is_reported_as_done() {
    let dir = conflicted(b"ours\n", b"theirs\n");
    let at = dir.path();
    git_ok(at, &["merge", "--abort"]);
    hook(at, "pre-commit", "echo made > made && git add made");
    assert!(!git(at, &["cherry-pick", "main..other"]).status.success());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    assert_eq!(stdout_of(at, &["log", "-1", "--format=%s"]), "theirs\n");
    assert_eq!(stdout_of(at, &["show", "HEAD:made"]), "made\n");
}

#[cfg(unix)]
#[test]
fn what_a_message_hook_adds_stays_out_of_a_hash_subject() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    hook(at, "commit-msg", "echo 'Change-Id: 1' >> \"$1\"");
    assert!(!git(at, &["cherry-pick", "topic"]).status.success());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    assert_eq!(stdout_of(at, &["log", "-1", "--format=%s"]), "#12 fix\n");
    assert_eq!(
        stdout_of(at, &["log", "-1", "--format=%b"]).trim(),
        "Change-Id: 1"
    );
}

#[test]
fn a_hash_subject_keeps_the_note_of_where_it_was_picked_from() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    assert!(!git(at, &["cherry-pick", "-x", "topic"]).status.success());
    write(at, "notes.txt", "both\n");
    finish(at).unwrap();
    let message = stdout_of(at, &["log", "-1", "--format=%B"]);
    let picked = stdout_of(at, &["rev-parse", "topic"]);
    assert!(message.starts_with("#12 fix\n\n"), "{message}");
    assert!(message.contains(picked.trim()), "{message}");
    assert!(!message.contains("Conflicts"), "{message}");
}

#[cfg(unix)]
#[test]
fn a_refused_cherry_pick_can_be_finished_by_hand_or_by_trying_again() {
    let message =
        "#12 fix\n\n# Conflicts:\nare what this is about\n\n# Conflicts:\n#\tmine\nthe end";
    for by_hand in [true, false] {
        let dir = hash_subject_in_conflict();
        let at = dir.path();
        git_ok(at, &["checkout", "topic"]);
        git_ok(
            at,
            &["commit", "--amend", "--cleanup=verbatim", "-m", message],
        );
        git_ok(at, &["checkout", "main"]);
        hook(at, "pre-commit", "exit 1");
        assert!(!git(at, &["cherry-pick", "topic"]).status.success());
        write(at, "notes.txt", "both\n");
        assert!(finish(at).is_err());
        fs::remove_file(at.join(".git/hooks/pre-commit")).unwrap();
        if by_hand {
            git_ok(at, &["commit", "--no-edit"]);
        } else {
            finish(at).unwrap();
        }
        let done = stdout_of(at, &["log", "-1", "--format=%B"]);
        assert!(done.starts_with(message), "{done:?}");
        assert!(!done.contains('\u{1}'), "{done:?}");
        assert!(by_hand || done.trim_end() == message, "{done:?}");
    }
}

#[test]
fn a_hash_subject_is_kept_alone_whatever_comments_are_configured_as() {
    for config in [
        ["core.commentChar", ";"],
        ["core.commentString", "//"],
        ["commit.cleanup", "scissors"],
    ] {
        let dir = hash_subject_in_conflict();
        let at = dir.path();
        git_ok(at, &["config", config[0], config[1]]);
        assert!(!git(at, &["cherry-pick", "-x", "topic"]).status.success());
        write(at, "notes.txt", "both\n");
        finish(at).unwrap();
        let picked = stdout_of(at, &["rev-parse", "topic"]);
        assert_eq!(
            stdout_of(at, &["log", "-1", "--format=%B"]).trim_end(),
            format!("#12 fix\n\n(cherry picked from commit {})", picked.trim()),
            "{config:?}"
        );
    }
}

#[test]
fn a_range_with_a_commit_left_to_pick_is_not_reported_as_done() {
    let dir = hash_subject_in_conflict();
    let at = dir.path();
    git_ok(at, &["checkout", "topic"]);
    commit(at, "other.txt", "picked last\n");
    git_ok(at, &["checkout", "main"]);
    assert!(!git(at, &["cherry-pick", "main..topic"]).status.success());
    write(at, "notes.txt", "both\n");
    git_ok(at, &["add", "notes.txt"]);
    write(at, "other.txt", "edited here\n");
    assert!(finish(at).is_err());
    if read(at, "other.txt") == "edited here\n" {
        assert!(finish(at).is_err(), "the last commit is still to come");
        assert_eq!(read(at, "other.txt"), "edited here\n");
    }
}
