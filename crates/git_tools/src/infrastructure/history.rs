use std::ops::Range;

use anyhow::{Context as _, Result, ensure};
use git::repository::{RepoPath, is_binary_content};
use gpui::{App, Entity, Task};
use language::{LineEnding, line_diff};
use project::git_store::Repository;

use super::git_command::{GitCommand, READ_TIMEOUT, run_in_repository};
use crate::domain::{
    commit::{Commit, LOG_FORMAT, parse_commits},
    committed_lines::committed_lines,
};

/// The commits that changed a file, newest first, following renames.
pub fn file_commits(
    repository: &Entity<Repository>,
    path: &RepoPath,
    limit: usize,
    cx: &mut App,
) -> Task<Result<Vec<Commit>>> {
    let path = path.as_unix_str().to_string();
    run_in_repository(
        repository,
        "file_commits",
        None,
        READ_TIMEOUT,
        cx,
        move |git| async move {
            let limit = format!("--max-count={limit}");
            let output = git
                .run(&[
                    "log",
                    "-z",
                    "--follow",
                    "--name-only",
                    LOG_FORMAT,
                    &limit,
                    "HEAD",
                    "--",
                    &path,
                ])
                .await?;
            let mut commits = parse_commits(&output);
            // Merges don't list files: the name is the one of the newer commit.
            let mut known_path = path;
            for commit in &mut commits {
                known_path = commit.path.take().unwrap_or(known_path);
                commit.path = Some(known_path.clone());
            }
            Ok(commits)
        },
    )
}

/// The commits that changed the selected rows of `current_text`, which can have new edits.
pub fn selection_commits(
    repository: &Entity<Repository>,
    path: &RepoPath,
    selected: Range<u32>,
    current_text: String,
    cx: &mut App,
) -> Task<Result<Vec<Commit>>> {
    let path = path.as_unix_str().to_string();
    run_in_repository(
        repository,
        "selection_commits",
        None,
        READ_TIMEOUT,
        cx,
        move |git| async move {
            let committed = read_text(&git, "HEAD", &path)
                .await
                .context("This file has no committed version")?;
            let changes = line_diff(&committed, &current_text);
            let line_count = committed.lines().count() as u32;
            let rows = committed_lines(selected, &changes, line_count)
                .context("These lines aren't committed yet, so they have no history")?;
            let range = format!("-L{},{}:{path}", rows.start + 1, rows.end);
            let output = git.run(&["log", "-s", LOG_FORMAT, &range, "HEAD"]).await?;
            Ok(parse_commits(&output))
        },
    )
}

pub fn text_at_revision(
    repository: &Entity<Repository>,
    revision: String,
    path: String,
    cx: &mut App,
) -> Task<Result<String>> {
    run_in_repository(
        repository,
        "text_at_revision",
        None,
        READ_TIMEOUT,
        cx,
        move |git| async move {
            read_text(&git, &revision, &path)
                .await
                .with_context(|| format!("Can't read {path} in this revision"))
        },
    )
}

pub(super) async fn read_text(git: &GitCommand, revision: &str, path: &str) -> Result<String> {
    let output = git
        .output(&["cat-file", "blob", &format!("{revision}:{path}")])
        .await?;
    ensure!(
        output.status.success(),
        "{}",
        super::git_command::failure_message(&output)
    );
    let mut text = file_content::decode_text(output.stdout)?.text;
    ensure!(
        !is_binary_content(text.as_bytes()),
        "{path} is a binary file"
    );
    LineEnding::normalize(&mut text);
    Ok(text)
}
