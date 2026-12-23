use gpui::{Context, TaskExt as _, Window, actions};
use terminal_view::terminal_panel::TerminalPanel;
use workspace::Workspace;

use crate::{DevicePanel, coverage, devtools, spawn_in_terminal};

actions!(
    device_panel,
    [
        /// Opens the widget inspector of the running Flutter app.
        OpenInspector,
        /// Opens the profiler of the running Flutter app.
        OpenProfiler,
        /// Shows the memory use of the running Flutter app.
        OpenMemory,
        /// Shows the network traffic of the running Flutter app.
        OpenAppInspection,
        /// Checks the deep links of the running Flutter app.
        OpenDeepLinks,
        /// Runs the tests of the selected app and reports their coverage.
        RunCoverage,
    ]
);

pub(crate) fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &OpenInspector, window, cx| {
        open_devtools(workspace, "inspector", window, cx)
    });
    workspace.register_action(|workspace, _: &OpenProfiler, window, cx| {
        open_devtools(workspace, "performance", window, cx)
    });
    workspace.register_action(|workspace, _: &OpenMemory, window, cx| {
        open_devtools(workspace, "memory", window, cx)
    });
    workspace.register_action(|workspace, _: &OpenAppInspection, window, cx| {
        open_devtools(workspace, "network", window, cx)
    });
    workspace.register_action(|workspace, _: &OpenDeepLinks, window, cx| {
        open_devtools(workspace, "deep-links", window, cx)
    });
    workspace.register_action(|workspace, _: &RunCoverage, window, cx| {
        run_coverage(workspace, window, cx)
    });
}

fn open_devtools(
    workspace: &mut Workspace,
    page: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let url = workspace
        .panel::<DevicePanel>(cx)
        .and_then(|panel| panel.read(cx).devtools_url(cx))
        .and_then(|url| devtools::page_url(&url, page));
    match url {
        Some(url) => cx.open_url(&url),
        None => explain(
            workspace,
            "This tool needs a running Flutter app: start one with Run, then open it again.",
            window,
            cx,
        ),
    }
}

fn run_coverage(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let app = workspace
        .panel::<DevicePanel>(cx)
        .and_then(|panel| panel.read(cx).selected_app().cloned());
    let Some((app, terminal_panel)) = app.zip(workspace.panel::<TerminalPanel>(cx)) else {
        explain(workspace, "Coverage needs an app to test.", window, cx);
        return;
    };
    let task = spawn_in_terminal(coverage::command(&app), app.root);
    terminal_panel
        .update(cx, |panel, cx| panel.spawn_task(&task, window, cx))
        .detach_and_log_err(cx);
}

/// Shows why a tool can't open, next to the controls that fix it.
fn explain(
    workspace: &mut Workspace,
    message: &'static str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.open_panel::<DevicePanel>(window, cx);
    if let Some(panel) = workspace.panel::<DevicePanel>(cx) {
        panel.update(cx, |panel, cx| {
            panel.error = Some(message.into());
            cx.notify();
        });
    }
}
