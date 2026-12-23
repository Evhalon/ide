//! Opt-in "glass palette" look for a picker: large radius, soft gradient, deep
//! shadow and a tall search field. Pickers that don't call [`Picker::palette`]
//! keep the standard modal look.

use std::sync::Arc;

use gpui::{Background, BoxShadow, Hsla, linear_color_stop, linear_gradient};
use ui::{Tooltip, prelude::*, utils::WithRemSize};
use ui_input::ErasedEditor;

use crate::{Picker, PickerDelegate};

const RADIUS: Pixels = px(20.);
/// Keeps square content, such as an opaque preview editor, clear of the rounded
/// corners, which GPUI doesn't clip children to.
pub(crate) const CONTENT_INSET: Pixels = px(6.);
/// The shared query editor has a fixed font size in rems, so the only way to
/// enlarge its text is to enlarge the rem it is measured against.
const QUERY_TEXT_SCALE: f32 = 1.25;

impl<D: PickerDelegate> Picker<D> {
    /// Presents the picker as a floating glass palette. Meant for pickers with
    /// the editor at the start; row styling stays up to the delegate.
    pub fn palette(mut self) -> Self {
        self.palette = true;
        self
    }

    /// The color of the thin lines dividing the picker's sections. The theme's
    /// `border_variant` can match the palette's gradient, so it isn't used there.
    pub(crate) fn hairline_color(&self, cx: &App) -> Hsla {
        let colors = cx.theme().colors();
        if self.palette {
            colors.text.opacity(0.1)
        } else {
            colors.border_variant
        }
    }

    pub(super) fn render_palette_editor(
        &self,
        editor: &Arc<dyn ErasedEditor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        v_flex()
            .flex_none()
            .child(
                h_flex()
                    .h(rems(3.75))
                    .px_5()
                    .gap_3()
                    .overflow_hidden()
                    .child(
                        Icon::new(IconName::MagnifyingGlass)
                            .size(IconSize::Custom(rems(1.125)))
                            .color(Color::Muted),
                    )
                    .child(
                        WithRemSize::new(window.rem_size() * QUERY_TEXT_SCALE)
                            .flex_1()
                            .min_w_0()
                            .child(editor.render(window, cx)),
                    )
                    .children(self.delegate.searchbar_trailer(window, cx))
                    .when(self.delegate.supports_multi_select(), |this| {
                        this.child(self.render_multi_select_toggle(cx))
                    })
                    .child(self.render_submit_button(cx)),
            )
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h_px()
                    .bg(self.hairline_color(cx)),
            )
    }

    fn render_submit_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text_color = cx.theme().colors().text;
        div()
            .flex_none()
            .rounded_full()
            .bg(text_color.opacity(0.08))
            .child(
                IconButton::new("picker-palette-submit", IconName::ArrowUp)
                    .size(ButtonSize::Large)
                    .hover_background(text_color.opacity(0.1))
                    .disabled(self.delegate.match_count() == 0)
                    .aria_label("Open Selected")
                    .tooltip(|_window, cx| Tooltip::for_action("Open Selected", &menu::Confirm, cx))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(menu::Confirm), cx);
                    }),
            )
    }
}

pub(super) fn surface(container: Div, cx: &App) -> Div {
    let colors = cx.theme().colors();
    let is_light = cx.theme().appearance().is_light();
    let (deep_shadow, near_shadow) = if is_light { (0.2, 0.08) } else { (0.5, 0.3) };
    container
        .bg(gradient(cx))
        .rounded(RADIUS)
        .border_1()
        .border_color(colors.text.opacity(0.14))
        .shadow(vec![
            BoxShadow::new(px(0.), px(24.), Hsla::black().opacity(deep_shadow))
                .blur_radius(px(64.)),
            BoxShadow::new(px(0.), px(4.), Hsla::black().opacity(near_shadow)).blur_radius(px(12.)),
        ])
}

/// GPUI can't blur what is behind an element, so the surface stays almost
/// opaque: more transparency would let the code underneath disturb the text.
fn gradient(cx: &App) -> Background {
    let colors = cx.theme().colors();
    let elevated = colors.elevated_surface_background;
    let (top, bottom) = if cx.theme().appearance().is_light() {
        (elevated, elevated.blend(colors.background.opacity(0.35)))
    } else {
        (
            elevated.blend(colors.text.opacity(0.03)),
            elevated.blend(colors.surface_background),
        )
    };
    linear_gradient(
        180.,
        linear_color_stop(top.opacity(0.98), 0.),
        linear_color_stop(bottom.opacity(0.95), 1.),
    )
}
