use gpui::{Context, IntoElement};
use ui::prelude::*;

use super::{gutter::GUTTER_WIDTH, merge_view::MergeView, pane::MergePane};

fn label(view: &MergeView, pane: MergePane) -> impl IntoElement {
    h_flex()
        .flex_1()
        .min_w_0()
        .px_3()
        .gap_1p5()
        .when(pane != MergePane::Result, |this| {
            this.child(
                Icon::new(IconName::FileLock)
                    .size(IconSize::Small)
                    .color(Color::Muted),
            )
        })
        .child(
            Label::new(view.labels[pane.index()].clone())
                .size(LabelSize::Small)
                .truncate(),
        )
}

/// The names of the three panes. The lock marks the ones that can't be edited.
pub fn header(view: &MergeView, cx: &mut Context<MergeView>) -> impl IntoElement {
    h_flex()
        .flex_none()
        .w_full()
        .py_1p5()
        .border_b_1()
        .border_color(cx.theme().colors().border_variant)
        .child(label(view, MergePane::Left))
        .child(div().flex_none().w(GUTTER_WIDTH))
        .child(label(view, MergePane::Result))
        .child(div().flex_none().w(GUTTER_WIDTH))
        .child(label(view, MergePane::Right))
}
