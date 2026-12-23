use gpui::{App, Entity, Window};
use ui::{ContextMenu, IconPosition};

use crate::{
    DevicePanel, android_images,
    devices::{Device, DeviceKind, DeviceState},
};

/// The device picker: ready devices first, then the ones that can be started or created.
pub fn build(panel: Entity<DevicePanel>, window: &mut Window, cx: &mut App) -> Entity<ContextMenu> {
    panel.update(cx, |panel, cx| panel.refresh_devices(cx));
    let devices = panel.read(cx).compatible_devices();
    let selected = panel.read(cx).selected_device_key();
    let in_state = |state: DeviceState| {
        devices
            .iter()
            .filter(|device| device.state == state)
            .cloned()
            .collect::<Vec<Device>>()
    };
    let (ready, startable) = (in_state(DeviceState::Running), in_state(DeviceState::Off));

    ContextMenu::build(window, cx, move |mut menu, _, _| {
        for device in ready {
            let panel = panel.clone();
            let key = device.key().to_string();
            menu = menu.toggleable_entry(
                format!("{} ({})", device.name, device.detail),
                selected.as_ref() == Some(&key),
                IconPosition::Start,
                None,
                move |_, cx| {
                    panel.update(cx, |panel, cx| panel.select_device(key.clone(), cx));
                },
            );
        }
        for (title, kind) in [
            ("Open iOS Simulator", DeviceKind::IosSimulator),
            ("Start Android Emulator", DeviceKind::AndroidEmulator),
        ] {
            let devices = startable
                .iter()
                .filter(|device| device.kind == kind)
                .cloned()
                .collect::<Vec<_>>();
            if devices.is_empty() {
                continue;
            }
            let panel = panel.clone();
            menu = menu.separator().submenu(title, move |mut menu, _, _| {
                for device in devices.clone() {
                    let panel = panel.clone();
                    let label = format!("{} ({})", device.name, device.detail);
                    menu = menu.entry(label, None, move |window, cx| {
                        panel.update(cx, |panel, cx| {
                            panel.select_device(device.key().to_string(), cx);
                            panel.toggle_power(device.clone(), window, cx);
                        });
                    });
                }
                menu
            });
        }
        let images = android_images::installed_images();
        if !images.is_empty() {
            let panel = panel.clone();
            menu = menu.submenu("Create Android Emulator", move |mut menu, _, _| {
                for image in images.clone() {
                    let panel = panel.clone();
                    menu = menu.entry(image.label.clone(), None, move |window, cx| {
                        panel.update(cx, |panel, cx| {
                            panel.create_emulator(image.clone(), window, cx)
                        });
                    });
                }
                menu
            });
        }
        menu.separator()
            .entry("Restart Device Daemon", None, move |_, cx| {
                panel.update(cx, |panel, cx| panel.restart_device_daemon(cx));
            })
    })
}
