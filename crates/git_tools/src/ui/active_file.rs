use anyhow::{Context as _, Result};
use git::repository::RepoPath;
use gpui::{App, Entity};
use notifications::status_toast::StatusToast;
use project::{ProjectPath, git_store::Repository};
use ui::prelude::*;
use workspace::Workspace;

pub struct ActiveFile {
    pub project_path: ProjectPath,
    pub repository: Entity<Repository>,
    pub repo_path: RepoPath,
}

pub fn active_file(workspace: &Workspace, cx: &App) -> Result<ActiveFile> {
    let project_path = workspace
        .active_item(cx)
        .and_then(|item| item.project_path(cx))
        .context("Open a file first")?;
    let git_store = workspace.project().read(cx).git_store().read(cx);
    let (repository, repo_path) = git_store
        .repository_and_path_for_project_path(&project_path, cx)
        .context("This file isn't in a Git repository")?;
    Ok(ActiveFile {
        project_path,
        repository,
        repo_path,
    })
}

/// The repository of the current file, otherwise the one selected in the project.
pub fn active_repository(workspace: &Workspace, cx: &App) -> Result<Entity<Repository>> {
    if let Ok(file) = active_file(workspace, cx) {
        return Ok(file.repository);
    }
    let project = workspace.project().read(cx);
    project
        .active_repository(cx)
        .context("This project has no Git repository")
}

pub fn show_success(workspace: &mut Workspace, text: String, cx: &mut App) {
    let toast = StatusToast::new(text, cx, |toast, _| {
        toast.icon(
            Icon::new(IconName::Check)
                .size(IconSize::Small)
                .color(Color::Success),
        )
    });
    workspace.toggle_status_toast(toast, cx);
}
