use editor::Editor;
use gpui::{Entity, TestAppContext, VisualTestContext};
use language::Point;
use menu::SelectNext;
use settings::DiffViewStyle;
use util::test::TempTree;
use workspace::MultiWorkspace;
use zed_actions::git_tools::ShowHistoryForSelection;

use super::{Diff, History, LineHistoryView};
use crate::infrastructure::git_tests::{commit, repository};

/// Selects the second line of a file that has a commit on another line and an unsaved edit.
async fn open_history(
    selected: Point,
    cx: &mut TestAppContext,
) -> (TempTree, Entity<LineHistoryView>, &mut VisualTestContext) {
    let (root, project, _) = repository(cx).await;
    commit(root.path(), "a\nmain\nother\n", "third");
    cx.update(|cx| {
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        crate::init(cx);
    });
    let (window, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
    let workspace = window.read_with(cx, |window, _| window.workspace().clone());
    let open = workspace.update_in(cx, |workspace, window, cx| {
        let path = project
            .read(cx)
            .find_project_path(root.path().join("a.txt"), cx);
        workspace.open_path(path.expect("is in the project"), None, true, window, cx)
    });
    let item = open.await.expect("opens the file");
    let editor = cx.update(|_, cx| item.act_as::<Editor>(cx).expect("is an editor"));
    editor.update_in(cx, |editor, window, cx| {
        editor.set_text("new\na\nmain\nother\n", window, cx);
        editor.change_selections(Default::default(), window, cx, |selections| {
            selections.select_ranges([selected..selected]);
        });
    });
    cx.run_until_parked();
    cx.dispatch_action(ShowHistoryForSelection);
    let view = workspace.read_with(cx, |workspace, cx| {
        let view = workspace.active_item_as::<LineHistoryView>(cx);
        view.expect("the history is open")
    });
    let loading = view.update(cx, |view, _| {
        std::mem::replace(&mut view._load_task, gpui::Task::ready(()))
    });
    loading.await;
    wait_for_diff(&view, cx).await;
    (root, view, cx)
}

async fn wait_for_diff(view: &Entity<LineHistoryView>, cx: &mut VisualTestContext) {
    let showing = view.update(cx, |view, _| {
        std::mem::replace(&mut view.show_task, gpui::Task::ready(()))
    });
    showing.await;
    cx.run_until_parked();
}

fn subjects(view: &Entity<LineHistoryView>, cx: &VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, _| {
        let list = view.list().expect("is loaded");
        let revisions = (0..list.len()).filter_map(|row| list.get(row));
        revisions.map(|each| each.subject.clone()).collect()
    })
}

/// The selected row, its message, and the text of the difference with the removed lines.
fn shown(view: &Entity<LineHistoryView>, cx: &mut VisualTestContext) -> (usize, String, String) {
    view.update(cx, |view, cx| {
        let Diff::Shown { pane, .. } = &view.diff else {
            panic!("the difference isn't shown");
        };
        let right = pane.editor.read(cx).rhs_editor().read(cx).text(cx);
        let row = view.list().expect("is loaded").selected_row();
        (row, view.message_editor.read(cx).text(cx), right)
    })
}

#[gpui::test]
async fn arrows_change_the_difference(cx: &mut TestAppContext) {
    let (_root, view, cx) = open_history(Point::new(2, 0), cx).await;
    assert_eq!(subjects(&view, cx), ["second", "first"]);
    view.update_in(cx, |view, window, cx| {
        view.set_style(DiffViewStyle::Unified, window, cx)
    });
    cx.run_until_parked();
    let first = shown(&view, cx);
    assert_eq!(first, (0, "second".into(), "b\nmain".into()));

    cx.dispatch_action(SelectNext);
    wait_for_diff(&view, cx).await;
    assert_eq!(shown(&view, cx), (1, "first".into(), "b".into()));
}

#[gpui::test]
async fn splits_the_two_revisions(cx: &mut TestAppContext) {
    let (_root, view, cx) = open_history(Point::new(2, 0), cx).await;
    view.update_in(cx, |view, window, cx| {
        view.set_style(DiffViewStyle::Split, window, cx);
        view.toggle_collapsed(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(shown(&view, cx).2, "main");
    view.read_with(cx, |view, cx| {
        let Diff::Shown { pane, texts } = &view.diff else {
            panic!("the difference isn't shown");
        };
        assert_eq!(texts.rows, Some(1..2), "keeps the original line numbers");
        let left = pane.editor.read(cx).lhs_editor().expect("is split");
        assert_eq!(left.read(cx).text(cx), "b");
    });
}

#[gpui::test]
async fn changes_only_hides_the_other_revisions(cx: &mut TestAppContext) {
    let (_root, view, cx) = open_history(Point::new(2, 0), cx).await;
    view.update_in(cx, |view, window, cx| {
        view.set_changes_only(false, window, cx);
        view.select(0, window, cx);
    });
    wait_for_diff(&view, cx).await;
    assert_eq!(subjects(&view, cx), ["third", "second", "first"]);
    assert_eq!(shown(&view, cx), (0, "third".into(), "main".into()));
    view.update_in(cx, |view, window, cx| {
        view.set_changes_only(true, window, cx)
    });
    wait_for_diff(&view, cx).await;
    assert_eq!(subjects(&view, cx), ["second", "first"]);
}

#[gpui::test]
async fn explains_why_new_lines_have_no_history(cx: &mut TestAppContext) {
    let (_root, view, cx) = open_history(Point::new(0, 0), cx).await;
    view.read_with(cx, |view, _| match &view.history {
        History::Failed(error) => assert!(error.contains("aren't committed yet"), "{error}"),
        _ => panic!("the history should be missing"),
    });
}
