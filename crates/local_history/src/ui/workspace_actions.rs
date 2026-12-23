//! Connects the actions of the local history to each workspace.

use editor::Editor;
use gpui::{App, AppContext as _, Context, Window};
use picker::Picker;
use workspace::Workspace;
use zed_actions::local_history::{
    PutLabel, RecentChanges as ShowRecentChanges, ShowHistory, ShowHistoryForSelection,
    ShowProjectHistory,
};

use super::{
    history_view::Target,
    label_modal::LabelModal,
    open_history::{open_history, selection_target},
    recent_changes::RecentChanges,
    restoring::show_message,
};
use crate::application::{
    eligibility::buffer_path, service::HistoryService, timeline::project_roots,
    watcher::ProjectWatcher,
};

type Handler = fn(&mut Workspace, &mut Window, &mut Context<Workspace>);

pub fn register(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, cx| {
        let project = workspace.project().clone();
        let service = HistoryService::global(cx);
        if service.supports(project.read(cx)) {
            let watcher = cx.new(|cx| ProjectWatcher::new(&project, service, cx));
            cx.on_release(move |_, _| drop(watcher)).detach();
        }
        workspace.register_action(|workspace, _: &ShowHistory, window, cx| {
            if_supported(workspace, show_history, window, cx)
        });
        workspace.register_action(|workspace, _: &ShowHistoryForSelection, window, cx| {
            if_supported(workspace, show_selection_history, window, cx)
        });
        workspace.register_action(|workspace, _: &ShowProjectHistory, window, cx| {
            let show: Handler =
                |workspace, window, cx| open_history(workspace, Target::Project, None, window, cx);
            if_supported(workspace, show, window, cx)
        });
        workspace.register_action(|workspace, _: &ShowRecentChanges, window, cx| {
            if_supported(workspace, show_recent_changes, window, cx)
        });
        workspace.register_action(|workspace, _: &PutLabel, window, cx| {
            let show: Handler = |workspace, window, cx| {
                let project = workspace.project().clone();
                workspace.toggle_modal(window, cx, |window, cx| {
                    LabelModal::new(project, window, cx)
                });
            };
            if_supported(workspace, show, window, cx)
        });
    })
    .detach();
}

fn if_supported(
    workspace: &mut Workspace,
    handler: Handler,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if HistoryService::global(cx).supports(workspace.project().read(cx)) {
        handler(workspace, window, cx);
    } else {
        let message = "Local history works only with projects on this computer.";
        show_message(workspace, message.into(), cx);
    }
}

fn show_history(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let path = workspace
        .active_item_as::<Editor>(cx)
        .and_then(|editor| editor.read(cx).active_buffer(cx))
        .and_then(|buffer| buffer_path(&buffer, cx));
    match path {
        Some(path) => open_history(workspace, Target::File(path), None, window, cx),
        None => show_message(workspace, "Open a file to see its history.".into(), cx),
    }
}

fn show_selection_history(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match selection_target(workspace, cx) {
        Some(target) => open_history(workspace, target, None, window, cx),
        None => show_message(workspace, "Select some lines of a file first.".into(), cx),
    }
}

fn show_recent_changes(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let roots = project_roots(workspace.project().read(cx), cx);
    let searched = roots.clone();
    let entries = HistoryService::global(cx).request(move |store| store.project_history(&searched));
    cx.spawn_in(window, async move |workspace, cx| {
        let entries = entries.await.map_err(anyhow::Error::from).flatten();
        workspace.update_in(cx, |workspace, window, cx| match entries {
            Ok(entries) => {
                let delegate = RecentChanges::new(workspace.weak_handle(), entries, &roots);
                workspace.toggle_modal(window, cx, |window, cx| {
                    Picker::uniform_list(delegate, window, cx)
                });
            }
            Err(error) => show_message(
                workspace,
                format!("Can't read the local history: {error}"),
                cx,
            ),
        })
    })
    .detach();
}
