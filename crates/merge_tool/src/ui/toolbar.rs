use gpui::{Context, IntoElement};
use ui::{Divider, Tooltip, prelude::*};

use super::{
    button::{ClickHandler, outlined},
    merge_view::MergeView,
    summary::summary,
};
use crate::domain::chunk::Side;

fn arrow(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    disabled: bool,
    on_click: ClickHandler,
    cx: &mut Context<MergeView>,
) -> IconButton {
    IconButton::new(id, icon)
        .icon_size(IconSize::Small)
        .disabled(disabled)
        .aria_label(label)
        .tab_index(0isize)
        .tooltip(Tooltip::text(label))
        .on_click(cx.listener(move |view, _, window, cx| on_click(view, window, cx)))
}

fn apply_non_conflicting(view: &mut MergeView, side: Option<Side>, cx: &mut Context<MergeView>) {
    view.session
        .update(cx, |session, cx| session.apply_non_conflicting(side, cx));
}

pub fn toolbar(view: &MergeView, cx: &mut Context<MergeView>) -> impl IntoElement {
    let remaining = view.session.read(cx).remaining();
    let simple_conflicts = view.session.read(cx).simple_conflicts(cx);
    let (changes, conflicts) = remaining;
    let nothing_left = remaining == (0, 0);
    let previous: ClickHandler = |view, window, cx| view.go_to_chunk(false, window, cx);
    let next: ClickHandler = |view, window, cx| view.go_to_chunk(true, window, cx);
    h_flex()
        .flex_none()
        .w_full()
        .px_3()
        .py_2()
        .gap_2()
        .border_b_1()
        .border_color(cx.theme().colors().border_variant)
        .child(arrow(
            "previous-change",
            IconName::ArrowUp,
            "Previous change",
            nothing_left,
            previous,
            cx,
        ))
        .child(arrow(
            "next-change",
            IconName::ArrowDown,
            "Next change",
            nothing_left,
            next,
            cx,
        ))
        .child(Divider::vertical())
        .child(
            Label::new("Apply non-conflicting changes:")
                .size(LabelSize::Small)
                .color(Color::Muted)
                .truncate(),
        )
        .child(
            outlined(
                "apply-left",
                "» Left",
                "Take every change of the left branch that doesn't conflict",
                |view, _, cx| apply_non_conflicting(view, Some(Side::Left), cx),
                cx,
            )
            .aria_label("Apply non-conflicting changes from the left")
            .disabled(changes == 0),
        )
        .child(
            outlined(
                "apply-all",
                "All",
                "Take every change that doesn't conflict, from both branches",
                |view, _, cx| apply_non_conflicting(view, None, cx),
                cx,
            )
            .aria_label("Apply all non-conflicting changes")
            .disabled(changes == 0),
        )
        .child(
            outlined(
                "apply-right",
                "Right «",
                "Take every change of the right branch that doesn't conflict",
                |view, _, cx| apply_non_conflicting(view, Some(Side::Right), cx),
                cx,
            )
            .aria_label("Apply non-conflicting changes from the right")
            .disabled(changes == 0),
        )
        .child(Divider::vertical())
        .child(
            outlined(
                "resolve-simple",
                "Resolve simple conflicts",
                "Join the conflicts where the two branches changed different words",
                |view, _, cx| {
                    view.session
                        .update(cx, |session, cx| session.resolve_simple_conflicts(cx))
                },
                cx,
            )
            .start_icon(Icon::new(IconName::BoltOutlined).size(IconSize::Small))
            .disabled(simple_conflicts == 0),
        )
        .child(div().flex_1())
        .child(
            Label::new(summary(remaining))
                .size(LabelSize::Small)
                .single_line()
                .color(if conflicts > 0 {
                    Color::Error
                } else {
                    Color::Muted
                }),
        )
}
