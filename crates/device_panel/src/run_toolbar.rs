use gpui::{Context, Entity, Render, WeakEntity, Window};
use ui::{Divider, prelude::*};

use crate::run_controls::{action_button, main_button, picker};
use crate::{DevicePanel, HotReload, HotRestart, Run, Stop, device_menu, run_menu};

/// The app, device and run controls shown in the title bar as one capsule.
pub struct RunToolbar {
    panel: WeakEntity<DevicePanel>,
}

impl RunToolbar {
    pub fn new(panel: &Entity<DevicePanel>, cx: &mut Context<Self>) -> Self {
        cx.observe(panel, |_, _, cx| cx.notify()).detach();
        Self {
            panel: panel.downgrade(),
        }
    }
}

impl Render for RunToolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(panel) = self.panel.upgrade() else {
            return div().into_any_element();
        };
        let state = panel.read(cx);
        if state.apps().is_empty() {
            return div().into_any_element();
        }
        let (configuration, app) = state.selected_run_labels();
        let (device, device_icon) = state.selected_device_label();
        let controls = state.controls(cx);
        let colors = cx.theme().colors();
        let status = cx.theme().status();
        let run_background = if controls.is_running {
            status.error_background
        } else if controls.can_run {
            status.success_background
        } else {
            colors.element_disabled
        };

        h_flex()
            .h(px(34.))
            .pl_1p5()
            .pr(px(3.))
            .gap_1()
            .rounded_full()
            .border_1()
            .border_color(colors.border_variant)
            .bg(colors.surface_background)
            .child(picker(
                "run-app",
                None,
                configuration,
                app,
                run_menu::build,
                &panel,
            ))
            .child(Divider::vertical())
            .child(picker(
                "run-device",
                Some(device_icon),
                device,
                "Device".into(),
                device_menu::build,
                &panel,
            ))
            .when(controls.can_reload, |this| {
                this.child(action_button(
                    "reload",
                    IconName::BoltFilled,
                    "Hot Reload",
                    &HotReload,
                ))
            })
            .when(controls.can_restart, |this| {
                this.child(action_button(
                    "restart",
                    IconName::RotateCcw,
                    "Hot Restart",
                    &HotRestart,
                ))
            })
            .child(
                div()
                    .ml_1()
                    .rounded_full()
                    .bg(run_background)
                    .child(if controls.is_running {
                        main_button("stop", IconName::Stop, "Stop", &Stop).icon_color(Color::Error)
                    } else {
                        main_button("run", IconName::PlayFilled, "Run", &Run)
                            .icon_color(Color::Success)
                            .disabled(!controls.can_run)
                    }),
            )
            .into_any_element()
    }
}
