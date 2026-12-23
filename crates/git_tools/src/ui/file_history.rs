use anyhow::{Context as _, Result, ensure};
use editor::Editor;
use git_ui::commit_view::{CommitView, CommitViewOptions};
use gpui::{Context, Task, Window};
use workspace::{Workspace, notifications::NotifyTaskExt as _};
use zed_actions::git_tools::{CompareWithRevision, ShowCurrentRevision, ShowHistoryForSelection};

use super::{
    active_file::{ActiveFile, active_file},
    choice_picker::choose,
    commit_rows::{commit_choice, selected_rows},
    revision_diff,
};
use crate::infrastructure::history;

const MAX_COMMITS: usize = 1000;

type Handler = fn(&mut Workspace, &mut Window, &mut Context<Workspace>) -> Result<Task<Result<()>>>;

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &CompareWithRevision, window, cx| {
        start(compare_with_revision, workspace, window, cx)
    });
    workspace.register_action(|workspace, _: &ShowHistoryForSelection, window, cx| {
        start(show_history_for_selection, workspace, window, cx)
    });
    workspace.register_action(|workspace, _: &ShowCurrentRevision, window, cx| {
        start(show_current_revision, workspace, window, cx)
    });
}

fn start(
    handler: Handler,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = handler(workspace, window, cx).unwrap_or_else(|error| Task::ready(Err(error)));
    task.detach_and_notify_err(cx.weak_entity(), window, cx);
}

fn compare_with_revision(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<Result<()>>> {
    let file = active_file(workspace, cx)?;
    let commits = history::file_commits(&file.repository, &file.repo_path, MAX_COMMITS, cx);
    Ok(cx.spawn_in(window, async move |workspace, cx| {
        let commits = commits.await?;
        ensure!(!commits.is_empty(), "This file isn't committed yet");
        let handle = workspace.clone();
        workspace.update_in(cx, |workspace, window, cx| {
            let choices = commits.iter().map(commit_choice).collect();
            let title = "Compare with a revision…";
            choose(
                workspace,
                title,
                choices,
                window,
                cx,
                move |index, window, cx| {
                    if let Some(commit) = commits.into_iter().nth(index) {
                        revision_diff::open(file, commit, handle, window, cx);
                    }
                },
            );
        })
    }))
}

fn show_history_for_selection(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<Result<()>>> {
    let editor = workspace
        .active_item_as::<Editor>(cx)
        .context("Open a file first")?;
    let (buffer, rows) = selected_rows(&editor, cx).context("Select some lines first")?;
    let git_store = workspace.project().read(cx).git_store().read(cx);
    let (repository, path) = git_store
        .repository_and_path_for_buffer_id(buffer.read(cx).remote_id(), cx)
        .context("This file isn't in a Git repository")?;
    let text = buffer.read(cx).text();
    let commits = history::selection_commits(&repository, &path, rows, text, cx);
    Ok(cx.spawn_in(window, async move |workspace, cx| {
        let commits = commits.await?;
        ensure!(!commits.is_empty(), "These lines have no history");
        let handle = workspace.clone();
        workspace.update_in(cx, |workspace, window, cx| {
            let choices = commits.iter().map(commit_choice).collect();
            let title = "Commits that changed the selected lines…";
            choose(
                workspace,
                title,
                choices,
                window,
                cx,
                move |index, window, cx| {
                    if let Some(commit) = commits.into_iter().nth(index) {
                        let options = CommitViewOptions {
                            reveal_file: Some(path),
                            ..Default::default()
                        };
                        let repository = repository.downgrade();
                        CommitView::open(commit.sha, repository, handle, options, window, cx);
                    }
                },
            );
        })
    }))
}

fn show_current_revision(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<Result<()>>> {
    let ActiveFile {
        repository,
        repo_path,
        ..
    } = active_file(workspace, cx)?;
    let commits = history::file_commits(&repository, &repo_path, 1, cx);
    Ok(cx.spawn_in(window, async move |workspace, cx| {
        let commit = commits.await?.into_iter().next();
        let commit = commit.context("This file isn't committed yet")?;
        cx.update(|window, cx| {
            let options = CommitViewOptions {
                reveal_file: Some(repo_path),
                ..Default::default()
            };
            let repository = repository.downgrade();
            CommitView::open(commit.sha, repository, workspace, options, window, cx);
        })
    }))
}
