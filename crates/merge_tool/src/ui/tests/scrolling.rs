use super::*;

fn scroll(view: &Entity<MergeView>, pane: MergePane, row: f64, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, window, cx| {
        view.editors[pane.index()].update(cx, |editor, cx| {
            editor.set_scroll_position(point(0., row), window, cx);
        });
    });
    cx.run_until_parked();
}

fn rows(view: &Entity<MergeView>, cx: &mut VisualTestContext) -> [f64; 3] {
    view.update(cx, |view, cx| {
        MergePane::ALL.map(|pane| {
            view.editors[pane.index()].update(cx, |editor, cx| editor.scroll_position(cx).y)
        })
    })
}

#[gpui::test]
async fn scrolling_one_pane_brings_the_others_to_the_same_code(cx: &mut TestAppContext) {
    let lines = |range: std::ops::Range<u32>| {
        range
            .map(|line| format!("line {line}\n"))
            .collect::<String>()
    };
    let base = lines(0..200);
    let left = format!("{}new\nnew\nnew\n{}", lines(0..10), lines(10..200));
    let right = format!("{}{}", lines(0..20), lines(25..200));
    let (view, _, cx) = open_merge([&base, &left, &right], cx).await;

    scroll(&view, MergePane::Left, 5., cx);
    assert_eq!(rows(&view, cx), [5., 5., 5.]);
    scroll(&view, MergePane::Left, 63.5, cx);
    assert_eq!(rows(&view, cx), [63.5, 60.5, 55.5]);
    scroll(&view, MergePane::Right, 40., cx);
    assert_eq!(rows(&view, cx), [48., 45., 40.]);
    scroll(&view, MergePane::Result, 0., cx);
    assert_eq!(rows(&view, cx), [0., 0., 0.]);
}
