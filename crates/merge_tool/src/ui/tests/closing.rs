use super::*;
use gpui::TaskExt as _;
use workspace::SaveIntent;

const VERSIONS: [&str; 3] = ["a\nb\n", "a\nleft\n", "a\nright\n"];

fn close(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |workspace, window, cx| {
        workspace.active_pane().update(cx, |pane, cx| {
            let item = pane.active_item().expect("the merge is open").item_id();
            pane.close_item_by_id(item, SaveIntent::Close, window, cx)
                .detach_and_log_err(cx);
        });
    });
    cx.run_until_parked();
}

fn open_merges(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> usize {
    workspace.read_with(cx, |workspace, cx| {
        workspace.items_of_type::<MergeView>(cx).count()
    })
}

#[gpui::test]
async fn closes_without_asking_when_nothing_was_chosen(cx: &mut TestAppContext) {
    let (_, workspace, cx) = open_merge(VERSIONS, cx).await;
    close(&workspace, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(open_merges(&workspace, cx), 0);
}

#[gpui::test]
async fn asks_before_losing_the_choices(cx: &mut TestAppContext) {
    let (_, workspace, cx) = open_merge(VERSIONS, cx).await;
    click("accept-left-0", cx);
    close(&workspace, cx);
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(open_merges(&workspace, cx), 1);
    close(&workspace, cx);
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert_eq!(open_merges(&workspace, cx), 0);
}

#[gpui::test]
async fn confirms_before_applying_an_unfinished_merge(cx: &mut TestAppContext) {
    let (view, workspace, cx) = open_merge(VERSIONS, cx).await;
    view.update_in(cx, |view, window, cx| view.apply_and_notify(window, cx));
    cx.run_until_parked();
    let (question, _) = cx.pending_prompt().expect("asks for confirmation");
    assert_eq!(question, "Apply the merge with changes still to handle?");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| !view.applying && !view.applied));
    assert_eq!(open_merges(&workspace, cx), 1);
}

#[gpui::test]
async fn a_failed_apply_keeps_the_merge_open_and_says_why(cx: &mut TestAppContext) {
    let (view, workspace, cx) = open_merge(VERSIONS, cx).await;
    view.update_in(cx, |view, window, cx| view.apply_and_notify(window, cx));
    // The project of the test has no Git repository, so writing the result fails.
    cx.simulate_prompt_answer("Apply Anyway");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| !view.applying && !view.applied));
    assert_eq!(open_merges(&workspace, cx), 1);
    let notifications = workspace.read_with(cx, |workspace, _| workspace.notification_ids().len());
    assert_eq!(notifications, 1);
}
