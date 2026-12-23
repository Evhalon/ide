use gpui::{Anchor, AnyElement, App, Entity, Role, SharedString, Toggled, Window, px};
use ui::{CountBadge, Tooltip, prelude::*, right_click_menu};
use util::ResultExt as _;

use super::{Dock, DockPosition, PanelEntry, panel_button_menu::PanelButtonMenu};

const BUTTON_SIZE: Pixels = px(36.);

pub(super) fn panel_buttons(dock: &Entity<Dock>, window: &Window, cx: &App) -> Vec<AnyElement> {
    let mut buttons: Vec<_> = dock
        .read(cx)
        .panel_entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| panel_button(dock, index, entry, window, cx))
        .collect();
    if dock.read(cx).position == DockPosition::Right {
        buttons.reverse();
    }
    buttons
}

fn panel_button(
    dock_entity: &Entity<Dock>,
    index: usize,
    entry: &PanelEntry,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let dock = dock_entity.read(cx);
    let icon = entry.panel.icon(window, cx)?;
    let label = entry
        .panel
        .icon_tooltip(window, cx)
        .ok_or_else(|| anyhow::anyhow!("can't render a panel button without an icon tooltip"))
        .log_err()?;
    let name = entry.panel.persistent_name();
    let is_active = Some(index) == dock.active_panel_index && dock.is_open;
    let (action, tooltip): (_, SharedString) = if is_active {
        (
            dock.toggle_action(),
            format!("Close {} Dock", dock.position.label()).into(),
        )
    } else {
        (entry.panel.toggle_action(window, cx), label.into())
    };
    let focus_handle = dock.panel_button_focus_handle(window, cx);
    let badge_count = entry
        .panel
        .icon_label(window, cx)
        .filter(|_| !is_active)
        .and_then(|label| label.parse::<usize>().ok());
    // Buttons of the bottom and right docks sit at the bottom of the rail.
    let (menu_anchor, menu_attach) = match dock.position {
        DockPosition::Left => (Anchor::TopLeft, Anchor::TopRight),
        DockPosition::Bottom | DockPosition::Right => (Anchor::BottomLeft, Anchor::BottomRight),
    };
    let menu = PanelButtonMenu::new(dock_entity, entry, window, cx);

    let button = right_click_menu(name)
        .menu(move |window, cx| menu.build(window, cx))
        .anchor(menu_anchor)
        .attach(menu_attach)
        .trigger(move |is_menu_open, _, cx| {
            let colors = cx.theme().colors();
            let (background, hover_background, icon_color) = if is_active {
                (colors.text, colors.text, colors.surface_background)
            } else {
                (colors.surface_background, colors.element_hover, colors.icon)
            };
            let focused_border = colors.border_focused;
            let button = div()
                // The active state is part of the ID so that a cached tooltip is discarded when
                // the panel is toggled, for example with a keyboard shortcut.
                .id((name, is_active as u64))
                .debug_selector(|| format!("ICON-{icon:?}"))
                .role(Role::Button)
                .aria_label(label)
                .aria_toggled(if is_active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .tab_index(0)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(BUTTON_SIZE)
                .rounded_full()
                .border_1()
                .border_color(colors.border_variant)
                .bg(background)
                .cursor_pointer()
                .hover(|style| style.bg(hover_background))
                .focus_visible(|style| style.border_color(focused_border))
                .child(
                    Icon::new(icon)
                        .size(IconSize::Small)
                        .color(Color::Custom(icon_color)),
                )
                .on_click({
                    let action = action.boxed_clone();
                    move |_, window, cx| {
                        window.focus(&focus_handle, cx);
                        window.dispatch_action(action.boxed_clone(), cx)
                    }
                })
                .when(!is_menu_open, |this| {
                    this.tooltip(move |_, cx| Tooltip::for_action(tooltip.clone(), &*action, cx))
                });
            div()
                .relative()
                .child(button)
                .when_some(badge_count, |this, count| {
                    this.child(CountBadge::new(count))
                })
        });
    Some(button.into_any_element())
}
