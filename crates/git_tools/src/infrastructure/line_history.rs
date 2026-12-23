use std::{ops::Range, time::Duration};

use anyhow::{Context as _, Result};
use git::repository::RepoPath;
use gpui::{App, Entity, Task};
use language::line_diff;
use project::git_store::Repository;

use super::{
    git_command::{GitCommand, READ_TIMEOUT, read_beside_queue},
    history::read_text,
};
use crate::domain::{
    committed_lines::committed_lines,
    line_history::{
        DiffSource, HISTORY_FORMAT, KnownLines, NewRows, Revision, merge_histories,
        parse_file_history, parse_line_history,
    },
};

/// Following some lines through a long history is slow.
const HISTORY_TIMEOUT: Duration = Duration::from_secs(3 * 60);
const MAX_COMMITS: &str = "--max-count=1000";

#[derive(Debug)]
pub struct LoadedHistory {
    /// Every revision of the file, newest first.
    pub revisions: Vec<Revision>,
    pub head: KnownLines,
}

/// The text of both sides of a commit.
#[derive(Debug)]
pub struct RevisionTexts {
    pub old: String,
    pub new: String,
    /// The followed lines in `new`, or `None` when they weren't there yet.
    pub rows: Option<Range<u32>>,
}

/// Reads the history of the selected rows of `current_text`, which can have new edits.
pub fn load(
    repository: &Entity<Repository>,
    path: &RepoPath,
    selected: Range<u32>,
    current_text: String,
    cx: &mut App,
) -> Task<Result<LoadedHistory>> {
    let path = path.as_unix_str().to_string();
    let job = move |git: GitCommand| async move {
        let head = git.run(&["rev-parse", "--verify", "HEAD"]).await;
        let head = head.context("There are no commits yet")?.trim().to_string();
        let committed = read_text(&git, &head, &path)
            .await
            .context("This file has no committed version")?;
        let changes = line_diff(&committed, &current_text);
        let line_count = committed.lines().count() as u32;
        let rows = committed_lines(selected, &changes, line_count)
            .context("These lines aren't committed yet, so they have no history")?;

        let lines = format!("-L{},{}:{path}", rows.start + 1, rows.end);
        let lines = git
            .run(&[
                "-c",
                "core.quotePath=false",
                "log",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                HISTORY_FORMAT,
                MAX_COMMITS,
                &lines,
                &head,
            ])
            .await?;
        let file = git
            .run(&[
                "log",
                "-z",
                "--follow",
                "--name-only",
                HISTORY_FORMAT,
                MAX_COMMITS,
                &head,
                "--",
                &path,
            ])
            .await?;
        Ok(LoadedHistory {
            revisions: merge_histories(
                parse_file_history(&file, &path),
                parse_line_history(&lines, &path),
            ),
            head: KnownLines {
                revision: head,
                path,
                rows,
            },
        })
    };
    read_beside_queue(repository, "line_history", HISTORY_TIMEOUT, cx, job)
}

pub fn read_revision(
    repository: &Entity<Repository>,
    source: DiffSource,
    cx: &mut App,
) -> Task<Result<RevisionTexts>> {
    let job = move |git: GitCommand| async move {
        let new = read_text(&git, &source.sha, &source.path)
            .await
            .context("Can't read the file in this revision")?;
        let old = match &source.old {
            Some((revision, path)) if exists(&git, revision, path).await? => {
                read_text(&git, revision, path).await?
            }
            _ => String::new(),
        };
        let rows = match source.new_rows {
            NewRows::Known(rows) => Some(rows),
            NewRows::Missing => None,
            NewRows::SameAs(known) => {
                let text = read_text(&git, &known.revision, &known.path).await?;
                let changes = line_diff(&new, &text);
                committed_lines(known.rows, &changes, new.lines().count() as u32)
            }
        };
        Ok(RevisionTexts { old, new, rows })
    };
    read_beside_queue(repository, "revision_texts", READ_TIMEOUT, cx, job)
}

async fn exists(git: &GitCommand, revision: &str, path: &str) -> Result<bool> {
    let output = git
        .output(&["cat-file", "-e", &format!("{revision}:{path}")])
        .await?;
    Ok(output.status.success())
}
