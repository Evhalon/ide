use gpui::{Entity, Subscription};
use ui::{Tooltip, prelude::*};

use super::rows::{plan_rows, report_rows};
use crate::application::state::{Phase, ZedImport};

/// Content of the "Import" settings page for an existing Zed installation.
pub struct ZedImportView {
    state: Entity<ZedImport>,
    _subscription: Subscription,
}

impl ZedImportView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = ZedImport::global(cx);
        let subscription = cx.observe(&state, |_, _, cx| cx.notify());
        state.update(cx, |state, cx| state.refresh(cx));
        Self {
            state,
            _subscription: subscription,
        }
    }
}

impl Render for ZedImportView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let can_import = state.phase == Phase::Ready && state.plan.can_import();
        let description = match state.phase {
            Phase::Detecting => "Looking for Zed…",
            Phase::Importing => "Importing…",
            Phase::Ready if state.report.is_some() => "Import finished.",
            Phase::Ready if !state.plan.zed_found => "Zed was not found on this computer.",
            Phase::Ready if !state.plan.can_import() => {
                "Zed is on this computer, but there is nothing to import."
            }
            Phase::Ready => {
                "Bring over what you already set up in Zed. Your Asteriden choices are kept and Zed is not changed."
            }
        };
        let button_label = match (state.phase, &state.report) {
            (Phase::Importing, _) => "Importing…",
            (_, Some(_)) => "Import Again",
            _ => "Import from Zed",
        };
        let disabled_reason = match state.phase {
            Phase::Ready => "There is nothing to import from Zed",
            _ => "Wait for the current operation to finish",
        };

        v_flex()
            .w_full()
            .min_w_0()
            .gap_3()
            .child(
                Label::new(description)
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .map(|this| match &state.report {
                Some(report) => this.child(report_rows(report)),
                None if state.plan.can_import() => this.child(plan_rows(&state.plan)),
                None => this,
            })
            .child(
                h_flex().child(
                    Button::new("import-from-zed", button_label)
                        .tab_index(0_isize)
                        .style(ButtonStyle::Tinted(ui::TintColor::Accent))
                        .size(ButtonSize::Medium)
                        .loading(state.phase == Phase::Importing)
                        .disabled(!can_import)
                        .when(!can_import, |this| {
                            this.tooltip(Tooltip::text(disabled_reason))
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.update(cx, |state, cx| state.import(cx));
                        })),
                ),
            )
            .when(state.plan.can_import(), |this| {
                this.child(
                    Label::new(
                        "Accounts, passwords and agent threads are not imported: sign in again to Copilot and other services.",
                    )
                    .size(LabelSize::Small)
                    .color(Color::Muted),
                )
            })
    }
}
