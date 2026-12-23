use anyhow::{Context as _, Result, ensure};
use git::repository::Branch;
use gpui::{Context, Entity, Task, WeakEntity, Window};
use project::git_store::Repository;
use ui::{App, IconName};
use workspace::{Workspace, notifications::NotifyTaskExt as _};
use zed_actions::git_tools::{Merge, Rebase};

use super::{
    active_file::{active_repository, show_success},
    choice_picker::{Choice, choose},
    integration_prompt::{ask_how_to_finish, show_conflicts},
};
use crate::{
    domain::integration::{Integration, Outcome, Step},
    infrastructure::integrate,
};

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &Merge, window, cx| {
        start(Integration::Merge, workspace, window, cx)
    });
    workspace.register_action(|workspace, _: &Rebase, window, cx| {
        start(Integration::Rebase, workspace, window, cx)
    });
}

fn start(
    integration: Integration,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = match active_repository(workspace, cx) {
        Ok(repository) => choose_branch(integration, repository, window, cx),
        Err(error) => Task::ready(Err(error)),
    };
    task.detach_and_notify_err(cx.weak_entity(), window, cx);
}

fn choose_branch(
    integration: Integration,
    repository: Entity<Repository>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<Result<()>> {
    let in_progress = integrate::in_progress(&repository, cx);
    let branches = repository.update(cx, |repository, _| repository.branches());
    cx.spawn_in(window, async move |workspace, cx| {
        let handle = workspace.clone();
        if let Some(current) = in_progress.await? {
            cx.update(|window, cx| ask_how_to_finish(current, repository, handle, window, cx))?;
            return Ok(());
        }
        let branches = branches.await.context("The repository was closed")??;
        let branches = selectable_branches(branches.branches);
        ensure!(!branches.is_empty(), "There are no other branches");
        workspace.update_in(cx, |workspace, window, cx| {
            let choices = branches.iter().map(branch_choice).collect();
            let title = match integration {
                Integration::Merge => "Merge into the current branch…",
                Integration::Rebase => "Rebase the current branch onto…",
            };
            choose(
                workspace,
                title,
                choices,
                window,
                cx,
                move |index, window, cx| {
                    if let Some(branch) = branches.get(index) {
                        let step = Step::Start(branch.ref_name.to_string());
                        run(integration, step, repository, handle, window, cx);
                    }
                },
            );
        })
    })
}

/// Every branch but the current one, local branches first.
pub fn selectable_branches(mut branches: Vec<Branch>) -> Vec<Branch> {
    branches.retain(|branch| !branch.is_head && !branch.ref_name.ends_with("/HEAD"));
    branches.sort_by_key(|branch| branch.is_remote());
    branches
}

fn branch_choice(branch: &Branch) -> Choice {
    let kind = if branch.is_remote() {
        "Remote"
    } else {
        "Local"
    };
    let commit = branch.most_recent_commit.as_ref();
    Choice {
        icon: IconName::GitBranch,
        title: branch.name().to_string().into(),
        detail: match commit {
            Some(commit) => format!("{kind}  {}", commit.subject).into(),
            None => kind.into(),
        },
    }
}

pub fn run(
    integration: Integration,
    step: Step,
    repository: Entity<Repository>,
    workspace: WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let is_abort = step == Step::Abort;
    let result = integrate::integrate(&repository, integration, step, cx);
    let handle = workspace.clone();
    let task = window.spawn(cx, async move |cx| {
        let outcome = result.await?;
        workspace.update_in(cx, |workspace, window, cx| {
            let title = integration.title();
            match outcome {
                Outcome::Conflicts(paths) => {
                    show_conflicts(integration, paths, repository, workspace, window, cx)
                }
                _ if is_abort => show_success(workspace, format!("{title} aborted"), cx),
                Outcome::AlreadyUpToDate => {
                    show_success(workspace, "Already up to date".to_string(), cx)
                }
                Outcome::Completed => show_success(workspace, format!("{title} completed"), cx),
            }
        })
    });
    task.detach_and_notify_err(handle, window, cx);
}
