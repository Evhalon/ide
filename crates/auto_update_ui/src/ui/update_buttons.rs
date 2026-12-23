use auto_update::AutoUpdateStatus;
use gpui::{ClickEvent, Role};
use ui::prelude::*;

use crate::domain::update_view::UpdateAction;

/// The single main action of the window: a pill with inverted colours.
pub fn primary(
    action: UpdateAction,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let colors = cx.theme().colors();
    let focused_border = colors.border_focused;
    div()
        .id("update-action")
        .role(Role::Button)
        .aria_label(action.label())
        .tab_index(0)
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
            Label::new(action.label())
                .size(LabelSize::Small)
                .color(Color::Custom(colors.surface_background)),
        )
        .on_click(on_click)
}

/// Opens the notes of the version on offer.
pub fn notes_link(status: &AutoUpdateStatus) -> Option<impl IntoElement> {
    let AutoUpdateStatus::Available { version } = status else {
        return None;
    };
    let url = auto_update::notes_url(version);
    Some(
        Button::new("update-notes", "What's New")
            .style(ButtonStyle::Subtle)
            .tab_index(0isize)
            .on_click(move |_, _, cx| cx.open_url(&url)),
    )
}
