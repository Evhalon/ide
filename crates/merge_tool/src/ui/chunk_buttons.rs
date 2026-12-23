use gpui::{ClickEvent, Context, Hsla, IntoElement, Pixels, Role, Stateful, px};
use ui::{Tooltip, prelude::*};

use super::merge_view::MergeView;
use crate::domain::chunk::Side;

/// As wide as a row of code is tall, so the icons are easy to hit.
const BUTTON_WIDTH: Pixels = px(24.);
const ICON_SIZE: Pixels = px(18.);

/// The accept and ignore buttons of a chunk, between the code of its first row and the line number.
pub fn chunk_buttons(
    chunk: usize,
    side: Side,
    top: Pixels,
    line_height: Pixels,
    cx: &mut Context<MergeView>,
) -> impl IntoElement + use<> {
    let (name, chevron) = match side {
        Side::Left => ("left", IconName::ChevronRight),
        Side::Right => ("right", IconName::ChevronLeft),
    };
    let status = cx.theme().status();
    let (success, error) = (status.success, status.error);
    let accept = flat_button(format!("accept-{name}-{chunk}"), success, cx)
        .aria_label(format!("Accept the {name} change"))
        .tooltip(Tooltip::text(format!("Accept the {name} change")))
        .child(double_chevron(chevron))
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.current_chunk = Some(chunk);
            view.session
                .update(cx, |session, cx| session.accept(chunk, side, cx));
        }));
    let ignore = flat_button(format!("ignore-{name}-{chunk}"), error, cx)
        .aria_label(format!("Ignore the {name} change"))
        .tooltip(Tooltip::text(format!("Ignore the {name} change")))
        .child(icon(IconName::Close))
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.current_chunk = Some(chunk);
            view.session
                .update(cx, |session, cx| session.ignore(chunk, side, cx));
        }));

    h_flex()
        .absolute()
        .top(top)
        .h(line_height)
        .map(|this| match side {
            Side::Left => this.left_0p5().child(ignore).child(accept),
            Side::Right => this.right_0p5().child(accept).child(ignore),
        })
}

/// A bare icon, whose background takes the colour of its action under the pointer.
fn flat_button(id: String, accent: Hsla, cx: &Context<MergeView>) -> Stateful<Div> {
    let colors = cx.theme().colors();
    let focused_border = colors.border_focused;
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(Role::Button)
        .tab_index(0)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(BUTTON_WIDTH)
        .h_full()
        .rounded_sm()
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .hover(|style| style.bg(accent.opacity(0.35)))
        .active(|style| style.opacity(0.8))
        .focus_visible(|style| style.border_color(focused_border))
}

fn double_chevron(chevron: IconName) -> impl IntoElement {
    h_flex()
        .child(icon(chevron))
        .child(div().ml(px(-10.)).child(icon(chevron)))
}

fn icon(name: IconName) -> Icon {
    Icon::new(name).size(IconSize::Custom(rems_from_px(ICON_SIZE)))
}
