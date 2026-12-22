//! The prompt each task sends.

use crate::settings::RepoSettings;

use super::diff::{diff_excerpt, summarize_diff};

pub fn build_commit_prompt(diff: &str, settings: &RepoSettings) -> String {
    format!(
        "{}{}\n\nDiff excerpt:\n{}\n",
        crate::settings::commit_prompt_prefix(settings),
        summarize_diff(diff),
        diff_excerpt(diff)
    )
}

/// The opening of the chat beside a pull request's review conversations: the
/// author goes through them with Claude one at a time, and the two settle on
/// what to do about each before it is answered and resolved.
pub fn build_threads_chat_prompt(
    number: u64,
    title: &str,
    first: &str,
    settings: &RepoSettings,
) -> String {
    format!(
        "You are helping the author of pull request #{number} \"{title}\", checked out here, go\n\
         through the review conversations reviewers left on it. They hand you one conversation at a\n\
         time: where it is, the diff it was left on, and every comment in it.\n\
         For each one, read the code it points at as it is now, and what around it you need. Say in\n\
         a few lines whether the reviewer's point holds, holds in part, or does not, and why. If it\n\
         holds, propose the fix; if not, what to answer instead. Then talk it through until you\n\
         agree on a solution. Change nothing until they say so; keep any change minimal, match the\n\
         surrounding style, and never commit or otherwise change git state. Once you agree, offer a\n\
         short reply to post on the conversation, written to the reviewer.\n\n\
         {}\n\n\
         {first}",
        crate::settings::language_instruction(settings)
    )
}

/// The next conversation handed to a chat already going.
pub fn build_threads_chat_next(thread: &str) -> String {
    format!(
        "Next conversation. Read the code it is on and say whether the point holds.\n\n{thread}"
    )
}

pub fn build_conflict_hunk_prompt(
    path: &str,
    hunk: &crate::git::ConflictHunk,
    sides: &crate::git::ConflictSides,
    before: &str,
    after: &str,
) -> String {
    let mut prompt = format!(
        "Resolve one git merge conflict in {path}.\n\n\
         Output only the merged lines that replace the conflicted region.\n\
         Rules:\n\
         - No explanation, no commentary, no code fences, no conflict markers.\n\
         - Keep the file's language, indentation, and surrounding style.\n\
         - When the two sides change different things, keep both.\n\
         - When they change the same thing, keep the version that subsumes the other; \
         do not merge them into something neither side wrote.\n\
         - Do not invent code, imports, or text that appears on neither side.\n\
         - Do not touch anything outside the conflicted region.\n\
         - When both sides replaced the same single value — a version, an image tag, \
         a hash, a timestamp, a generated number — keep the value from the side whose \
         commit is newer. The commits are listed below.\n\
         - If the two sides make incompatible decisions, or resolving this needs \
         knowledge that is not shown, reply with exactly: {GIVE_UP_PHRASE}\n"
    );
    if sides.ours.is_some() || sides.theirs.is_some() {
        prompt.push_str("\nWhere each side comes from (last commit touching this file):\n");
        if let Some(commit) = &sides.ours {
            prompt.push_str(&format!("- our side: {}\n", commit.describe()));
        }
        if let Some(commit) = &sides.theirs {
            prompt.push_str(&format!("- their side: {}\n", commit.describe()));
        }
    }
    if !before.trim().is_empty() {
        prompt.push_str(&format!("\nLines before the conflict:\n{before}"));
        if !before.ends_with('\n') {
            prompt.push('\n');
        }
    }
    prompt.push_str(&format!(
        "\nOur side ({}):\n{}",
        label_or(&hunk.ours_label, "ours"),
        hunk.ours
    ));
    if let Some(base) = &hunk.base {
        prompt.push_str(&format!("\nCommon ancestor:\n{base}"));
    }
    prompt.push_str(&format!(
        "\nTheir side ({}):\n{}",
        label_or(&hunk.theirs_label, "theirs"),
        hunk.theirs
    ));
    if !after.trim().is_empty() {
        prompt.push_str(&format!("\nLines after the conflict:\n{after}"));
        if !after.ends_with('\n') {
            prompt.push('\n');
        }
    }
    prompt.push_str("\nMerged lines:\n");
    prompt
}

/// What the model says when it will not answer, and what the resolver reads as
/// a request to hand the conflict on.
pub const GIVE_UP_PHRASE: &str = "CANNOT RESOLVE";

fn label_or<'a>(label: &'a str, fallback: &'a str) -> &'a str {
    let label = label.trim();
    if label.is_empty() { fallback } else { label }
}

pub fn build_conventions_prompt(history: &str) -> String {
    let history: String = history.chars().take(8_000).collect();
    format!(
        "Read these recent commit messages from one repository and report the \
         conventions most of them follow.\n\n\
         Judge by what the majority of the messages do, not by one outlier.\n\
         For the shape, describe the subject line's format only \u{2014} prefix or tag \
         convention (for example Conventional Commits or a ticket key) or the absence \
         of one, capitalisation and trailing punctuation, and grammatical mood \
         (imperative or past tense). Leave bodies out: the messages written from it \
         are one line. Do not describe the topics the commits are about.\n\n\
         Answer with exactly four lines and nothing else:\n\
         language: <the English name of the natural language the prose is written in>\n\
         shape: <one sentence, at most 25 words, describing the format most messages use>\n\
         shape: <the same for the next most common variant, or a stricter reading of the first>\n\
         shape: <one more plausible reading of the format>\n\n\
         Order the shape lines from most to least representative. Make them differ from \
         each other; do not repeat one wording three times.\n\n\
         Commit messages:\n\n{history}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_sides() -> crate::git::ConflictSides {
        crate::git::ConflictSides {
            ours: None,
            theirs: None,
        }
    }

    /// Two CI commits that each bumped the same image tag is the commonest
    /// conflict there is, and the text alone cannot say which tag to keep. The
    /// commits can, so they travel with the hunk.
    #[test]
    fn a_conflict_prompt_says_which_commit_each_side_came_from() {
        let hunk = crate::git::ConflictHunk {
            ours_label: "HEAD".to_string(),
            ours: "tag: sha-0e337ed\n".to_string(),
            base: None,
            theirs: "tag: sha-1685629\n".to_string(),
            theirs_label: "origin/main".to_string(),
        };
        let sides = crate::git::ConflictSides {
            ours: Some(crate::git::ConflictSideCommit {
                hash: "0ac40f2".to_string(),
                author: "github-actions[bot]".to_string(),
                date: "2026-09-04T15:38:20Z".to_string(),
                subject: "chore: deploy sha-0e337ed".to_string(),
            }),
            theirs: Some(crate::git::ConflictSideCommit {
                hash: "9a64534".to_string(),
                author: "github-actions[bot]".to_string(),
                date: "2026-09-05T03:15:00Z".to_string(),
                subject: "chore: deploy sha-1685629".to_string(),
            }),
        };

        let prompt = build_conflict_hunk_prompt(".halvnais/app.yaml", &hunk, &sides, "", "");

        assert!(prompt.contains("our side: 0ac40f2"));
        assert!(prompt.contains("2026-09-04T15:38:20Z"));
        assert!(prompt.contains("their side: 9a64534"));
        assert!(prompt.contains("chore: deploy sha-1685629"));
        assert!(prompt.contains("whose commit is newer"));
    }

    #[test]
    fn a_conflict_prompt_shows_both_sides_without_showing_a_marker() {
        let hunk = crate::git::ConflictHunk {
            ours_label: "HEAD".to_string(),
            ours: "let timeout = 30;\n".to_string(),
            base: None,
            theirs: "let retries = 3;\n".to_string(),
            theirs_label: "origin/main".to_string(),
        };

        let prompt =
            build_conflict_hunk_prompt("src/app.rs", &hunk, &no_sides(), "fn main() {\n", "}\n");

        assert!(prompt.contains("src/app.rs"));
        assert!(prompt.contains("Our side (HEAD)"));
        assert!(prompt.contains("let timeout = 30;"));
        assert!(prompt.contains("Their side (origin/main)"));
        assert!(prompt.contains("let retries = 3;"));
        assert!(prompt.contains("fn main() {"));
        assert!(prompt.contains(GIVE_UP_PHRASE));
        assert!(
            !crate::git::holds_conflict_marker(&prompt),
            "a marker in the prompt is a marker the model will echo back"
        );
    }

    #[test]
    fn a_diff3_conflict_prompt_carries_the_common_ancestor() {
        let hunk = crate::git::ConflictHunk {
            ours_label: String::new(),
            ours: "a\n".to_string(),
            base: Some("b\n".to_string()),
            theirs: "c\n".to_string(),
            theirs_label: String::new(),
        };

        let prompt = build_conflict_hunk_prompt("doc.md", &hunk, &no_sides(), "", "");

        assert!(prompt.contains("Common ancestor:\nb"));
        assert!(prompt.contains("Our side (ours)"));
        assert!(prompt.contains("Their side (theirs)"));
    }

    #[test]
    fn conventions_prompt_asks_for_the_format_not_the_topics() {
        let prompt = build_conventions_prompt("fix: tighten retry window\n");

        assert!(prompt.contains("shape:"));
        assert!(prompt.contains("language:"));
        assert!(prompt.contains("Do not describe the topics the commits are about."));
    }
}
