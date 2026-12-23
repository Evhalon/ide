use anyhow::{Context as _, Result};
use gpui::{App, AppContext as _, Entity, Task};
use project::git_store::Repository;

use super::git_command::{READ_TIMEOUT, WRITE_TIMEOUT, run_in_repository};
use crate::domain::{
    commit::{LOG_FORMAT, parse_commits},
    integration::split_paths,
    reset::{ResetMode, ResetPlan},
};

/// Resolves what the user typed and finds what a hard reset would delete.
pub fn plan(
    repository: &Entity<Repository>,
    target: String,
    cx: &mut App,
) -> Task<Result<ResetPlan>> {
    run_in_repository(
        repository,
        "plan_reset",
        None,
        READ_TIMEOUT,
        cx,
        move |git| async move {
            let revision = format!("{target}^{{commit}}");
            let sha = git
                .run(&["rev-parse", "--verify", "--end-of-options", &revision])
                .await
                .with_context(|| format!("\"{target}\" isn't a commit, branch or tag"))?;
            // Older versions of Git repeat the separator.
            let sha = sha.lines().last().unwrap_or_default().trim().to_string();

            let names = ["diff", "--name-only", "-z", "--no-renames"];
            let changed = git.run(&[&names[..], &["HEAD"]].concat()).await?;
            let staged = git.run(&[&names[..], &["--cached"]].concat()).await?;
            let mut changed_files = split_paths(&changed);
            changed_files.extend(split_paths(&staged));
            // A hard reset also overwrites untracked files that the target contains.
            let added = git
                .run(&[&names[..], &["--diff-filter=A", "HEAD", &sha]].concat())
                .await?;
            let added = split_paths(&added).into_iter();
            changed_files.extend(added.filter(|path| git.work_directory.join(path).exists()));
            changed_files.sort();
            changed_files.dedup();

            let range = format!("{sha}..HEAD");
            let commits = git.run(&["log", LOG_FORMAT, &range]).await?;
            Ok(ResetPlan {
                sha,
                changed_files,
                commits: parse_commits(&commits),
            })
        },
    )
}

/// `sha` must come from [`plan`].
pub fn reset(
    repository: &Entity<Repository>,
    sha: String,
    mode: ResetMode,
    cx: &mut App,
) -> Task<Result<()>> {
    let flag = match mode {
        ResetMode::Soft => {
            return upstream_reset(repository, sha, git::repository::ResetMode::Soft, cx);
        }
        ResetMode::Mixed => {
            return upstream_reset(repository, sha, git::repository::ResetMode::Mixed, cx);
        }
        ResetMode::Keep => "--keep",
        ResetMode::Hard => "--hard",
    };
    run_in_repository(
        repository,
        "reset",
        Some(format!("git reset {flag}").into()),
        WRITE_TIMEOUT,
        cx,
        move |git| async move {
            git.run(&["reset", flag, &sha]).await?;
            Ok(())
        },
    )
}

fn upstream_reset(
    repository: &Entity<Repository>,
    sha: String,
    mode: git::repository::ResetMode,
    cx: &mut App,
) -> Task<Result<()>> {
    let result = repository.update(cx, |repository, cx| repository.reset(sha, mode, cx));
    cx.background_spawn(async move { result.await.context("The repository was closed")? })
}
