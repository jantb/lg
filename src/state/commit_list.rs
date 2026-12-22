//! How much of the history the Commits pane has read, and how much it needs.

use super::{AppState, Pane};
use crate::git::CommitQuery;

/// Rows between the selection and the last commit read at which older ones
/// are asked for, so they are there by the time the selection is.
const READ_AHEAD: usize = 40;

impl AppState {
    /// What the Commits pane should be holding for `reference`: the newest
    /// commits, as many as have been scrolled to — or, while a filter is on
    /// and the history goes on past them, the newest ones that match it.
    pub fn wanted_commits(&self, reference: &str) -> CommitQuery {
        CommitQuery {
            reference: reference.to_string(),
            limit: self.commits_limit,
            search: self
                .commits_filter
                .active()
                .then(|| self.commits_filter.text.trim().to_string())
                .filter(|_| !self.holds_whole_history(reference)),
        }
    }

    fn holds_whole_history(&self, reference: &str) -> bool {
        self.commits_read.as_ref().is_some_and(|read| {
            read.reference == reference && read.search.is_none() && self.commits.len() < read.limit
        })
    }

    /// Ask for more commits once the selection nears the end of those read,
    /// if there may be more. True when what is wanted changed.
    pub fn want_older_commits(&mut self) -> bool {
        let Some(read) = &self.commits_read else {
            return false;
        };
        if read.limit < self.commits_limit || self.commits.len() < read.limit {
            return false;
        }
        let rows = self.filtered_rows(Pane::Commits);
        let left = match &rows {
            Some(rows) => rows
                .iter()
                .rev()
                .take_while(|row| **row > self.commits_list.idx)
                .take(READ_AHEAD)
                .count(),
            None => self.commits.len().saturating_sub(self.commits_list.idx + 1),
        };
        if left >= READ_AHEAD {
            return false;
        }
        self.commits_limit = read.limit * 2;
        true
    }
}
