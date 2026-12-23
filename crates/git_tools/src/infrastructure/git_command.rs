use std::{path::PathBuf, process::Output, sync::Arc, time::Duration};

use anyhow::{Context as _, Result, bail, ensure};
use collections::HashMap;
use git::repository::untrusted_git_command;
use gpui::{App, AppContext as _, BackgroundExecutor, Entity, FutureExt as _, SharedString, Task};
use project::git_store::{Repository, RepositoryState};

pub const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Following some lines through a long history is slow.
pub const HISTORY_TIMEOUT: Duration = Duration::from_secs(3 * 60);
/// Merging and rebasing can run hooks and sign commits.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Runs Git for the operations that the repository of the project doesn't offer.
pub struct GitCommand {
    binary: PathBuf,
    pub work_directory: PathBuf,
    pub git_directory: PathBuf,
    environment: Arc<HashMap<String, String>>,
    is_trusted: bool,
    executor: BackgroundExecutor,
}

impl GitCommand {
    pub async fn output(&self, arguments: &[&str]) -> Result<Output> {
        // A repository that isn't trusted could start programs through its configuration.
        let mut command = if self.is_trusted {
            let mut command = util::command::new_command(&self.binary);
            command.current_dir(&self.work_directory);
            command.args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "log.showSignature=false",
            ]);
            command.arg("--no-pager").args(arguments);
            command
        } else {
            let executor = self.executor.clone();
            untrusted_git_command(&self.binary, &self.work_directory, executor, arguments)
        };
        command
            .envs(self.environment.iter())
            // Git treats ":" as an editor that accepts the prepared message.
            .env("GIT_EDITOR", ":")
            .env("GIT_SEQUENCE_EDITOR", ":")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .kill_on_drop(true);
        command.output().await.context("Can't start Git")
    }

    pub async fn run(&self, arguments: &[&str]) -> Result<String> {
        let output = self.output(arguments).await?;
        ensure!(output.status.success(), "{}", failure_message(&output));
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

pub fn failure_message(output: &Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    let text = String::from_utf8_lossy(&output.stdout);
    let message = [error.trim(), text.trim()].join("\n");
    match message.trim() {
        "" => format!("Git stopped with {}", output.status),
        message => message.to_string(),
    }
}

/// Runs `job` in the queue of the repository, so that it never overlaps other Git operations.
pub fn run_in_repository<T, Job, JobFuture>(
    repository: &Entity<Repository>,
    description: &'static str,
    status: Option<SharedString>,
    timeout: Duration,
    cx: &mut App,
    job: Job,
) -> Task<Result<T>>
where
    T: Send + 'static,
    Job: FnOnce(GitCommand) -> JobFuture + Send + 'static,
    JobFuture: Future<Output = Result<T>> + Send + 'static,
{
    let executor = cx.background_executor().clone();
    let result = repository.update(cx, |repository, _| {
        let build = build_command(repository, executor.clone());
        repository.send_job(description, status, move |state, _| async move {
            let git = build(state)?;
            let timer = executor.clone();
            executor.spawn(run_job(git, job, timeout, timer)).await
        })
    });
    cx.background_spawn(async move { result.await.context("The repository was closed")? })
}

/// Runs a `job` that only reads and can take long, without making other operations wait for it.
pub fn read_beside_queue<T, Job, JobFuture>(
    repository: &Entity<Repository>,
    description: &'static str,
    timeout: Duration,
    cx: &mut App,
    job: Job,
) -> Task<Result<T>>
where
    T: Send + 'static,
    Job: FnOnce(GitCommand) -> JobFuture + Send + 'static,
    JobFuture: Future<Output = Result<T>> + Send + 'static,
{
    let executor = cx.background_executor().clone();
    let git = repository.update(cx, |repository, _| {
        let build = build_command(repository, executor.clone());
        repository.send_job(description, None, move |state, _| async move { build(state) })
    });
    cx.background_spawn(async move {
        let git = git.await.context("The repository was closed")??;
        run_job(git, job, timeout, executor).await
    })
}

fn build_command(
    repository: &Repository,
    executor: BackgroundExecutor,
) -> impl FnOnce(RepositoryState) -> Result<GitCommand> + use<> {
    let work_directory = repository.work_directory_abs_path.to_path_buf();
    let git_directory = repository.repository_dir_abs_path.to_path_buf();
    move |state| {
        let RepositoryState::Local(state) = state else {
            bail!("This works only with projects on this computer");
        };
        let binary = state.backend.git_binary_path();
        Ok(GitCommand {
            binary: binary.context("Git isn't installed")?,
            work_directory,
            git_directory,
            environment: state.environment.clone(),
            is_trusted: state.backend.is_trusted(),
            executor,
        })
    }
}

async fn run_job<T, JobFuture: Future<Output = Result<T>>>(
    git: GitCommand,
    job: impl FnOnce(GitCommand) -> JobFuture,
    timeout: Duration,
    timer: BackgroundExecutor,
) -> Result<T> {
    job(git)
        .with_timeout(timeout, &timer)
        .await
        .context("Git took too long and was stopped")?
}
