use super::repository::{
    conflicted_repository, open_project, wait_for_conflicts, wait_for_merge, wait_until,
};
use super::*;
use crate::OpenMergeTool;

#[gpui::test]
async fn the_banner_follows_the_choices(cx: &mut TestAppContext) {
    let (view, _, cx) = open_merge(["a\nb\n", "a\nleft\n", "a\nright\n"], cx).await;
    assert!(cx.debug_bounds("merge-completed").is_none());
    click("accept-left-0", cx);
    assert!(cx.debug_bounds("merge-completed").is_none());
    click("ignore-right-0", cx);
    assert!(cx.debug_bounds("merge-completed").is_some());

    view.update_in(cx, |view, window, cx| {
        view.editors[MergePane::Result.index()].update(cx, |editor, cx| {
            editor.undo(&editor::actions::Undo, window, cx)
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("merge-completed").is_none());
}

#[gpui::test]
async fn applying_goes_to_the_next_file_with_conflicts(cx: &mut TestAppContext) {
    let root = conflicted_repository(&["a.txt", "b.txt"]);
    let (workspace, cx) = open_project(&root, cx).await;
    wait_for_conflicts(&workspace, 2, cx);
    cx.dispatch_action(OpenMergeTool);
    let first = wait_for_merge(&workspace, cx);
    assert_eq!(
        first.read_with(cx, |view, _| view.path.path.clone()),
        rel_path("a.txt").into()
    );
    click("accept-left-0", cx);
    click("ignore-right-0", cx);
    click("apply-completed", cx);

    wait_until("the next file", cx, |cx| {
        workspace.read_with(cx, |workspace, cx| {
            workspace
                .active_item_as::<MergeView>(cx)
                .is_some_and(|view| view.read(cx).path.path.as_unix_str() == "b.txt")
        })
    });
    assert!(first.read_with(cx, |view, _| view.applied));
    wait_for_conflicts(&workspace, 1, cx);
    let text = std::fs::read_to_string(root.path().join("a.txt")).expect("reads the file");
    assert_eq!(text, "a\nleft\nc\n");
}
