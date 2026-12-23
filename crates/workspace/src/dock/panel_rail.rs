use gpui::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Orientation, Render, Role,
    Subscription, Window, px,
};
use settings::SettingsStore;
use ui::prelude::*;

use super::{Dock, panel_button::panel_buttons};

const RAIL_WIDTH: Pixels = px(52.);

/// The vertical strip of round buttons that toggles the panels of every dock.
pub(crate) struct PanelRail {
    left_dock: Entity<Dock>,
    bottom_dock: Entity<Dock>,
    right_dock: Entity<Dock>,
    focus_handle: FocusHandle,
    /// Shown below the buttons of the left dock, for tools that aren't panels.
    tools_menu: Option<AnyView>,
    _subscriptions: [Subscription; 4],
}

impl PanelRail {
    pub(crate) fn new(
        left_dock: Entity<Dock>,
        bottom_dock: Entity<Dock>,
        right_dock: Entity<Dock>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe(&left_dock, |_, _, cx| cx.notify()),
            cx.observe(&bottom_dock, |_, _, cx| cx.notify()),
            cx.observe(&right_dock, |_, _, cx| cx.notify()),
            cx.observe_global::<SettingsStore>(|_, cx| cx.notify()),
        ];
        Self {
            left_dock,
            bottom_dock,
            right_dock,
            focus_handle: cx.focus_handle(),
            tools_menu: None,
            _subscriptions: subscriptions,
        }
    }

    pub(crate) fn set_tools_menu(&mut self, menu: AnyView, cx: &mut Context<Self>) {
        self.tools_menu = Some(menu);
        cx.notify();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let forward = match event.keystroke.key.as_str() {
            "down" => true,
            "up" => false,
            _ => return,
        };
        self.move_focus(forward, window, cx);
        cx.stop_propagation();
    }

    /// Arrow keys stop at the ends of the rail, as expected from an ARIA toolbar.
    fn move_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let previous = window.focused(cx);
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        let stayed_inside = window
            .focused(cx)
            .is_some_and(|handle| self.focus_handle.contains(&handle, window));
        if !stayed_inside && let Some(previous) = previous {
            window.focus(&previous, cx);
        }
        cx.notify();
    }
}

impl Focusable for PanelRail {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PanelRail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left_buttons = panel_buttons(&self.left_dock, window, cx);
        let bottom_buttons = panel_buttons(&self.bottom_dock, window, cx);
        let right_buttons = panel_buttons(&self.right_dock, window, cx);

        v_flex()
            .id("panel-rail")
            .track_focus(&self.focus_handle)
            .key_context("PanelRail")
            .role(Role::Toolbar)
            .aria_label("Panels")
            .aria_orientation(Orientation::Vertical)
            .tab_group()
            .on_key_down(cx.listener(Self::handle_key_down))
            .flex_none()
            .w(RAIL_WIDTH)
            .pb_2()
            .gap_2()
            .items_center()
            .justify_between()
            .child(v_flex()
                    .gap_2()
                    .children(left_buttons)
                    .children(self.tools_menu.clone()),
            )
            .child(
                v_flex()
                    .gap_2()
                    .children(right_buttons)
                    .children(bottom_buttons),
            )
    }
}
