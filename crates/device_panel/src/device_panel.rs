mod android_avdmanager;
mod android_emulators;
mod android_images;
mod app_project;
mod coverage;
mod device_menu;
mod devices;
mod devtools;
mod devtools_section;
mod files;
mod flutter_modules;
mod flutter_sdk;
mod idea_configurations;
mod panel_actions;
mod reload_on_save;
#[cfg(test)]
mod reload_on_save_tests;
mod run_configurations;
mod run_controls;
mod run_menu;
mod run_toolbar;
mod tool_actions;
mod tools_menu;
mod vscode_configurations;
mod web_base;
mod web_reload;

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result};
use app_project::{AppProject, CommandRole, Framework, LaunchCommand, PackageManager};
use devices::{Device, DeviceKind, DeviceState};
use fs::Fs;
use gpui::{
    Action, App, AsyncWindowContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels,
    Render, SharedString, Subscription, Task, WeakEntity, Window, actions, px,
};
use project::Project;
use task::{RevealStrategy, SpawnInTerminal, TaskId};
use terminal::{TaskStatus, Terminal};
use flutter_modules::local_modules;
use flutter_sdk::flutter_program;
use run_configurations::{RunConfiguration, load_run_configurations};
use run_toolbar::RunToolbar;
use terminal_view::terminal_panel::TerminalPanel;
use tools_menu::ToolsMenu;
use ui::{IconButton, ListHeader, ListItem, ListItemSpacing, Tooltip, prelude::*};
use util::ResultExt as _;
use workspace::{
    Workspace,
    dock::{DockPosition, Panel, PanelEvent},
};
use worktree::{PathChange, Snapshot};

const REFRESH_INTERVAL: Duration = Duration::from_secs(10);
const MAX_PROJECT_DEPTH: usize = 4;

actions!(
    device_panel,
    [
        /// Toggles focus on the device panel.
        ToggleFocus,
        /// Runs the selected app on the selected device.
        Run,
        /// Stops the selected app.
        Stop,
        /// Reloads the running app while keeping its state.
        HotReload,
        /// Restarts the running Flutter app and resets its state.
        HotRestart,
        /// Looks for connected devices again.
        RefreshDevices,
    ]
);

pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, cx| {
        tool_actions::register(workspace);
        let handle = workspace.weak_handle();
        let menu = cx.new(|_| ToolsMenu::new(handle));
        workspace.set_tools_menu(menu, cx);
        workspace.register_action(|workspace, _: &ToggleFocus, window, cx| {
            workspace.toggle_panel_focus::<DevicePanel>(window, cx);
        });
        workspace.register_action(|workspace, _: &Run, window, cx| {
            if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
                panel.update(cx, |panel, cx| panel.run(window, cx));
            }
        });
        workspace.register_action(|workspace, _: &Stop, _, cx| {
            if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
                panel.update(cx, |panel, cx| panel.stop(cx));
            }
        });
        workspace.register_action(|workspace, _: &HotReload, _, cx| {
            if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
                panel.update(cx, |panel, cx| panel.send_to_selected("r", cx));
            }
        });
        workspace.register_action(|workspace, _: &HotRestart, _, cx| {
            if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
                panel.update(cx, |panel, cx| panel.send_to_selected("R", cx));
            }
        });
        workspace.register_action(|workspace, _: &RefreshDevices, _, cx| {
            if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
                panel.update(cx, |panel, cx| panel.refresh_devices(cx));
            }
        });
    })
    .detach();
}

struct RunSession {
    id: usize,
    project_root: PathBuf,
    device_key: String,
    framework: Framework,
    modules: Vec<PathBuf>,
    terminals: Vec<(CommandRole, WeakEntity<Terminal>)>,
    /// The key to press as soon as Flutter is done with the previous one.
    waiting_key: Option<&'static str>,
    key_task: Task<()>,
    key_sent_at: Option<Instant>,
    /// Keeps hot reload working in the browser, see [`web_reload::redirect_reloads`].
    _reload_redirect: Option<Task<()>>,
}

impl RunSession {
    fn contains(&self, path: &std::path::Path) -> bool {
        path.starts_with(&self.project_root)
            || self.modules.iter().any(|module| path.starts_with(module))
    }

    fn is_running(&self, cx: &App) -> bool {
        self.terminals
            .iter()
            .any(|(_, terminal)| is_terminal_running(terminal, cx))
    }

    /// The terminal that listens for the reload keys: Metro for React Native, the app otherwise.
    fn interactive_terminal(&self) -> Option<&WeakEntity<Terminal>> {
        self.terminals
            .iter()
            .find(|(role, _)| *role == CommandRole::Bundler)
            .or_else(|| self.terminals.first())
            .map(|(_, terminal)| terminal)
    }

    fn is_starting(&self, cx: &App) -> bool {
        self.framework == Framework::Flutter
            && self.is_running(cx)
            && self
                .interactive_terminal()
                .and_then(|terminal| terminal.upgrade())
                .is_some_and(|terminal| {
                    reload_on_save::is_starting(&terminal.read(cx).get_content())
                })
    }

    fn is_busy(&self, cx: &App) -> bool {
        self.framework == Framework::Flutter
            && self
                .interactive_terminal()
                .and_then(|terminal| terminal.upgrade())
                .is_some_and(|terminal| {
                    reload_on_save::is_reloading(
                        &terminal.read(cx).get_content(),
                        self.key_sent_at.map(|sent_at| sent_at.elapsed()),
                    )
                })
    }

    fn send(&self, keys: &'static str, cx: &mut App) {
        if let Some(terminal) = self
            .interactive_terminal()
            .filter(|terminal| is_terminal_running(terminal, cx))
            .and_then(|terminal| terminal.upgrade())
        {
            terminal.update(cx, |terminal, _| terminal.input(keys.as_bytes()));
        }
    }
}

fn is_terminal_running(terminal: &WeakEntity<Terminal>, cx: &App) -> bool {
    terminal.upgrade().is_some_and(|terminal| {
        terminal
            .read(cx)
            .task()
            .is_some_and(|task| task.status == TaskStatus::Running)
    })
}

pub struct DevicePanel {
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    focus_handle: FocusHandle,
    position: DockPosition,
    apps: Vec<AppProject>,
    devices: Vec<Device>,
    selected_app: Option<PathBuf>,
    selected_configuration: usize,
    /// Whether the user picked the selected app, rather than it being the default.
    is_app_picked: bool,
    toolbar: Option<Entity<RunToolbar>>,
    selected_device: Option<String>,
    sessions: Vec<RunSession>,
    /// Keys of the devices that are starting up or shutting down.
    busy_devices: Vec<String>,
    launching: bool,
    error: Option<SharedString>,
    app_scan: Task<()>,
    device_scan: Option<Task<()>>,
    polling: Option<Task<()>>,
    launch: Option<Task<()>>,
    /// Files saved from the editor, which the file watcher reports again a moment later.
    recent_saves: Vec<(PathBuf, Instant)>,
    next_session_id: usize,
    _subscriptions: Vec<Subscription>,
}

impl DevicePanel {
    pub async fn load(
        workspace: WeakEntity<Workspace>,
        mut cx: AsyncWindowContext,
    ) -> Result<Entity<Self>> {
        workspace.update_in(&mut cx, |workspace, window, cx| {
            let project = workspace.project().clone();
            let workspace = workspace.weak_handle();
            let panel = cx.new(|cx| {
                // Phones are usually plugged in while another window is in front.
                cx.observe_window_activation(window, |this: &mut Self, window, cx| {
                    if window.is_window_active() && !this.apps.is_empty() {
                        this.refresh_devices(cx);
                    }
                })
                .detach();
                Self::new(workspace, project, cx)
            });
            let toolbar = cx.new(|cx| RunToolbar::new(&panel, cx));
            panel.update(cx, |panel, _| panel.toolbar = Some(toolbar));
            panel
        })
    }

    fn new(workspace: WeakEntity<Workspace>, project: Entity<Project>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&project, Self::handle_project_event);
        let mut this = Self {
            workspace,
            project,
            focus_handle: cx.focus_handle(),
            position: DockPosition::Right,
            apps: Vec::new(),
            devices: Vec::new(),
            selected_app: None,
            selected_configuration: 0,
            is_app_picked: false,
            toolbar: None,
            selected_device: None,
            sessions: Vec::new(),
            busy_devices: Vec::new(),
            launching: false,
            error: None,
            app_scan: Task::ready(()),
            device_scan: None,
            polling: None,
            launch: None,
            recent_saves: Vec::new(),
            next_session_id: 0,
            _subscriptions: vec![subscription],
        };
        this.scan_apps(cx);
        this.watch_saves(cx);
        this
    }

    fn handle_project_event(
        &mut self,
        _: Entity<Project>,
        event: &project::Event,
        cx: &mut Context<Self>,
    ) {
        match event {
            project::Event::WorktreeAdded(_) | project::Event::WorktreeRemoved(_) => {
                self.scan_apps(cx)
            }
            project::Event::WorktreeUpdatedEntries(worktree_id, changes) => {
                if changes.iter().any(|(path, _, _)| {
                    path.file_name().is_some_and(is_manifest)
                }) {
                    self.scan_apps(cx);
                }
                let Some(worktree) = self.project.read(cx).worktree_for_id(*worktree_id, cx) else {
                    return;
                };
                let snapshot = worktree.read(cx).snapshot();
                let paths = changes
                    .iter()
                    .filter(|(_, _, change)| {
                        // Git replaces the files it changes, which counts as adding them.
                        matches!(
                            change,
                            PathChange::Added | PathChange::Updated | PathChange::AddedOrUpdated
                        )
                    })
                    .map(|(path, _, _)| snapshot.absolutize(path))
                    .collect();
                self.reload_external_changes(paths, cx);
            }
            _ => {}
        }
    }

    fn scan_apps(&mut self, cx: &mut Context<Self>) {
        let project = self.project.read(cx);
        if !project.is_local() {
            return;
        }
        let fs = project.fs().clone();
        let snapshots = project
            .visible_worktrees(cx)
            .map(|worktree| worktree.read(cx).snapshot())
            .collect::<Vec<_>>();
        self.app_scan = cx.spawn(async move |this, cx| {
            let apps = cx
                .background_spawn(async move {
                    let mut apps = Vec::new();
                    for snapshot in snapshots {
                        apps.extend(find_apps(&snapshot, &fs).await);
                    }
                    apps
                })
                .await;
            this.update(cx, |this, cx| {
                this.apps = apps;
                // The first scans see only part of a project that is still loading, so the default
                // app follows the list until the user picks one.
                let default_app = this.apps.first().map(|app| app.root.clone());
                if this.selected_app().is_none()
                    || (!this.is_app_picked && this.selected_app != default_app)
                {
                    this.selected_app = default_app;
                    this.selected_configuration = 0;
                    this.is_app_picked = false;
                    this.select_configured_device();
                }
                if this.devices.is_empty() && !this.apps.is_empty() {
                    this.refresh_devices(cx);
                }
                this.ensure_compatible_device();
                cx.notify();
            })
            .ok();
        });
    }

    fn refresh_devices(&mut self, cx: &mut Context<Self>) {
        if self.device_scan.is_some() || !self.project.read(cx).is_local() {
            return;
        }
        let executor = cx.background_executor().clone();
        self.device_scan = Some(cx.spawn(async move |this, cx| {
            let devices = cx
                .background_spawn(async move { devices::discover(&executor).await })
                .await;
            this.update(cx, |this, cx| {
                this.device_scan = None;
                this.devices = devices;
                if this.selected_device.is_none() {
                    this.select_configured_device();
                }
                this.ensure_compatible_device();
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn selected_app(&self) -> Option<&AppProject> {
        let root = self.selected_app.as_ref()?;
        self.apps.iter().find(|app| &app.root == root)
    }

    fn selected_device(&self) -> Option<&Device> {
        let key = self.selected_device.as_ref()?;
        self.devices.iter().find(|device| device.key() == key)
    }

    /// Selects the device that the run configuration names, as Android Studio does.
    fn select_configured_device(&mut self) {
        let Some(name) = self
            .selected_app()
            .and_then(|app| app.configurations.get(self.selected_configuration)?.device.clone())
        else {
            return;
        };
        let device = self.devices.iter().find(|device| {
            device.id.eq_ignore_ascii_case(&name) || device.name.eq_ignore_ascii_case(&name)
        });
        if let Some(device) = device {
            self.selected_device = Some(device.key().to_string());
        }
    }

    fn ensure_compatible_device(&mut self) {
        let Some(framework) = self.selected_app().map(|app| app.framework) else {
            return;
        };
        if self.devices.is_empty()
            || self
                .selected_device()
                .is_some_and(|device| framework.supports(device))
        {
            return;
        }
        self.selected_device = self
            .devices
            .iter()
            .find(|device| framework.supports(device) && device.state != DeviceState::Unavailable)
            .map(|device| device.key().to_string());
    }

    fn selected_session(&self, cx: &App) -> Option<&RunSession> {
        let root = self.selected_app.as_ref()?;
        let device_key = self.selected_device.as_ref()?;
        self.sessions.iter().find(|session| {
            &session.project_root == root
                && &session.device_key == device_key
                && session.is_running(cx)
        })
    }

    fn send_to_selected(&mut self, keys: &'static str, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_session_index(cx) {
            let session = &self.sessions[index];
            let is_supported = match keys {
                "r" => session.framework.supports_reload(),
                _ => session.framework == Framework::Flutter,
            };
            if is_supported {
                self.queue_key(index, keys, Duration::ZERO, cx);
            }
        }
    }

    fn selected_session_index(&self, cx: &App) -> Option<usize> {
        let selected = self.selected_session(cx)?;
        self.sessions
            .iter()
            .position(|session| std::ptr::eq(session, selected))
    }

    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.launching || self.selected_session(cx).is_some() {
            return;
        }
        let (Some(app), Some(device)) =
            (self.selected_app().cloned(), self.selected_device().cloned())
        else {
            return;
        };
        if !app.framework.supports(&device) || device.state == DeviceState::Unavailable {
            return;
        }
        self.launching = true;
        self.error = None;
        let configuration = app.configurations.get(self.selected_configuration).cloned();
        self.launch = Some(cx.spawn_in(window, async move |this, cx| {
            let result = Self::launch(&this, app, device, configuration, cx).await;
            this.update(cx, |this, cx| {
                this.launching = false;
                if let Err(error) = result {
                    this.error = Some(format!("{error:#}").into());
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    async fn launch(
        this: &WeakEntity<Self>,
        app: AppProject,
        device: Device,
        configuration: Option<RunConfiguration>,
        cx: &mut AsyncWindowContext,
    ) -> Result<()> {
        let device = if device.state == DeviceState::Off {
            Self::boot(this, device, cx).await?
        } else {
            device
        };
        let device_key = device.key().to_string();

        let (terminal_panel, bundler) = this.update(cx, |this, cx| {
            this.sessions.retain(|session| session.is_running(cx));
            let bundler = this
                .sessions
                .iter()
                .filter(|session| session.project_root == app.root)
                .flat_map(|session| &session.terminals)
                .find(|(role, terminal)| {
                    *role == CommandRole::Bundler && is_terminal_running(terminal, cx)
                })
                .cloned();
            let terminal_panel = this
                .workspace
                .upgrade()
                .and_then(|workspace| workspace.read(cx).panel::<TerminalPanel>(cx));
            (terminal_panel, bundler)
        })?;
        let terminal_panel = terminal_panel.context("the terminal panel isn't available")?;

        let mut terminals = Vec::new();
        let mut reload_redirect = None;
        for mut command in app.launch_commands(&device, configuration.as_ref()) {
            if command.role == CommandRole::Bundler
                && let Some(bundler) = bundler.clone()
            {
                terminals.push(bundler);
                continue;
            }
            let role = command.role;
            if app.framework == Framework::Flutter && device.kind == DeviceKind::Browser {
                reload_redirect = redirect_reloads(&app, &mut command, cx);
            }
            let task = spawn_in_terminal(command, app.root.clone());
            let terminal = terminal_panel
                .update_in(cx, |panel, window, cx| panel.spawn_task(&task, window, cx))?
                .await?;
            terminals.push((role, terminal));
        }

        this.update(cx, |this, cx| {
            for (_, terminal) in &terminals {
                if let Some(terminal) = terminal.upgrade() {
                    let completed = terminal.read(cx).wait_for_completed_task(cx);
                    cx.spawn(async move |this, cx| {
                        completed.await;
                        this.update(cx, |_, cx| cx.notify()).ok();
                    })
                    .detach();
                }
            }
            this.next_session_id += 1;
            this.sessions.push(RunSession {
                id: this.next_session_id,
                project_root: app.root,
                device_key,
                framework: app.framework,
                modules: app.modules,
                terminals,
                waiting_key: None,
                key_task: Task::ready(()),
                key_sent_at: None,
                _reload_redirect: reload_redirect,
            });
        })
    }

    async fn boot(
        this: &WeakEntity<Self>,
        device: Device,
        cx: &mut AsyncWindowContext,
    ) -> Result<Device> {
        let key = device.key().to_string();
        this.update(cx, |this, cx| {
            this.busy_devices.push(key.clone());
            cx.notify();
        })?;
        let executor = cx.background_executor().clone();
        let result = cx
            .background_spawn(async move { devices::boot(device, &executor).await })
            .await;
        this.update(cx, |this, cx| {
            this.busy_devices.retain(|busy| busy != &key);
            if let Ok(booted) = &result
                && let Some(device) = this.devices.iter_mut().find(|device| device.key() == key)
            {
                *device = booted.clone();
            }
            cx.notify();
        })?;
        result
    }

    fn toggle_power(&mut self, device: Device, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy_devices.iter().any(|busy| busy == device.key()) {
            return;
        }
        self.error = None;
        cx.spawn_in(window, async move |this, cx| {
            let result = if device.state == DeviceState::Off {
                Self::boot(&this, device, cx).await.map(|_| ())
            } else {
                let key = device.key().to_string();
                this.update(cx, |this, cx| {
                    this.busy_devices.push(key.clone());
                    cx.notify();
                })?;
                let executor = cx.background_executor().clone();
                let result = cx
                    .background_spawn(async move { devices::shut_down(device, &executor).await })
                    .await;
                this.update(cx, |this, _| this.busy_devices.retain(|busy| busy != &key))?;
                result
            };
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.error = Some(format!("{error:#}").into());
                }
                this.refresh_devices(cx);
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.selected_session_index(cx) else {
            return;
        };
        let session = self.sessions.remove(index);
        for (_, terminal) in &session.terminals {
            let is_shared = self
                .sessions
                .iter()
                .flat_map(|session| &session.terminals)
                .any(|(_, other)| other == terminal);
            if !is_shared && let Some(terminal) = terminal.upgrade() {
                terminal.update(cx, |terminal, _| terminal.kill_active_task());
            }
        }
        cx.notify();
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.selected_session(cx);
        let is_running = session.is_some();
        let can_reload = session.is_some_and(|session| session.framework.supports_reload());
        let can_restart = session.is_some_and(|session| session.framework == Framework::Flutter);
        let can_run = !self.launching
            && self
                .selected_app()
                .zip(self.selected_device())
                .is_some_and(|(app, device)| {
                    app.framework.supports(device) && device.state != DeviceState::Unavailable
                });
        h_flex()
            .p_1()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().colors().border)
            .child(if is_running {
                IconButton::new("stop", IconName::Stop)
                    .icon_color(Color::Error)
                    .tooltip(|_, cx| Tooltip::for_action("Stop", &Stop, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
            } else {
                IconButton::new("run", IconName::PlayFilled)
                    .icon_color(Color::Success)
                    .disabled(!can_run)
                    .tooltip(|_, cx| Tooltip::for_action("Run", &Run, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.run(window, cx)))
            })
            .child(
                IconButton::new("hot-reload", IconName::BoltFilled)
                    .disabled(!can_reload)
                    .tooltip(|_, cx| Tooltip::for_action("Hot Reload", &HotReload, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.send_to_selected("r", cx))),
            )
            .child(
                IconButton::new("hot-restart", IconName::RotateCcw)
                    .disabled(!can_restart)
                    .tooltip(|_, cx| Tooltip::for_action("Hot Restart", &HotRestart, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.send_to_selected("R", cx))),
            )
            .when(self.launching, |this| {
                this.child(
                    Label::new("Starting…")
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
            })
    }

    fn render_app(&self, index: usize, app: &AppProject, cx: &mut Context<Self>) -> impl IntoElement {
        let root = app.root.clone();
        ListItem::new(("app", index))
            .spacing(ListItemSpacing::Sparse)
            .toggle_state(self.selected_app.as_ref() == Some(&app.root))
            .child(
                h_flex()
                    .gap_2()
                    .child(Label::new(app.name.clone()).truncate())
                    .child(
                        Label::new(app.framework.label())
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_run(root.clone(), 0, cx);
            }))
    }

    fn render_device(
        &self,
        index: usize,
        device: &Device,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let key = device.key().to_string();
        let is_busy = self.busy_devices.contains(&key);
        let is_usable = device.state != DeviceState::Unavailable
            && self
                .selected_app()
                .is_none_or(|app| app.framework.supports(device));
        let status = match (is_busy, device.state) {
            (true, _) => Some("Working…"),
            (false, DeviceState::Unavailable) => Some("Not connected"),
            (false, _) => None,
        };
        let icon = device.kind.icon();
        ListItem::new(("device", index))
            .spacing(ListItemSpacing::Sparse)
            .disabled(!is_usable)
            .toggle_state(self.selected_device.as_ref() == Some(&key))
            .start_slot(Icon::new(icon).size(IconSize::Small).color(
                if is_usable && device.state == DeviceState::Running {
                    Color::Success
                } else {
                    Color::Muted
                },
            ))
            .child(
                v_flex()
                    .overflow_hidden()
                    .child(
                        Label::new(device.name.clone())
                            .truncate()
                            .color(if is_usable {
                                Color::Default
                            } else {
                                Color::Disabled
                            }),
                    )
                    .child(
                        Label::new(status.map_or_else(
                            || device.detail.clone(),
                            |status| format!("{} · {status}", device.detail),
                        ))
                        .size(LabelSize::XSmall)
                        .color(Color::Muted)
                        .truncate(),
                    ),
            )
            .when(device.kind.is_virtual() && !is_busy, |this| {
                let device = device.clone();
                let tooltip = if device.state == DeviceState::Off {
                    "Start Device"
                } else {
                    "Shut Down Device"
                };
                this.end_slot(
                    IconButton::new(("power", index), IconName::Power)
                        .icon_size(IconSize::Small)
                        .tooltip(Tooltip::text(tooltip))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_power(device.clone(), window, cx);
                        })),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_device = Some(key.clone());
                cx.notify();
            }))
    }
}

fn spawn_in_terminal(command: LaunchCommand, cwd: PathBuf) -> SpawnInTerminal {
    SpawnInTerminal {
        id: TaskId(format!("device-panel-{}-{}", cwd.display(), command.label)),
        full_label: command.label.clone(),
        label: command.label,
        command_label: format!("{} {}", command.program, command.args.join(" ")),
        command: Some(command.program),
        args: command.args,
        cwd: Some(cwd),
        reveal: RevealStrategy::NoFocus,
        show_summary: true,
        show_command: true,
        show_rerun: false,
        ..Default::default()
    }
}

fn is_manifest(file_name: &str) -> bool {
    matches!(file_name, "pubspec.yaml" | "package.json" | "main.dart")
        || PackageManager::LOCKFILES
            .iter()
            .any(|(lockfile, _)| *lockfile == file_name)
}

fn redirect_reloads(
    app: &AppProject,
    command: &mut LaunchCommand,
    cx: &AsyncWindowContext,
) -> Option<Task<()>> {
    let has_port = |arg: &String| arg.starts_with(web_reload::DEBUG_PORT_FLAG);
    if command.args.iter().any(has_port) {
        return None;
    }
    let base = app
        .web_base
        .clone()
        .or_else(|| web_base::base_from_args(&command.args))?;
    let port = web_reload::free_port().log_err()?;
    command
        .args
        .push(format!("{}={port}", web_reload::DEBUG_PORT_FLAG));
    let executor = cx.background_executor().clone();
    Some(cx.background_spawn(async move {
        web_reload::redirect_reloads(port, base, executor)
            .await
            .log_err();
    }))
}

async fn find_apps(snapshot: &Snapshot, fs: &Arc<dyn Fs>) -> Vec<AppProject> {
    let mut apps = Vec::new();
    for entry in snapshot.files(false, 0) {
        let Some(file_name) = entry.path.file_name() else {
            continue;
        };
        if !matches!(file_name, "pubspec.yaml" | "package.json")
            || entry.path.components().count() > MAX_PROJECT_DEPTH
            || entry
                .path
                .components()
                .any(|component| component == "node_modules")
        {
            continue;
        }
        let Some(directory) = entry.path.parent() else {
            continue;
        };
        let Ok(contents) = fs.load(&snapshot.absolutize(&entry.path)).await else {
            continue;
        };
        let root = snapshot.absolutize(directory);
        let contains = |directory: &util::rel_path::RelPath, name: &str| {
            util::rel_path::RelPath::from_unix_str(name)
                .is_ok_and(|name| snapshot.entry_for_path(&directory.join(name)).is_some())
        };
        apps.extend(if file_name == "pubspec.yaml" {
            let has_platform = ["android", "ios", "web", "macos", "windows", "linux"]
                .into_iter()
                .any(|platform| contains(directory, platform));
            let mut app = AppProject::from_pubspec(&contents, &root).filter(|_| has_platform);
            if let Some(app) = &mut app {
                let worktree_root = snapshot.abs_path();
                app.configurations = load_run_configurations(&root, worktree_root, fs).await;
                app.flutter_program = flutter_program(&root, worktree_root, fs).await;
                app.modules = local_modules(&root, fs).await;
                app.web_base = web_base::web_base(&root, fs).await;
            }
            app.filter(|app| !app.configurations.is_empty())
        } else {
            // Workspaces keep a single lockfile at their root, above the individual apps.
            let package_manager = std::iter::successors(Some(directory), |path| path.parent())
                .find_map(|directory| {
                    PackageManager::LOCKFILES
                        .iter()
                        .find(|(lockfile, _)| contains(directory, lockfile))
                        .map(|(_, package_manager)| *package_manager)
                })
                .unwrap_or(PackageManager::Npm);
            AppProject::from_package_json(&contents, &root, package_manager)
        });
    }
    // The app that brings together the most modules is almost always the one to run.
    apps.sort_by_key(|app| std::cmp::Reverse(app.modules.len()));
    apps
}

impl EventEmitter<PanelEvent> for DevicePanel {}

impl Focusable for DevicePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DevicePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_local = self.project.read(cx).is_local();
        let devtools = self.render_devtools(cx);
        let toolbar = self.render_toolbar(cx).into_any_element();
        let apps = self
            .apps
            .iter()
            .enumerate()
            .map(|(index, app)| self.render_app(index, app, cx).into_any_element())
            .collect::<Vec<_>>();
        let devices = self
            .devices
            .iter()
            .enumerate()
            .map(|(index, device)| self.render_device(index, device, cx).into_any_element())
            .collect::<Vec<_>>();
        let hint = |text: &'static str| {
            div()
                .px_3()
                .py_1()
                .child(Label::new(text).size(LabelSize::Small).color(Color::Muted))
        };
        v_flex()
            .key_context("DevicePanel")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(toolbar)
            .when_some(self.error.clone(), |this, error| {
                this.child(
                    div()
                        .p_2()
                        .child(Label::new(error).size(LabelSize::Small).color(Color::Error)),
                )
            })
            .child(
                v_flex()
                    .id("device-panel-content")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(ListHeader::new("Apps"))
                    .when(apps.is_empty(), |this| {
                        this.child(hint(if is_local {
                            "No Flutter, React Native or web app found in this project."
                        } else {
                            "Running apps isn't supported in remote projects yet."
                        }))
                    })
                    .children(apps)
                    .children(devtools)
                    .child(
                        ListHeader::new("Devices").end_slot(
                            IconButton::new("refresh-devices", IconName::RotateCw)
                                .icon_size(IconSize::Small)
                                .disabled(self.device_scan.is_some())
                                .tooltip(|_, cx| {
                                    Tooltip::for_action("Refresh Devices", &RefreshDevices, cx)
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_devices(cx))),
                        ),
                    )
                    .when(devices.is_empty() && self.device_scan.is_some(), |this| {
                        this.child(hint("Looking for devices…"))
                    })
                    .children(devices),
            )
    }
}

impl Panel for DevicePanel {
    fn persistent_name() -> &'static str {
        "Device Panel"
    }

    fn panel_key() -> &'static str {
        "DevicePanel"
    }

    fn position(&self, _: &Window, _: &App) -> DockPosition {
        self.position
    }

    fn position_is_valid(&self, position: DockPosition) -> bool {
        matches!(position, DockPosition::Left | DockPosition::Right)
    }

    fn set_position(&mut self, position: DockPosition, _: &mut Window, cx: &mut Context<Self>) {
        self.position = position;
        cx.notify();
    }

    fn default_size(&self, _: &Window, _: &App) -> Pixels {
        px(280.)
    }

    fn icon(&self, _: &Window, _: &App) -> Option<IconName> {
        Some(IconName::Screen)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some("Device Panel")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(ToggleFocus)
    }

    fn set_active(&mut self, active: bool, _: &mut Window, cx: &mut Context<Self>) {
        // Querying devices spawns several processes, so only do it while the panel is visible.
        self.polling = active.then(|| {
            cx.spawn(async move |this, cx| {
                while this.update(cx, |this, cx| this.refresh_devices(cx)).is_ok() {
                    cx.background_executor().timer(REFRESH_INTERVAL).await;
                }
            })
        });
    }

    fn activation_priority(&self) -> u32 {
        8
    }
}
