use gpui::{Context, IntoElement};
use ui::prelude::*;

use super::{
    button::{outlined, primary},
    merge_view::{MergeView, MergeViewEvent},
};
use crate::domain::chunk::Side;

fn accept_all(view: &mut MergeView, side: Side, cx: &mut Context<MergeView>) {
    view.session
        .update(cx, |session, cx| session.accept_all(side, cx));
}

pub fn footer(view: &MergeView, cx: &mut Context<MergeView>) -> impl IntoElement {
    let (label, tooltip) = if view.applying {
        ("Applying…", "The merge is being written to the file")
    } else {
        (
            "Apply",
            "Write the result to the file and mark it as resolved",
        )
    };
    h_flex()
        .flex_none()
        .w_full()
        .p_3()
        .gap_2()
        .border_t_1()
        .border_color(cx.theme().colors().border_variant)
        .child(outlined(
            "accept-left",
            "Accept Left",
            "Replace the result with the left version",
            |view, _, cx| accept_all(view, Side::Left, cx),
            cx,
        ))
        .child(outlined(
            "accept-right",
            "Accept Right",
            "Replace the result with the right version",
            |view, _, cx| accept_all(view, Side::Right, cx),
            cx,
        ))
        .child(div().flex_1())
        .child(outlined(
            "cancel-merge",
            "Cancel",
            "Close without changing the file",
            |_, _, cx| cx.emit(MergeViewEvent::Close),
            cx,
        ))
        .child(primary(
            "apply-merge",
            label,
            tooltip,
            view.applying,
            |view, window, cx| view.apply_and_notify(window, cx),
            cx,
        ))
}
