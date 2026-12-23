use gpui::{Context, Render, Window};
use ui::prelude::*;

use super::{
    completion_banner::completion_banner, footer::footer, gutter::gutter, header::header,
    merge_view::MergeView, pane::MergePane, toolbar::toolbar,
};
use crate::domain::chunk::Side;

impl MergeView {
    fn pane(&self, pane: MergePane) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.editors[pane.index()].clone())
    }
}

impl Render for MergeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .key_context("MergeTool")
            .size_full()
            .child(toolbar(self, cx))
            .children(completion_banner(self, cx))
            .child(header(self, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_start()
                    .overflow_hidden()
                    .child(self.pane(MergePane::Left))
                    .child(gutter(self, Side::Left, window, cx))
                    .child(self.pane(MergePane::Result))
                    .child(gutter(self, Side::Right, window, cx))
                    .child(self.pane(MergePane::Right)),
            )
            .child(footer(self, cx))
    }
}
