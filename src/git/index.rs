//! The index and the working tree: staging, discarding, committing.

use anyhow::{Context, Result};
use std::path::{Component, Path};

use super::{flow, repo_root, run};

pub fn stage(path: &str) -> Result<()> {
    run(&["--literal-pathspecs", "add", "--", path]).map(|_| ())
}

pub fn unstage(path: &str) -> Result<()> {
    // Omitting the revision also resets an unborn branch to the empty tree.
    run(&["--literal-pathspecs", "reset", "-q", "--", path]).map(|_| ())
}

pub fn stage_all() -> Result<()> {
    run(&["add", "-A"]).map(|_| ())
}

pub fn unstage_all() -> Result<()> {
    // Omitting the revision also resets an unborn branch to the empty tree.
    run(&["--literal-pathspecs", "reset", "-q", "--"]).map(|_| ())
}

fn ensure_safe_relative_path(path: &str) -> Result<&Path> {
    let rel = Path::new(path);
    if !rel.components().any(|c| matches!(c, Component::Normal(_)))
        || path.trim().is_empty()
        || rel.is_absolute()
        || rel
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
    {
        anyhow::bail!("refusing unsafe path: {path}");
    }
    Ok(rel)
}

fn restore_path_missing_from_head(err: &anyhow::Error) -> bool {
    let msg = err.to_string();
    msg.contains("did not match any file(s) known to git")
        || msg.contains("could not resolve HEAD")
        || msg.contains("could not resolve 'HEAD'")
        || msg.contains("unable to resolve HEAD")
        || msg.contains("Failed to resolve 'HEAD'")
}

pub fn rollback_worktree_path(path: &str) -> Result<()> {
    ensure_safe_relative_path(path)?;

    let restore_result = run(&[
        "--literal-pathspecs",
        "restore",
        "--staged",
        "--worktree",
        "--",
        path,
    ]);
    if let Err(err) = &restore_result {
        if restore_path_missing_from_head(err) {
            unstage(path)?;
        } else {
            return Err(anyhow::anyhow!("restore {path} failed: {err}"));
        }
    }

    run(&["--literal-pathspecs", "clean", "-fd", "--", path]).map(|_| ())
}

pub fn delete_worktree_path(path: &str, is_dir: bool) -> Result<()> {
    let rel = ensure_safe_relative_path(path)?;

    let root = repo_root()?;
    let root = Path::new(&root).canonicalize()?;
    let target = root.join(rel);
    // A directory shown in the list may have become a symlink since refresh.
    // Leave the last component alone so deleting a symlink removes the link.
    let parent = target.parent().context("missing parent directory")?;
    if parent.canonicalize()? != parent {
        anyhow::bail!("refusing to delete through a symlink: {path}");
    }
    if is_dir {
        std::fs::remove_dir_all(&target)
            .with_context(|| format!("delete directory {}", target.display()))?;
    } else {
        std::fs::remove_file(&target)
            .with_context(|| format!("delete file {}", target.display()))?;
    }
    Ok(())
}

pub fn commit(msg: &str) -> Result<String> {
    if msg.trim().is_empty() {
        anyhow::bail!("commit message must not be empty");
    }
    let release_update = flow::update_release_branch_from_main_before_commit()?;
    let out = run(&["commit", "-m", msg])?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if let Some(update) = release_update {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&update);
    }
    Ok(text)
}
