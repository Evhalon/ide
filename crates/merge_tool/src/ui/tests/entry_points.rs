use super::repository::{conflicted_repository, open_project, wait_for_conflicts, wait_for_merge};
use super::*;
use crate::{ConflictButton, OpenMergeTool};

#[gpui::test]
async fn the_editor_button_opens_the_merge_and_apply_closes_it(cx: &mut TestAppContext) {
    let root = conflicted_repository(&["a.txt"]);
    let (workspace, cx) = open_project(&root, cx).await;
    let button = workspace.update_in(cx, |workspace, window, cx| {
        let button = cx.new(|_| ConflictButton::new());
        let toolbar = workspace.active_pane().read(cx).toolbar().clone();
        toolbar.update(cx, |toolbar, cx| {
            toolbar.add_item(button.clone(), window, cx)
        });
        button
    });
    let open_file = workspace.update_in(cx, |workspace, window, cx| {
        let worktree = workspace.project().read(cx).worktrees(cx).next();
        let worktree_id = worktree.expect("the project has a folder").read(cx).id();
        workspace.open_path((worktree_id, rel_path("a.txt")), None, true, window, cx)
    });
    open_file.await.expect("the file opens");
    cx.condition(&button, |button, cx| button.conflict_count(cx) == 1)
        .await;
    cx.run_until_parked();

    click("resolve-conflicts", cx);
    let view = wait_for_merge(&workspace, cx).await;
    view.read_with(cx, |view, _| {
        assert_eq!(view.labels[0], "Changes from main");
        assert_eq!(view.labels[2], "Changes from feature");
    });
    click("accept-left-0", cx);
    click("accept-right-0", cx);
    view.update_in(cx, |view, window, cx| view.apply_and_notify(window, cx));
    cx.condition(&view, |view, _| view.applied).await;
    cx.run_until_parked();

    assert!(!cx.has_pending_prompt());
    let text = std::fs::read_to_string(root.path().join("a.txt")).expect("reads the file");
    assert_eq!(text, "a\nleft\nright\nc\n");
    workspace.read_with(cx, |workspace, cx| {
        assert_eq!(workspace.items_of_type::<MergeView>(cx).count(), 0);
        assert!(workspace.active_item_as::<editor::Editor>(cx).is_some());
    });
}

#[gpui::test]
async fn the_action_finds_the_file_with_conflicts(cx: &mut TestAppContext) {
    let root = conflicted_repository(&["a.txt"]);
    let (workspace, cx) = open_project(&root, cx).await;
    wait_for_conflicts(&workspace, 1, cx);
    cx.dispatch_action(OpenMergeTool);
    let view = wait_for_merge(&workspace, cx).await;
    assert_eq!(
        view.read_with(cx, |view, _| view.path.path.clone()),
        rel_path("a.txt").into()
    );

    // Asking again goes back to the same tab.
    cx.dispatch_action(OpenMergeTool);
    cx.run_until_parked();
    workspace.read_with(cx, |workspace, cx| {
        assert_eq!(workspace.items_of_type::<MergeView>(cx).count(), 1);
    });
}
