//! Releasing the current branch to an environment.

use anyhow::{Context, Result};

use super::super::{head_branch, run};
use super::*;

pub fn flow_release_current(current_branch: &str, target_branch: &str) -> Result<String> {
    flow_release_current_with_progress(current_branch, target_branch, &mut || {})
}

pub fn flow_release_current_with_progress(
    current_branch: &str,
    target_branch: &str,
    progress: &mut impl FnMut(),
) -> Result<String> {
    if crate::preferences::configured_category("branches") {
        let config = crate::preferences::load().config.branches;
        let env = config
            .environments
            .iter()
            .find(|e| e.branch == target_branch)
            .context("target is not a configured environment")?;
        let preview = super::super::environments::preview_promotion(current_branch, &env.id)?;
        return super::super::environments::promote(&preview);
    }
    ensure_no_conflict_in_progress()?;
    ensure_feature_branch(current_branch)?;
    progress();
    let stashed = AutoStash::take(AUTO_STASH_RELEASE)?;
    progress();
    let safety_ref = create_safety_ref("release-current")?;
    if let Err(err) = release_current_branch(current_branch, target_branch, progress) {
        return Err(restore_auto_stash_after_failure(
            err,
            &stashed,
            AUTO_STASH_RELEASE,
            current_branch,
        ));
    }
    progress();
    stashed.pop()?;
    delete_safety_ref(&safety_ref)?;
    Ok(format!(
        "released {current_branch} to {target_branch} -> {}",
        release_environment(target_branch)
    ))
}

/// Refuse to reset the deploy branch over commits only this checkout has.
///
/// A release starts the deploy branch from its remote, which is the right
/// starting point — and silent data loss when the local branch is ahead. That
/// is what a resolved-but-unpushed release conflict looks like: the merge
/// commit is sitting on the deploy branch, and resetting to the remote drops it
/// and walks straight back into the conflict it resolved.
fn ensure_target_matches_remote(target_branch: &str) -> Result<()> {
    let configured_remote = crate::preferences::remote();
    let remote_ref = format!("{configured_remote}/{target_branch}");
    if !ref_exists(target_branch) || !ref_exists(&remote_ref) {
        return Ok(());
    }
    let ahead = commits_missing_from(&remote_ref, target_branch)?;
    if ahead == 0 {
        return Ok(());
    }
    let plural = if ahead == 1 { "commit" } else { "commits" };
    // The remedy has to work from a cold start: the followup a conflict left
    // behind lives only as long as lg does, so this says what to do with git
    // rather than which key would have continued the flow.
    anyhow::bail!(
        "{target_branch} has {ahead} {plural} that {remote_ref} does not, and releasing resets it to the remote — that would lose them.\nPush {target_branch} to keep them (they are most likely a resolved merge from a release that stopped), then release again."
    )
}

/// What the deploy branch is called as an environment: the environment fed
/// by that branch, or the branch's own name.
fn release_environment(target_branch: &str) -> String {
    let loaded = crate::preferences::load();
    if loaded.sources.contains_key("branches")
        && let Some(env) = loaded
            .config
            .branches
            .environments
            .iter()
            .find(|e| e.branch == target_branch)
    {
        return env.id.clone();
    }
    target_branch.into()
}

fn release_current_branch(
    current_branch: &str,
    target_branch: &str,
    progress: &mut impl FnMut(),
) -> Result<()> {
    let configured_remote = crate::preferences::remote();
    progress();
    run(&["push", configured_remote.as_str(), current_branch])?;
    if target_branch != current_branch {
        progress();
        run(&["fetch"])?;
        progress();
        ensure_target_matches_remote(target_branch)?;
        run(&[
            "branch",
            "-f",
            target_branch,
            &format!("{configured_remote}/{target_branch}"),
        ])?;
        run(&[
            "branch",
            "--set-upstream-to",
            &format!("{configured_remote}/{target_branch}"),
            target_branch,
        ])?;
    } else {
        progress();
        run(&["fetch"])?;
        progress();
        crate::git::overwrite::refuse_rebasing_onto("@{u}")?;
        run(&["pull", "--rebase"])?;
    }
    progress();
    run(&["checkout", "--no-overwrite-ignore", target_branch])?;
    progress();
    merge_remote_main_into_current_release_branch(target_branch)?;
    progress();
    crate::git::overwrite::merge(&[], &format!("{configured_remote}/{current_branch}"))?;
    progress();
    run(&[
        "push",
        configured_remote.as_str(),
        &format!("HEAD:refs/heads/{target_branch}"),
    ])?;
    progress();
    run(&["checkout", "--no-overwrite-ignore", current_branch])?;
    Ok(())
}

pub(crate) fn update_release_branch_from_main_before_commit() -> Result<Option<String>> {
    let Ok(current_branch) = head_branch() else {
        return Ok(None);
    };
    if !is_release_branch(&current_branch) {
        return Ok(None);
    }
    // The commit about to be made is the one that finishes the merge.
    if merge_or_rebase_in_progress() {
        return Ok(None);
    }

    let stashed = AutoStash::take("lg: auto-stash before updating release branch from main")?;
    let update = merge_remote_main_into_current_release_branch(&current_branch);
    match update {
        Ok(message) => {
            stashed.pop()?;
            Ok(message)
        }
        Err(err) => {
            if !git_path_exists("MERGE_HEAD").unwrap_or(false) {
                restore_stash_after_failed_checkout(&stashed)?;
            } else {
                stashed.leave_for_conflict();
            }
            Err(err)
        }
    }
}

fn merge_remote_main_into_current_release_branch(branch: &str) -> Result<Option<String>> {
    let configured_base = crate::preferences::base_branch();
    let configured_remote = crate::preferences::remote();
    ensure_release_branch(branch)?;
    run(&["fetch"])?;
    let remote_main = format!("{configured_remote}/{configured_base}");
    if !ref_exists(&remote_main) {
        anyhow::bail!("cannot update {branch}: missing {remote_main}");
    }
    let out = run(&["rev-list", "--count", &remote_main, "--not", "HEAD"])?;
    let count = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u32>()
        .context("parsing release branch behind-main count")?;
    if count == 0 {
        return Ok(None);
    }

    let out = crate::git::overwrite::merge(&[], &remote_main)?;
    Ok(Some(
        out.lines()
            .rfind(|line| !line.trim().is_empty())
            .unwrap_or("updated release branch from origin/main")
            .to_string(),
    ))
}
