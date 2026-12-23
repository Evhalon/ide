use gpui::{ClickEvent, Context, DismissEvent, SharedString, Window};
use menu::{Cancel, Confirm};
use ui::{ToggleButtonGroup, ToggleButtonGroupStyle, ToggleButtonSimple, prelude::*};

use super::{form, reset_modal::ResetModal};
use crate::domain::reset::ResetMode;

impl Render for ResetModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let modes = ResetMode::ALL.map(|mode| {
            let select = cx.listener(move |modal: &mut Self, _: &ClickEvent, _, cx| {
                modal.mode = mode;
                cx.notify();
            });
            ToggleButtonSimple::new(SharedString::from(mode.label()), select)
        });
        let selected = ResetMode::ALL.iter().position(|mode| *mode == self.mode);
        let label = if self.is_busy {
            "Resetting…"
        } else {
            "Reset"
        };
        let cancel = form::secondary_button("Cancel", cx, |_, _, cx| cx.emit(DismissEvent));
        let reset = form::primary_button(label, self.is_busy, cx, Self::confirm);
        form::frame(IconName::Undo, "Reset HEAD", cx)
            .key_context("GitResetModal")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|modal, _: &Confirm, window, cx| modal.confirm(window, cx)))
            .child(self.target.clone())
            .child(
                ToggleButtonGroup::single_row("git-reset-mode", modes)
                    .style(ToggleButtonGroupStyle::Outlined)
                    .selected_index(selected.unwrap_or_default())
                    .tab_index(&mut 0),
            )
            .child(
                Label::new(self.mode.description())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(h_flex().justify_end().gap_2().child(cancel).child(reset))
    }
}
