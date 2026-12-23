use std::sync::Arc;

use gpui::{App, Entity, WeakEntity, Window};
use ui::{ContextMenu, IconPosition};

use super::{Dock, DockPosition, PanelEntry, PanelHandle};
use crate::{Workspace, status_bar::add_hide_button_entry};

const POSITIONS: [DockPosition; 3] = [
    DockPosition::Left,
    DockPosition::Right,
    DockPosition::Bottom,
];

/// The menu that moves, resizes or hides a panel, opened by right-clicking its button.
pub(super) struct PanelButtonMenu {
    dock: Entity<Dock>,
    dock_position: DockPosition,
    workspace: WeakEntity<Workspace>,
    panel: Arc<dyn PanelHandle>,
    supports_flexible_size: bool,
    has_flexible_size: bool,
}

impl PanelButtonMenu {
    pub(super) fn new(dock: &Entity<Dock>, entry: &PanelEntry, window: &Window, cx: &App) -> Self {
        Self {
            dock: dock.clone(),
            dock_position: dock.read(cx).position,
            workspace: dock.read(cx).workspace.clone(),
            panel: entry.panel.clone(),
            supports_flexible_size: entry.panel.supports_flexible_size(cx),
            has_flexible_size: entry.panel.has_flexible_size(window, cx),
        }
    }

    pub(super) fn build(&self, window: &mut Window, cx: &mut App) -> Entity<ContextMenu> {
        ContextMenu::build(window, cx, |mut menu, _, cx| {
            let mut has_position_entries = false;
            for position in POSITIONS {
                if self.panel.position_is_valid(position, cx) {
                    menu = self.position_entry(menu, position);
                    has_position_entries = true;
                }
            }
            if self.supports_flexible_size {
                if has_position_entries {
                    menu = menu.separator();
                }
                menu = self.width_entry(menu, "Flex Width", true);
                menu = self.width_entry(menu, "Fixed Width", false);
            }
            match self.panel.hide_button_setting(cx) {
                Some(hide) => add_hide_button_entry(menu.separator(), hide),
                None => menu,
            }
        })
    }

    fn position_entry(&self, menu: ContextMenu, position: DockPosition) -> ContextMenu {
        let is_current = position == self.dock_position;
        let panel = self.panel.clone();
        menu.toggleable_entry(
            format!("Dock {}", position.label()),
            is_current,
            IconPosition::Start,
            None,
            move |window, cx| {
                if !is_current {
                    panel.set_position(position, window, cx);
                }
            },
        )
    }

    fn width_entry(&self, menu: ContextMenu, label: &'static str, flexible: bool) -> ContextMenu {
        let is_current = flexible == self.has_flexible_size;
        let dock = self.dock.clone();
        let workspace = self.workspace.clone();
        let panel = self.panel.clone();
        menu.toggleable_entry(
            label,
            is_current,
            IconPosition::Start,
            None,
            move |window, cx| {
                if !is_current && let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |workspace, cx| {
                        workspace.toggle_dock_panel_flexible_size(
                            &dock,
                            panel.as_ref(),
                            window,
                            cx,
                        );
                    });
                }
            },
        )
    }
}
