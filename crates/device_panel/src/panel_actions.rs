use std::path::PathBuf;

use gpui::{App, AppContext as _, Context, Entity, SharedString, Window};
use ui::IconName;

use crate::{
    DevicePanel,
    android_images::SystemImage,
    android_emulators,
    app_project::{AppProject, Framework},
    devices::{self, Device, DeviceKind, DeviceState},
    devtools,
    run_toolbar::RunToolbar,
};

/// What the run controls can do for the current selection.
#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub is_running: bool,
    pub can_run: bool,
    pub can_reload: bool,
    pub can_restart: bool,
}

impl DevicePanel {
    pub fn toolbar(&self) -> Option<Entity<RunToolbar>> {
        self.toolbar.clone()
    }

    pub(crate) fn apps(&self) -> &[AppProject] {
        &self.apps
    }

    pub(crate) fn controls(&self, cx: &App) -> Controls {
        let session = self.selected_session(cx);
        Controls {
            is_running: session.is_some(),
            can_run: !self.launching
                && self
                    .selected_app()
                    .zip(self.selected_device())
                    .is_some_and(|(app, device)| {
                        app.framework.supports(device) && device.state != DeviceState::Unavailable
                    }),
            can_reload: session.is_some_and(|session| session.framework.supports_reload()),
            can_restart: session.is_some_and(|session| session.framework == Framework::Flutter),
        }
    }

    pub(crate) fn selected_run(&self) -> Option<(PathBuf, usize)> {
        Some((self.selected_app.clone()?, self.selected_configuration))
    }

    /// The configuration to run and the app it belongs to.
    pub(crate) fn selected_run_labels(&self) -> (SharedString, SharedString) {
        let Some(app) = self.selected_app() else {
            return ("Select app".into(), "App".into());
        };
        let configuration = app.configurations.get(self.selected_configuration);
        let label = configuration.map_or(&app.name, |configuration| &configuration.name);
        (label.clone().into(), app.name.clone().into())
    }

    pub(crate) fn select_run(&mut self, root: PathBuf, index: usize, cx: &mut Context<Self>) {
        self.selected_app = Some(root);
        self.is_app_picked = true;
        self.selected_configuration = index;
        self.select_configured_device();
        self.ensure_compatible_device();
        cx.notify();
    }

    pub(crate) fn compatible_devices(&self) -> Vec<Device> {
        let framework = self.selected_app().map(|app| app.framework);
        self.devices
            .iter()
            .filter(|device| framework.is_none_or(|framework| framework.supports(device)))
            .cloned()
            .collect()
    }

    pub(crate) fn selected_device_key(&self) -> Option<String> {
        self.selected_device.clone()
    }

    pub(crate) fn selected_device_label(&self) -> (SharedString, IconName) {
        match self.selected_device() {
            Some(device) => (device.name.clone().into(), device.kind.icon()),
            None => ("No device".into(), IconName::Screen),
        }
    }

    pub(crate) fn select_device(&mut self, key: String, cx: &mut Context<Self>) {
        self.selected_device = Some(key);
        cx.notify();
    }

    pub(crate) fn devtools_url(&self, cx: &App) -> Option<String> {
        let terminal = self.selected_session(cx)?.interactive_terminal()?.upgrade()?;
        devtools::find_url(&terminal.read(cx).get_content())
    }

    pub(crate) fn create_emulator(
        &mut self,
        image: SystemImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let names = self
            .devices
            .iter()
            .filter(|device| device.kind == DeviceKind::AndroidEmulator)
            .map(|device| device.name.clone())
            .collect::<Vec<_>>();
        let executor = cx.background_executor().clone();
        self.error = None;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    android_emulators::create_emulator(&image, &names, &executor).await
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(name) => this.selected_device = Some(name),
                    Err(error) => this.error = Some(format!("{error:#}").into()),
                }
                this.refresh_devices(cx);
                cx.notify();
            })
        })
        .detach();
    }

    pub(crate) fn restart_device_daemon(&mut self, cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        self.device_scan = None;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { devices::restart_adb(&executor).await })
                .await;
            this.update(cx, |this, cx| {
                this.error = result.err().map(|error| format!("{error:#}").into());
                this.refresh_devices(cx);
            })
        })
        .detach();
    }
}
