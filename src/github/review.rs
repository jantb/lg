//! Reviewing a pull request: approving, asking for changes, commenting.

use anyhow::Result;

use super::Verdict;
use super::gh::{flag_value, run_combined};

pub fn review(number: u64, verdict: Verdict, body: &str) -> Result<String> {
    let n = number.to_string();
    let body_arg = flag_value("--body", body);
    let mut args = vec!["pr", "review", &n, verdict.flag()];
    if !body.trim().is_empty() {
        args.push(&body_arg);
    }
    run_combined(None, &args)?;
    Ok(match verdict {
        Verdict::Approve => format!("approved #{number}"),
        Verdict::RequestChanges => format!("requested changes on #{number}"),
    })
}

pub fn comment(number: u64, body: &str) -> Result<String> {
    let n = number.to_string();
    run_combined(None, &["pr", "comment", &n, &flag_value("--body", body)])?;
    Ok(format!("commented on #{number}"))
}
