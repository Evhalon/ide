use super::*;

/// The left side changes `b`, both sides change `d` in different ways.
const VERSIONS: [&str; 3] = [
    "a\nb\nc\nd\ne\n",
    "a\nB\nc\nleft\ne\n",
    "a\nb\nc\nright\ne\n",
];

#[gpui::test]
async fn shows_the_three_versions(cx: &mut TestAppContext) {
    let (view, _, cx) = open_merge(VERSIONS, cx).await;
    view.read_with(cx, |view, cx| {
        assert_eq!(view.tab_content_text(0, cx), "Merge: Book.java");
        assert_eq!(view.labels[0], "Changes from main");
        assert_eq!(view.labels[2], "Changes from feature");
        let texts = MergePane::ALL.map(|pane| view.editors[pane.index()].read(cx).text(cx));
        assert_eq!(texts, [VERSIONS[1], VERSIONS[0], VERSIONS[2]]);
        let read_only =
            MergePane::ALL.map(|pane| view.editors[pane.index()].read(cx).read_only(cx));
        assert_eq!(read_only, [true, false, true]);
        assert!(!view.is_dirty(cx));
    });
    // Only the left side changed the first chunk.
    assert!(cx.debug_bounds("accept-left-0").is_some());
    assert!(cx.debug_bounds("accept-right-0").is_none());
}

#[gpui::test]
async fn the_arrow_accepts_a_change_and_disappears(cx: &mut TestAppContext) {
    let (view, _, cx) = open_merge(VERSIONS, cx).await;
    click("accept-left-0", cx);
    assert_eq!(result_text(&view, cx), "a\nB\nc\nd\ne\n");
    assert_eq!(decision(&view, 0, Side::Left, cx), Decision::Accepted);
    assert!(cx.debug_bounds("accept-left-0").is_none());
    assert!(view.read_with(cx, |view, cx| view.is_dirty(cx)));
}

#[gpui::test]
async fn a_conflict_keeps_its_other_side_until_it_is_handled(cx: &mut TestAppContext) {
    let (view, _, cx) = open_merge(VERSIONS, cx).await;
    click("ignore-left-1", cx);
    assert_eq!(decision(&view, 1, Side::Left, cx), Decision::Ignored);
    assert!(cx.debug_bounds("accept-left-1").is_none());
    click("accept-right-1", cx);
    assert_eq!(result_text(&view, cx), "a\nb\nc\nright\ne\n");
}

#[gpui::test]
async fn the_arrows_visit_the_chunks_still_to_handle(cx: &mut TestAppContext) {
    let (view, _, cx) = open_merge(VERSIONS, cx).await;
    let go = |forward, cx: &mut VisualTestContext| {
        view.update_in(cx, |view, window, cx| {
            view.go_to_chunk(forward, window, cx);
            view.current_chunk
        })
    };
    assert_eq!(view.read_with(cx, |view, _| view.current_chunk), Some(0));
    assert_eq!(go(true, cx), Some(1));
    assert_eq!(go(true, cx), Some(0), "starts over at the end");
    assert_eq!(go(false, cx), Some(1));
    click("accept-left-0", cx);
    assert_eq!(go(true, cx), Some(1), "skips what is handled");
}
