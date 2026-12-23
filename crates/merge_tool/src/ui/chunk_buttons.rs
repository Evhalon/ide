use gpui::{ClickEvent, Context, Hsla, IntoElement, Pixels, Role, Stateful, px};
use ui::{Tooltip, prelude::*};

use super::merge_view::MergeView;
use crate::domain::chunk::Side;

/// A little taller than a row of code: easy to hit, and changes rarely start on adjacent rows.
const BUTTON_SIZE: Pixels = px(26.);

/// The accept and ignore buttons of a chunk, in the middle of the gutter next to its first row.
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
    let accept = round_button(format!("accept-{name}-{chunk}"), success, cx)
        .aria_label(format!("Accept the {name} change"))
        .tooltip(Tooltip::text(format!("Accept the {name} change")))
        .child(double_chevron(chevron))
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.current_chunk = Some(chunk);
            view.session
                .update(cx, |session, cx| session.accept(chunk, side, cx));
        }));
    let ignore = round_button(format!("ignore-{name}-{chunk}"), error, cx)
        .aria_label(format!("Ignore the {name} change"))
        .tooltip(Tooltip::text(format!("Ignore the {name} change")))
        .child(Icon::new(IconName::Close).size(IconSize::Medium))
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.current_chunk = Some(chunk);
            view.session
                .update(cx, |session, cx| session.ignore(chunk, side, cx));
        }));

    h_flex()
        .absolute()
        .top(top)
        .h(line_height)
        .w_full()
        .justify_center()
        .gap_1p5()
        .map(|this| match side {
            Side::Left => this.child(ignore).child(accept),
            Side::Right => this.child(accept).child(ignore),
        })
}

/// A small raised circle that takes the colour of its action under the pointer.
fn round_button(id: String, accent: Hsla, cx: &Context<MergeView>) -> Stateful<Div> {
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
        .size(BUTTON_SIZE)
        .rounded_full()
        .border_1()
        .border_color(colors.border)
        .bg(colors.elevated_surface_background)
        .cursor_pointer()
        .hover(|style| style.bg(accent.opacity(0.35)).border_color(accent))
        .active(|style| style.opacity(0.8))
        .focus_visible(|style| style.border_color(focused_border))
}

fn double_chevron(chevron: IconName) -> impl IntoElement {
    h_flex()
        .child(Icon::new(chevron).size(IconSize::Medium))
        .child(
            div()
                .ml(px(-10.))
                .child(Icon::new(chevron).size(IconSize::Medium)),
        )
}
