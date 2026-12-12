//! The issues of the repository a checkout belongs to: reading them with
//! what has been said on each, answering, closing and reopening.

use anyhow::{Context, Result};
use serde::Deserialize;

use super::gh::{flag_value, run, run_combined};

/// How many issues one list asks for. A list longer than this is searched on
/// GitHub, not scrolled through in a terminal.
const ISSUE_LIMIT: &str = "50";

const ISSUE_FIELDS: &str =
    "number,title,author,state,labels,assignees,comments,body,url,createdAt,updatedAt";

/// Which issues the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IssueFilter {
    #[default]
    Open,
    Closed,
    All,
}

impl IssueFilter {
    pub const ALL: [Self; 3] = [Self::Open, Self::Closed, Self::All];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// What the header calls it, which is also what `gh issue list --state`
    /// takes.
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::All => "all",
        }
    }
}

/// One thing said on an issue after it was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueComment {
    pub author: String,
    pub body: String,
    /// When it was written, as GitHub writes it (RFC 3339).
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub open: bool,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    /// What has been said on it, oldest first.
    pub comments: Vec<IssueComment>,
    pub body: String,
    pub url: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Issue {
    /// Who spoke last: the latest comment's author, or whoever opened it.
    pub fn last_speaker(&self) -> &str {
        self.comments
            .last()
            .map_or(self.author.as_str(), |comment| comment.author.as_str())
    }
}

/// The issues `filter` selects in the repository of the checkout lg is
/// pointed at, newest first, each with its comments.
pub fn issues(filter: IssueFilter) -> Result<Vec<Issue>> {
    parse_issues(&run(&[
        "issue",
        "list",
        "--limit",
        ISSUE_LIMIT,
        "--state",
        filter.label(),
        "--json",
        ISSUE_FIELDS,
    ])?)
}

/// Answer an issue with a comment.
pub fn issue_comment(number: u64, body: &str) -> Result<String> {
    let n = number.to_string();
    run_combined(None, &["issue", "comment", &n, &flag_value("--body", body)])?;
    Ok(format!("answered #{number}"))
}

pub fn close_issue(number: u64) -> Result<String> {
    let n = number.to_string();
    run_combined(None, &["issue", "close", &n])?;
    Ok(format!("closed issue #{number}"))
}

pub fn reopen_issue(number: u64) -> Result<String> {
    let n = number.to_string();
    run_combined(None, &["issue", "reopen", &n])?;
    Ok(format!("reopened issue #{number}"))
}

#[derive(Deserialize, Default)]
struct RawActor {
    #[serde(default)]
    login: String,
}

#[derive(Deserialize)]
struct RawLabel {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawComment {
    #[serde(default)]
    author: Option<RawActor>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawIssue {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author: Option<RawActor>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    labels: Vec<RawLabel>,
    #[serde(default)]
    assignees: Vec<RawActor>,
    #[serde(default)]
    comments: Vec<RawComment>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
}

/// An account that is gone leaves no author behind; GitHub shows it as ghost.
fn login(actor: Option<RawActor>) -> String {
    actor
        .map(|actor| actor.login)
        .filter(|login| !login.is_empty())
        .unwrap_or_else(|| "ghost".to_string())
}

pub fn parse_issues(json: &str) -> Result<Vec<Issue>> {
    let raw: Vec<RawIssue> = serde_json::from_str(json).context("unexpected issues from gh")?;
    Ok(raw
        .into_iter()
        .map(|raw| Issue {
            number: raw.number,
            title: raw.title,
            author: login(raw.author),
            open: !raw.state.eq_ignore_ascii_case("closed"),
            labels: raw.labels.into_iter().map(|label| label.name).collect(),
            assignees: raw.assignees.into_iter().map(|a| a.login).collect(),
            comments: raw
                .comments
                .into_iter()
                .map(|comment| IssueComment {
                    author: login(comment.author),
                    // GitHub stores what a browser sent, line endings and all.
                    body: comment.body.replace('\r', ""),
                    created_at: comment.created_at,
                })
                .collect(),
            body: raw.body.unwrap_or_default().replace('\r', ""),
            url: raw.url,
            created_at: raw.created_at,
            updated_at: raw.updated_at,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_issue_is_read_with_what_was_said_on_it() {
        let issues = parse_issues(
            r#"[{"number":7,"title":"Clarification questions","state":"OPEN",
                 "author":{"login":"marit"},"labels":[{"name":"question"}],
                 "assignees":[{"login":"jan"}],"body":"How do we\r\nregister?",
                 "url":"https://github.com/acme/app/issues/7",
                 "createdAt":"2026-11-18T20:48:25Z","updatedAt":"2026-11-19T08:00:00Z",
                 "comments":[{"author":{"login":"jan"},"body":"By mail.",
                              "createdAt":"2026-11-19T08:00:00Z"}]}]"#,
        )
        .unwrap();

        let issue = &issues[0];
        assert!(issue.open);
        assert_eq!(issue.body, "How do we\nregister?");
        assert_eq!(issue.labels, ["question"]);
        assert_eq!(issue.assignees, ["jan"]);
        assert_eq!(issue.comments[0].body, "By mail.");
        assert_eq!(issue.last_speaker(), "jan");
    }

    #[test]
    fn an_issue_nobody_answered_was_last_spoken_on_by_its_author() {
        let issues = parse_issues(
            r#"[{"number":5,"title":"Feedback","state":"CLOSED","author":null,"body":null}]"#,
        )
        .unwrap();

        assert!(!issues[0].open);
        assert_eq!(issues[0].last_speaker(), "ghost");
        assert!(issues[0].body.is_empty());
    }

    #[test]
    fn the_filters_come_round_to_the_open_issues_again() {
        let mut filter = IssueFilter::default();
        let mut seen = Vec::new();
        for _ in 0..IssueFilter::ALL.len() {
            seen.push(filter.label());
            filter = filter.next();
        }

        assert_eq!(seen, ["open", "closed", "all"]);
        assert_eq!(filter, IssueFilter::Open);
    }
}
