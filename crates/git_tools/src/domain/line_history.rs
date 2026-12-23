//! The revisions of some lines of a file.

mod diff_source;
mod merge;
mod parse;
#[cfg(test)]
mod tests;
mod visible_rows;

use std::ops::Range;

pub use diff_source::{DiffSource, NewRows, diff_source};
pub use merge::merge_histories;
pub use parse::{HISTORY_FORMAT, parse_file_history, parse_line_history};
pub use visible_rows::{first_lines, older_end, rows_near_changes};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub sha: String,
    /// The first parent. The first commit of a repository has none.
    pub parent: Option<String>,
    pub author: String,
    pub timestamp: i64,
    pub subject: String,
    pub message: String,
    /// The path the file had in this commit.
    pub path: String,
    /// `None` when the commit changed the file but not the selected lines.
    pub change: Option<LineChange>,
}

impl Revision {
    pub fn short_sha(&self) -> &str {
        self.sha.get(..7).unwrap_or(&self.sha)
    }
}

/// Where the lines were before and after a commit. Rows start from zero and the end is excluded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChange {
    /// `None` when the commit created the file.
    pub old_path: Option<String>,
    pub old_rows: Range<u32>,
    pub new_rows: Range<u32>,
}

/// The lines in a revision where their position is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownLines {
    pub revision: String,
    pub path: String,
    pub rows: Range<u32>,
}
