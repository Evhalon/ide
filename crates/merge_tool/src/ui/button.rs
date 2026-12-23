use gpui::{ClickEvent, Context, ElementId, Role, Window};
use ui::{Tooltip, prelude::*};

use super::merge_view::MergeView;

pub type ClickHandler = fn(&mut MergeView, &mut Window, &mut Context<MergeView>);

/// An outlined pill whose tooltip says what it does.
pub fn outlined(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    on_click: ClickHandler,
    cx: &mut Context<MergeView>,
) -> Button {
    Button::new(id, label)
        .style(ButtonStyle::OutlinedGhost)
        .tab_index(0isize)
        .tooltip(Tooltip::text(tooltip))
        .on_click(cx.listener(move |view, _, window, cx| on_click(view, window, cx)))
}

/// The single main action of the view, with inverted colours.
pub fn primary(
    id: impl Into<ElementId>,
    label: &'static str,
    tooltip: &'static str,
    disabled: bool,
    on_click: ClickHandler,
    cx: &mut Context<MergeView>,
) -> impl IntoElement {
    let colors = cx.theme().colors();
    let focused_border = colors.border_focused;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .flex_none()
        .px_4()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(colors.border_transparent)
        .bg(colors.text)
        .focus_visible(|style| style.border_color(focused_border))
        .child(
            Label::new(label)
                .size(LabelSize::Small)
                .color(Color::Custom(colors.surface_background)),
        )
        .tooltip(Tooltip::text(tooltip))
        .map(|this| {
            if disabled {
                this.opacity(0.5).cursor_not_allowed()
            } else {
                this.cursor_pointer()
                    .hover(|style| style.opacity(0.85))
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        on_click(view, window, cx)
                    }))
            }
        })
}
