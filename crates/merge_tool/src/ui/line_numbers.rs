use editor::display_map::DisplayRow;
use gpui::{Context, IntoElement, Pixels, Window, px};
use ui::prelude::*;

use super::{merge_view::MergeView, pane::MergePane};
use crate::domain::chunk::Side;

const NUMBERS_WIDTH: Pixels = px(44.);

/// The line numbers of a side, on the edge that faces the result. The editor can only draw its own
/// on the left of the code.
pub fn line_numbers(
    view: &MergeView,
    side: Side,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut Context<MergeView>,
) -> impl IntoElement {
    let count = (window.viewport_size().height / line_height).ceil() as usize + 1;
    let pane = MergePane::from(side);
    let (first, scroll, numbers, text) = view.editors[pane.index()].update(cx, |editor, cx| {
        let snapshot = editor.display_snapshot(cx);
        let scroll = editor.scroll_position(cx).y;
        let first = scroll.max(0.).floor();
        let numbers = snapshot
            .row_infos(DisplayRow(first as u32))
            .take(count)
            .map(|info| info.buffer_row)
            .collect::<Vec<_>>();
        (first, scroll, numbers, editor.style(cx).text.clone())
    });
    let color = cx.theme().colors().editor_line_number;
    let rows = numbers.into_iter().enumerate().filter_map(|(index, row)| {
        let top = line_height * (first + index as f64 - scroll) as f32;
        let number = SharedString::from((row? + 1).to_string());
        Some(
            div()
                .absolute()
                .top(top)
                .h(line_height)
                .w_full()
                .text_right()
                .child(number),
        )
    });

    div()
        .absolute()
        .top_0()
        .map(|this| match side {
            Side::Left => this.right_1p5(),
            Side::Right => this.left_0(),
        })
        .w(NUMBERS_WIDTH)
        .h_full()
        .font(text.font())
        .text_size(text.font_size)
        .line_height(line_height)
        .text_color(color)
        .children(rows)
}
