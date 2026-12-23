use anyhow::{Result, bail, ensure};
use gpui::{App, Entity, Task};
use project::git_store::Repository;

use super::git_command::{
    GitCommand, READ_TIMEOUT, WRITE_TIMEOUT, failure_message, run_in_repository,
};
use crate::domain::integration::{Integration, Outcome, Step, split_paths};

/// The merge or rebase that waits for the user, if any.
pub fn in_progress(
    repository: &Entity<Repository>,
    cx: &mut App,
) -> Task<Result<Option<Integration>>> {
    run_in_repository(
        repository,
        "integration_in_progress",
        None,
        READ_TIMEOUT,
        cx,
        |git| async move {
            let exists = |name: &str| git.git_directory.join(name).exists();
            // `git am` uses `rebase-apply` too, but without `rebasing`.
            Ok(
                if exists("rebase-merge") || exists("rebase-apply/rebasing") {
                    Some(Integration::Rebase)
                } else if exists("MERGE_HEAD") {
                    Some(Integration::Merge)
                } else {
                    None
                },
            )
        },
    )
}

pub fn integrate(
    repository: &Entity<Repository>,
    integration: Integration,
    step: Step,
    cx: &mut App,
) -> Task<Result<Outcome>> {
    let status = format!("git {}", integration.command());
    run_in_repository(
        repository,
        "integrate",
        Some(status.into()),
        WRITE_TIMEOUT,
        cx,
        move |git| async move {
            if let Step::Start(_) = step {
                ensure!(
                    conflicts(&git).await?.is_empty(),
                    "Some files already have conflicts. Resolve them first"
                );
            }
            let arguments = integration.arguments(&step);
            let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
            let output = git.output(&arguments).await?;
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                let is_same = text.contains("up to date") || text.contains("up-to-date");
                return Ok(if is_same {
                    Outcome::AlreadyUpToDate
                } else {
                    Outcome::Completed
                });
            }
            let paths = conflicts(&git).await?;
            if paths.is_empty() {
                bail!("{}", failure_message(&output));
            }
            Ok(Outcome::Conflicts(paths))
        },
    )
}

async fn conflicts(git: &GitCommand) -> Result<Vec<String>> {
    let output = git
        .run(&["diff", "--name-only", "-z", "--diff-filter=U"])
        .await?;
    Ok(split_paths(&output))
}
