use anyhow::{Context as _, Result, anyhow};
use gpui::{App, AppContext as _, Entity, Task};
use project::git_store::{Repository, RepositoryEvent};

use super::git_command::{WRITE_TIMEOUT, run_in_repository};

/// Creates a tag on the current commit, annotated when there is a message.
pub fn create(
    repository: &Entity<Repository>,
    name: String,
    message: String,
    cx: &mut App,
) -> Task<Result<()>> {
    if message.is_empty() {
        return create_lightweight(repository, name, cx);
    }
    let created = run_in_repository(
        repository,
        "create_annotated_tag",
        None,
        WRITE_TIMEOUT,
        cx,
        move |git| async move {
            git.run(&["tag", "-a", "-m", &message, "--end-of-options", &name])
                .await?;
            Ok(())
        },
    );
    let repository = repository.downgrade();
    cx.spawn(async move |cx| {
        created.await?;
        repository.update(cx, |_, cx| cx.emit(RepositoryEvent::TagsChanged))
    })
}

fn create_lightweight(
    repository: &Entity<Repository>,
    name: String,
    cx: &mut App,
) -> Task<Result<()>> {
    let head = repository.read(cx).head_commit.as_ref();
    let Some(sha) = head.map(|commit| commit.sha.to_string()) else {
        return Task::ready(Err(anyhow!("There are no commits to tag yet")));
    };
    let result = repository.update(cx, |repository, _| repository.create_tag(name.clone(), sha));
    cx.background_spawn(async move {
        let result = result.await.context("The repository was closed")?;
        result.map_err(|error| {
            if error.to_string().contains("already exists") {
                anyhow!("A tag named \"{name}\" already exists")
            } else {
                error
            }
        })
    })
}
