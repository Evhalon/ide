use anyhow::{Context as _, Result, anyhow};
use gpui::{AppContext as _, Context, Entity, Task, Window};
use project::{ProjectPath, WorktreeId};
use util::rel_path::RelPath;
use workspace::{Workspace, notifications::NotifyTaskExt as _};
use zed_actions::merge_tool::OpenConflictedFile;

use super::{OpenMergeTool, merge_view::MergeView};
use crate::{application::merge_session::MergeSession, infrastructure};

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &OpenMergeTool, window, cx| {
        let task = match default_path(workspace, cx) {
            Some(path) => open(workspace, path, window, cx),
            None => Task::ready(Err(anyhow!("No file has merge conflicts."))),
        };
        task.detach_and_notify_err(cx.weak_entity(), window, cx);
    });
    workspace.register_action(|workspace, action: &OpenConflictedFile, window, cx| {
        let task = match RelPath::from_unix_str(&action.path) {
            Ok(path) => {
                let path = ProjectPath {
                    worktree_id: WorktreeId::from_proto(action.worktree_id),
                    path: path.into_arc(),
                };
                open(workspace, path, window, cx)
            }
            Err(error) => Task::ready(Err(error)),
        };
        task.detach_and_notify_err(cx.weak_entity(), window, cx);
    });
}

/// The current file when it has conflicts, otherwise the first file that does.
fn default_path(workspace: &Workspace, cx: &gpui::App) -> Option<ProjectPath> {
    let conflicted = infrastructure::conflicted_files(workspace.project().read(cx), cx);
    workspace
        .active_item(cx)
        .and_then(|item| item.project_path(cx))
        .filter(|path| conflicted.contains(path))
        .or_else(|| conflicted.into_iter().next())
}

pub fn open(
    workspace: &mut Workspace,
    path: ProjectPath,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<Result<Entity<MergeView>>> {
    if let Some(view) = find_open(workspace, &path, cx) {
        workspace.activate_item(&view, true, true, window, cx);
        return Task::ready(Ok(view));
    }
    let project = workspace.project().clone();
    let languages = project.read(cx).languages().clone();
    let sources = infrastructure::load_sources(&project, &path, cx);
    cx.spawn_in(window, async move |workspace, cx| {
        let sources = sources
            .await
            .with_context(|| format!("Can't open the merge of {}", path.path.as_unix_str()))?;
        // A file of an unknown type is still merged, as plain text.
        let language = languages
            .load_language_for_file_path(path.path.as_std_path())
            .await
            .ok();
        workspace.update_in(cx, |workspace, window, cx| {
            // A second click can arrive while the first is still loading.
            if let Some(view) = find_open(workspace, &path, cx) {
                workspace.activate_item(&view, true, true, window, cx);
                return view;
            }
            let branches = [sources.left_label.clone(), sources.right_label.clone()];
            let session = cx.new(|cx| MergeSession::new(sources, language, Some(languages), cx));
            let handle = cx.weak_entity();
            let view =
                cx.new(|cx| MergeView::new(session, branches, path, project, handle, window, cx));
            workspace.add_item_to_active_pane(Box::new(view.clone()), None, true, window, cx);
            view
        })
    })
}

fn find_open(
    workspace: &Workspace,
    path: &ProjectPath,
    cx: &gpui::App,
) -> Option<Entity<MergeView>> {
    workspace
        .items_of_type::<MergeView>(cx)
        .find(|view| view.read(cx).path == *path)
}
