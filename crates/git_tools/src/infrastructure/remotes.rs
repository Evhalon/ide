use anyhow::{Context as _, Result, bail};
use gpui::{App, AppContext as _, Entity, Task};
use project::git_store::Repository;

use super::git_command::{READ_TIMEOUT, failure_message, run_in_repository};
use crate::domain::remote::{Remote, parse_remotes};

pub fn list(repository: &Entity<Repository>, cx: &mut App) -> Task<Result<Vec<Remote>>> {
    run_in_repository(
        repository,
        "list_remotes",
        None,
        READ_TIMEOUT,
        cx,
        |git| async move {
            let pattern = r"^remote\..*\.url$";
            let output = git
                .output(&["config", "-z", "--get-regexp", pattern])
                .await?;
            // Git answers 1 when nothing matches.
            if !output.status.success() && output.status.code() != Some(1) {
                bail!("{}", failure_message(&output));
            }
            Ok(parse_remotes(&String::from_utf8_lossy(&output.stdout)))
        },
    )
}

pub fn add(repository: &Entity<Repository>, remote: Remote, cx: &mut App) -> Task<Result<()>> {
    let result = repository.update(cx, |repository, _| {
        repository.create_remote(remote.name, remote.url)
    });
    cx.background_spawn(async move { result.await.context("The repository was closed")? })
}

pub fn set_url(repository: &Entity<Repository>, remote: Remote, cx: &mut App) -> Task<Result<()>> {
    run_in_repository(
        repository,
        "set_remote_url",
        None,
        READ_TIMEOUT,
        cx,
        move |git| async move {
            git.run(&["remote", "set-url", "--", &remote.name, &remote.url])
                .await?;
            Ok(())
        },
    )
}

pub fn remove(repository: &Entity<Repository>, name: String, cx: &mut App) -> Task<Result<()>> {
    let result = repository.update(cx, |repository, _| repository.remove_remote(name));
    cx.background_spawn(async move { result.await.context("The repository was closed")? })
}
