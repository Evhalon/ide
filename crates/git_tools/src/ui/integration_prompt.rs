use git::repository::RepoPath;
use gpui::{App, AppContext as _, Context, Entity, PromptLevel, WeakEntity, Window};
use project::git_store::Repository;
use util::ResultExt as _;
use workspace::{
    Workspace,
    notifications::{NotificationId, simple_message_notification::MessageNotification},
};
use zed_actions::merge_tool::OpenConflictedFile;

use super::branch_actions::run;
use crate::domain::integration::{Integration, Step};

struct IntegrationConflicts;

/// Says which files have conflicts and opens the first one in the merge tool.
pub fn show_conflicts(
    integration: Integration,
    paths: Vec<String>,
    repository: Entity<Repository>,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let action = paths.iter().find_map(|path| {
        let path = RepoPath::new(path).log_err()?;
        let path = repository.read(cx).repo_path_to_project_path(&path, cx)?;
        Some(OpenConflictedFile {
            worktree_id: path.worktree_id.to_proto(),
            path: path.path.as_unix_str().to_string(),
        })
    });
    let title = integration.title();
    let message = match paths.as_slice() {
        [path] => format!("{title} stopped: {path} has conflicts."),
        paths => format!(
            "{title} stopped: {} files have conflicts, starting with {}.",
            paths.len(),
            paths.first().map_or("", String::as_str)
        ),
    };
    let handle = cx.weak_entity();
    let id = NotificationId::unique::<IntegrationConflicts>();
    let next = action.clone();
    workspace.show_notification(id, cx, |cx| {
        cx.new(|cx| {
            let notification = MessageNotification::new(message, cx)
                .show_suppress_button(false)
                .secondary_message("Continue or Abort…")
                .secondary_on_click(move |window, cx| {
                    let (repository, handle) = (repository.clone(), handle.clone());
                    window.defer(cx, move |window, cx| {
                        ask_how_to_finish(integration, repository, handle, window, cx)
                    });
                });
            match next {
                Some(action) => notification
                    .primary_message("Resolve Conflicts")
                    .primary_on_click(move |window, cx| {
                        window.dispatch_action(Box::new(action.clone()), cx)
                    }),
                None => notification,
            }
        })
    });
    if let Some(action) = action {
        window.dispatch_action(Box::new(action), cx);
    }
}

pub fn ask_how_to_finish(
    integration: Integration,
    repository: Entity<Repository>,
    workspace: WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let answer = window.prompt(
        PromptLevel::Warning,
        &format!("A {} is in progress", integration.command()),
        Some(
            "Continue after resolving every conflict. Aborting returns to the state before it \
             started and deletes the conflicts you already resolved.",
        ),
        &["Continue", "Abort", "Cancel"],
        cx,
    );
    window
        .spawn(cx, async move |cx| {
            let step = match answer.await {
                Ok(0) => Step::Continue,
                Ok(1) => Step::Abort,
                _ => return,
            };
            cx.update(|window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        let id = NotificationId::unique::<IntegrationConflicts>();
                        workspace.dismiss_notification(&id, cx);
                    })
                    .log_err();
                run(integration, step, repository, workspace, window, cx)
            })
            .log_err();
        })
        .detach();
}
