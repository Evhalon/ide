use gpui::{
    AnyElement, App, Background, BoxShadow, Div, Entity, Hsla, IntoElement, Pixels, Render,
    Stateful, Styled, linear_color_stop, linear_gradient, px,
};
use ui::prelude::*;

use crate::dock::DockPosition;

const CARD_GAP: Pixels = px(8.);
/// Keeps square content clear of the card's rounded corners, which GPUI doesn't clip children to.
const CARD_PADDING: Pixels = px(6.);

pub(crate) fn root_background(cx: &App) -> Background {
    let colors = cx.theme().colors();
    // An opaque title bar would stand out against a gradient.
    if !colors.title_bar_background.is_transparent() {
        return colors.background.into();
    }
    let end = if cx.theme().appearance().is_light() {
        colors.background.blend(colors.text_accent.opacity(0.16))
    } else {
        colors.background.blend(colors.text.opacity(0.05))
    };
    linear_gradient(
        135.,
        linear_color_stop(colors.background, 0.),
        linear_color_stop(end, 1.),
    )
}

pub(crate) trait CardExt: Styled + Sized {
    fn card_padding(self) -> Self {
        self.p(CARD_PADDING)
    }

    fn card(self, background: Hsla, cx: &App) -> Self {
        let colors = cx.theme().colors();
        self.bg(colors.surface_background.blend(background))
            .rounded_2xl()
            .border_1()
            .border_color(colors.border_variant)
            .shadow(vec![
                BoxShadow::new(px(0.), px(2.), Hsla::black().opacity(0.06)).blur_radius(px(8.)),
            ])
    }
}

impl<T: Styled> CardExt for T {}

/// Styles an open dock as a card and keeps it apart from the center.
pub(crate) fn dock_card(dock: Stateful<Div>, position: DockPosition, cx: &App) -> Stateful<Div> {
    let dock = dock.card(cx.theme().colors().panel_background, cx);
    match position {
        DockPosition::Left => dock.mr(CARD_GAP),
        DockPosition::Right => dock.ml(CARD_GAP),
        DockPosition::Bottom => dock.mt(CARD_GAP),
    }
}

/// Places the panel rail next to the workspace. The outer padding lives here rather than on the
/// workspace because docks are resized relative to the workspace's bounds.
pub(crate) fn workspace_row<R: Render>(
    rail: Entity<R>,
    workspace: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_1()
        .w_full()
        .min_h_0()
        .pr(CARD_GAP)
        .pb(CARD_GAP)
        .child(rail)
        .child(workspace)
        .into_any_element()
}
