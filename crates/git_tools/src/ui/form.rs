use editor::actions::{Backtab, Tab};
use gpui::{ClickEvent, Context, Entity, Role, SharedString, Window};
use ui::prelude::*;
use ui_input::InputField;

pub fn text_field(
    label: &'static str,
    placeholder: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputField> {
    cx.new(|cx| {
        InputField::new(window, cx, placeholder)
            .label(label)
            .tab_index(0)
    })
}

pub fn trimmed_text(field: &Entity<InputField>, cx: &App) -> String {
    field.read(cx).text(cx).trim().to_string()
}

pub fn show_error(field: &Entity<InputField>, error: Option<SharedString>, cx: &mut App) {
    field.update(cx, |field, cx| field.set_error(error, cx));
}

/// The surface shared by the Git dialogs.
pub fn frame(icon: IconName, title: &'static str, cx: &App) -> Div {
    v_flex()
        .elevation_3(cx)
        .rounded_2xl()
        .w(rems(34.))
        .p_6()
        .gap_4()
        .capture_action(|_: &Tab, window, cx| {
            window.focus_next(cx);
            cx.stop_propagation();
        })
        .capture_action(|_: &Backtab, window, cx| {
            window.focus_prev(cx);
            cx.stop_propagation();
        })
        .child(
            h_flex()
                .gap_2()
                .child(Icon::new(icon).color(Color::Muted))
                .child(Headline::new(title).size(HeadlineSize::Small)),
        )
}

pub fn error_text(error: &SharedString) -> Label {
    Label::new(error.clone())
        .size(LabelSize::Small)
        .color(Color::Error)
}

/// The single main action of a dialog, with inverted colours.
pub fn primary_button<V: 'static>(
    label: &'static str,
    is_busy: bool,
    cx: &mut Context<V>,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let colors = cx.theme().colors();
    let focused_border = colors.border_focused;
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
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
        .map(|this| {
            if is_busy {
                this.opacity(0.5).cursor_not_allowed()
            } else {
                this.cursor_pointer()
                    .hover(|style| style.opacity(0.85))
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        on_click(view, window, cx)
                    }))
            }
        })
        .into_any_element()
}

pub fn secondary_button<V: 'static>(
    label: &'static str,
    cx: &mut Context<V>,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Button {
    Button::new(label, label)
        .style(ButtonStyle::OutlinedGhost)
        .tab_index(0isize)
        .on_click(cx.listener(move |view, _, window, cx| on_click(view, window, cx)))
}
