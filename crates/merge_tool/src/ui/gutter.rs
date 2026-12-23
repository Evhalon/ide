use std::ops::Range;

use gpui::{Context, IntoElement, Pixels, Window, px};
use ui::prelude::*;

use super::{
    chunk_buttons::chunk_buttons,
    chunk_tone::ChunkTone,
    connectors::{Connector, connectors, visible},
    line_numbers::line_numbers,
    merge_view::MergeView,
    pane::MergePane,
    scroll_sync::display_row,
};
use crate::domain::chunk::Side;

/// Holds the buttons and the line numbers of a side.
const COLUMN_WIDTH: Pixels = px(100.);
/// Holds the shapes that join a side to the result.
const RIBBON_WIDTH: Pixels = px(24.);
pub const GUTTER_WIDTH: Pixels = px(124.);

/// The heights at which a pane shows some rows, relative to its top.
fn heights(
    view: &MergeView,
    pane: MergePane,
    rows: Vec<Range<u32>>,
    line_height: Pixels,
    cx: &mut Context<MergeView>,
) -> Vec<Range<Pixels>> {
    view.editors[pane.index()].update(cx, |editor, cx| {
        let snapshot = editor.display_snapshot(cx);
        let scroll = editor.scroll_position(cx).y;
        let height =
            |row: u32| line_height * (display_row(f64::from(row), &snapshot) - scroll) as f32;
        rows.into_iter()
            .map(|rows| height(rows.start)..height(rows.end))
            .collect()
    })
}

/// The strip between a side and the result: buttons and line numbers next to the side's code, then
/// the shapes that lead to the result.
pub fn gutter(
    view: &MergeView,
    side: Side,
    window: &mut Window,
    cx: &mut Context<MergeView>,
) -> impl IntoElement {
    let line_height = view.editors[MergePane::Result.index()].update(cx, |editor, cx| {
        editor
            .style(cx)
            .text
            .line_height_in_pixels(window.rem_size())
    });
    let rows = view.chunk_rows(cx);
    let session = view.session.read(cx);
    let tones = (0..rows.len())
        .filter_map(|chunk| Some((chunk, ChunkTone::of_side(session, chunk, side)?)))
        .collect::<Vec<_>>();
    let rows_in = |pane: MergePane| {
        tones
            .iter()
            .map(|(chunk, _)| rows[*chunk].in_pane(pane).clone())
            .collect::<Vec<_>>()
    };
    let result = MergePane::Result;
    let side_heights = heights(view, side.into(), rows_in(side.into()), line_height, cx);
    let result_heights = heights(view, result, rows_in(result), line_height, cx);

    let mut column = div().relative().flex_none().w(COLUMN_WIDTH).h_full();
    let mut shapes = Vec::new();
    let mut buttons = Vec::new();
    for (((chunk, tone), side_height), result_height) in
        tones.into_iter().zip(side_heights).zip(result_heights)
    {
        let color = tone.color()(cx);
        let top = side_height.start;
        let is_visible = top > -line_height && top < window.viewport_size().height;
        if tone != ChunkTone::Handled && is_visible {
            buttons.push(chunk_buttons(chunk, side, top, line_height, cx));
        }
        let band = visible(&side_height);
        column = column.child(
            div()
                .absolute()
                .top(band.start)
                .h(band.end - band.start)
                .w_full()
                .bg(color),
        );
        let (left, right) = match side {
            Side::Left => (side_height, result_height),
            Side::Right => (result_height, side_height),
        };
        shapes.push(Connector { left, right, color });
    }
    let column = column
        .child(line_numbers(view, side, line_height, window, cx))
        .children(buttons);
    let ribbon = div()
        .relative()
        .flex_none()
        .w(RIBBON_WIDTH)
        .h_full()
        .child(connectors(shapes));

    div()
        .flex()
        .flex_none()
        .w(GUTTER_WIDTH)
        .h_full()
        .overflow_hidden()
        .map(|this| match side {
            Side::Left => this.child(column).child(ribbon),
            Side::Right => this.child(ribbon).child(column),
        })
}
