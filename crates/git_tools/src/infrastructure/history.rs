use anyhow::{Context as _, Result, ensure};
use git::repository::{RepoPath, is_binary_content};
use gpui::{App, Entity, Task};
use language::LineEnding;
use project::git_store::Repository;

use super::git_command::{GitCommand, READ_TIMEOUT, run_in_repository};
use crate::domain::commit::{Commit, LOG_FORMAT, parse_commits};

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
