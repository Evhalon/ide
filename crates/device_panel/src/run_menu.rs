use gpui::{App, Entity, Window};
use ui::{ContextMenu, IconPosition};

use crate::{DevicePanel, app_project::AppProject};

/// Lists the run configurations of the selected app, with the other apps in submenus.
pub fn build(panel: Entity<DevicePanel>, window: &mut Window, cx: &mut App) -> Entity<ContextMenu> {
    let mut others = panel.read(cx).apps().to_vec();
    let selected = panel.read(cx).selected_run();
    let current = selected.and_then(|(root, index)| {
        let position = others.iter().position(|app| app.root == root)?;
        Some((others.remove(position), index))
    });
    ContextMenu::build(window, cx, move |mut menu, _, _| {
        if let Some((app, index)) = &current {
            menu = menu.header(format!("{} · {}", app.name, app.framework.label()));
            menu = add_configurations(menu, app, Some(*index), &panel);
            if !others.is_empty() {
                menu = menu.separator();
            }
        }
        for app in &others {
            // Git worktrees hold copies of the same app.
            let is_ambiguous = current
                .iter()
                .map(|(app, _)| app)
                .chain(&others)
                .any(|other| other.name == app.name && other.root != app.root);
            let folder = app.root.parent().and_then(|parent| parent.file_name());
            let label = match folder {
                Some(folder) if is_ambiguous => {
                    format!("{} ({})", app.name, folder.to_string_lossy())
                }
                _ => app.name.clone(),
            };
            let panel = panel.clone();
            let app = app.clone();
            menu = menu.submenu(label, move |menu, _, _| {
                add_configurations(menu, &app, None, &panel)
            });
        }
        menu
    })
}

fn add_configurations(
    mut menu: ContextMenu,
    app: &AppProject,
    selected_index: Option<usize>,
    panel: &Entity<DevicePanel>,
) -> ContextMenu {
    let names = if app.configurations.is_empty() {
        vec![app.name.clone()]
    } else {
        app.configurations
            .iter()
            .map(|configuration| configuration.name.clone())
            .collect()
    };
    for (index, name) in names.into_iter().enumerate() {
        let panel = panel.clone();
        let root = app.root.clone();
        menu = menu.toggleable_entry(
            name,
            selected_index == Some(index),
            IconPosition::Start,
            None,
            move |_, cx| {
                panel.update(cx, |panel, cx| panel.select_run(root.clone(), index, cx));
            },
        );
    }
    menu
}
