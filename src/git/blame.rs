//! One file through time: the commits that touched it, and which of them each
//! of its lines comes from.

use anyhow::Result;

use super::commits::short_author_name;
use super::run;

/// Ends the notes in front of each line of a blame, where the file's own text
/// begins.
pub const BLAME_GUTTER_END: char = '\u{2502}';
/// How a line that is in no commit yet is named.
pub const UNCOMMITTED: &str = "00000000";

/// The log of the commits that changed `path`, followed back through renames.
pub fn file_history(path: &str, limit: usize) -> Result<String> {
    let limit = limit.to_string();
    let out = run(&[
        "log",
        "--follow",
        "--decorate",
        "--date=relative",
        "--abbrev-commit",
        "-n",
        &limit,
        "--",
        path,
    ])?;
    if out.stdout.is_empty() {
        return Ok(format!("no commit has {path} in it yet"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `path` as it is in the working tree, with the commit, date and author each
/// line comes from in front of the first of every run of lines that share
/// them.
pub fn file_blame(path: &str) -> Result<String> {
    let out = run(&["blame", "--line-porcelain", "--", path])?;
    Ok(format_blame(&String::from_utf8_lossy(&out.stdout)))
}

fn format_blame(porcelain: &str) -> String {
    let mut out = String::new();
    let mut shown_sha = "";
    let (mut sha, mut number, mut author, mut date) = ("", "", "", String::new());
    for line in porcelain.split('\n') {
        if let Some(code) = line.strip_prefix('\t') {
            let origin = if sha == shown_sha {
                String::new()
            } else {
                format!("{sha} {date} {}", short_author_name(author))
            };
            shown_sha = sha;
            out.push_str(&format!(
                "{origin:<22}{number:>6}{BLAME_GUTTER_END}{code}\n"
            ));
            // The next line starts with the commit it is from.
            sha = "";
        } else if sha.is_empty() {
            let mut parts = line.split(' ');
            sha = parts.next().and_then(|full| full.get(..8)).unwrap_or("");
            number = parts.nth(1).unwrap_or("");
        } else if let Some(name) = line.strip_prefix("author ") {
            author = name;
        } else if let Some(seconds) = line.strip_prefix("author-time ") {
            date = seconds
                .parse()
                .ok()
                .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
                .map(|at| at.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
        }
    }
    out
}

/// The commit a blame line names, when it is the first of a run.
pub fn blamed_commit(line: &str) -> Option<&str> {
    let sha = line.split(' ').next()?;
    (sha.len() == UNCOMMITTED.len() && sha.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then_some(sha)
}
