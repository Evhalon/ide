use gpui::{ClickEvent, Role};
use ui::prelude::*;

/// The single main action of a view: a pill with inverted colours.
pub fn primary(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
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
        .cursor_pointer()
        .hover(|style| style.opacity(0.85))
        .focus_visible(|style| style.border_color(focused_border))
        .child(
            Label::new(label)
                .size(LabelSize::Small)
                .color(Color::Custom(colors.surface_background)),
        )
        .on_click(on_click)
}
