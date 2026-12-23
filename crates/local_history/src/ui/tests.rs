use std::path::Path;

use editor::Editor;
use gpui::{Entity, TestAppContext, VisualTestContext};
use language::Buffer;
use project::{FakeFs, Project};
use serde_json::json;
use settings::SettingsStore;
use util::path;
use workspace::{MultiWorkspace, Workspace};
use zed_actions::local_history::{ShowHistory, ShowHistoryForSelection, ShowProjectHistory};

use super::history_view::HistoryView;
use crate::{application::service::HistoryService, domain::entry::EntryKind};

/// A project on a fake file system with its history in a temporary folder.
async fn open_project<'a>(
    history: &Path,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Project>,
    Entity<Workspace>,
    &'a mut VisualTestContext,
) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        let service = HistoryService::new(history.to_path_buf(), true, cx);
        crate::init_with_service(service, cx);
    });
    let fs = FakeFs::new(cx.executor());
    let files = json!({
        ".git": {},
        ".gitignore": "ignored.txt",
        ".env": "SECRET=1\n",
        "ignored.txt": "one\n",
        "a.txt": "one\nsame\n",
    });
    fs.insert_tree(path!("/project"), files).await;
    let project = Project::test(fs, [path!("/project").as_ref()], cx).await;
    let (window, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
    let workspace = window.read_with(cx, |window, _| window.workspace().clone());
    cx.run_until_parked();
    (project, workspace, cx)
}

async fn open_and_save(
    path: &str,
    text: &str,
    (project, workspace): (&Entity<Project>, &Entity<Workspace>),
    cx: &mut VisualTestContext,
) -> Entity<Buffer> {
    let open = workspace.update_in(cx, |workspace, window, cx| {
        let path = project.read(cx).find_project_path(path, cx);
        workspace.open_path(path.expect("is in the project"), None, true, window, cx)
    });
    let item = open.await.expect("opens the file");
    let buffer = cx.update(|_, cx| {
        let editor = item.act_as::<Editor>(cx).expect("is an editor");
        editor.read(cx).active_buffer(cx).expect("has a buffer")
    });
    buffer.update(cx, |buffer, cx| buffer.set_text(text, cx));
    let save = project.update(cx, |project, cx| project.save_buffer(buffer.clone(), cx));
    save.await.expect("saves the file");
    cx.run_until_parked();
    buffer
}

fn active_history(
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestContext,
) -> Entity<HistoryView> {
    cx.run_until_parked();
    workspace.read_with(cx, |workspace, cx| {
        let view = workspace.active_item_as::<HistoryView>(cx);
        view.expect("the history is open")
    })
}

fn kinds(view: &Entity<HistoryView>, cx: &VisualTestContext) -> Vec<EntryKind> {
    view.read_with(cx, |view, _| {
        view.rows.iter().map(|row| row.entry.kind).collect()
    })
}

#[gpui::test]
async fn restores_the_content_before_the_first_save(cx: &mut TestAppContext) {
    let history = tempfile::tempdir().expect("creates a folder");
    let (project, workspace, cx) = open_project(history.path(), cx).await;
    let file = path!("/project/a.txt");
    let buffer = open_and_save(file, "two\nsame\n", (&project, &workspace), cx).await;

    cx.dispatch_action(ShowHistory);
    let view = active_history(&workspace, cx);
    assert_eq!(kinds(&view, cx), [EntryKind::Saved, EntryKind::Original]);

    view.update_in(cx, |view, window, cx| view.select(1, window, cx));
    cx.run_until_parked();
    view.update_in(cx, |view, window, cx| {
        let shown = view.shown.as_ref().expect("shows the version");
        assert_eq!(shown.content, "one\nsame\n");
        view.restore(window, cx);
    });
    cx.run_until_parked();
    buffer.update(cx, |buffer, cx| {
        assert_eq!(buffer.text(), "one\nsame\n");
        assert!(buffer.is_dirty(), "restoring doesn't save");
        buffer.undo(cx);
        assert_eq!(buffer.text(), "two\nsame\n");
    });
}

#[gpui::test]
async fn a_selection_shows_only_the_versions_that_changed_it(cx: &mut TestAppContext) {
    let history = tempfile::tempdir().expect("creates a folder");
    let (project, workspace, cx) = open_project(history.path(), cx).await;
    let file = path!("/project/a.txt");
    open_and_save(file, "two\nsame\n", (&project, &workspace), cx).await;
    open_and_save(file, "two\nother\n", (&project, &workspace), cx).await;
    let editor = workspace.read_with(cx, |workspace, cx| {
        let editor = workspace.active_item_as::<Editor>(cx);
        editor.expect("the file is open")
    });
    editor.update_in(cx, |editor, window, cx| {
        editor.move_to_beginning(&Default::default(), window, cx);
    });

    cx.dispatch_action(ShowHistoryForSelection);
    let view = active_history(&workspace, cx);
    assert_eq!(kinds(&view, cx), [EntryKind::Saved, EntryKind::Original]);
    view.read_with(cx, |view, _| {
        let row = view.rows.first().expect("has a version");
        assert_eq!(row.rows, Some(0..1));
    });
}

#[gpui::test]
async fn never_records_private_and_ignored_files(cx: &mut TestAppContext) {
    let history = tempfile::tempdir().expect("creates a folder");
    let (project, workspace, cx) = open_project(history.path(), cx).await;
    for file in [path!("/project/.env"), path!("/project/ignored.txt")] {
        open_and_save(file, "changed\n", (&project, &workspace), cx).await;
    }
    cx.dispatch_action(ShowProjectHistory);
    let view = active_history(&workspace, cx);
    assert!(kinds(&view, cx).is_empty());
}
