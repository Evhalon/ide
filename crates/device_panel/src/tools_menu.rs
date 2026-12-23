use gpui::{Action, Anchor, App, Context, Entity, WeakEntity, Window, px};
use ui::{ButtonLike, ContextMenu, ContextMenuEntry, PopoverMenu, Tooltip, prelude::*};
use util::ResultExt as _;
use workspace::Workspace;

const BUTTON_SIZE: Pixels = px(34.);

/// The rail button that lists every tool, including the ones that aren't panels.
pub(crate) struct ToolsMenu {
    workspace: WeakEntity<Workspace>,
}

impl ToolsMenu {
    pub(crate) fn new(workspace: WeakEntity<Workspace>) -> Self {
        Self { workspace }
    }
}

/// A tool as (label, icon, action name, action arguments). Tools live in many crates, so their
/// actions are looked up by name instead of making this crate depend on all of them.
type Tool = (&'static str, IconName, &'static str, Option<&'static str>);

const TODO_SEARCH: &str =
    r#"{"query": "\\b(TODO|FIXME)\\b", "regex": true, "case_sensitive": true}"#;

const EDITING: &[Tool] = &[
    ("Bookmarks", IconName::Bookmark, "editor::ViewBookmarks", None),
    ("Find", IconName::MagnifyingGlass, "pane::DeploySearch", None),
    ("Structure", IconName::ListTree, "outline_panel::ToggleFocus", None),
    ("Hierarchy", IconName::Split, "call_hierarchy::ShowIncomingCalls", None),
    ("Problems", IconName::Warning, "diagnostics::Deploy", None),
    ("TODO", IconName::ListTodo, "pane::DeploySearch", Some(TODO_SEARCH)),
    ("Semantic Tokens Inspector", IconName::Eye, "dev::OpenHighlightsTreeView", None),
    ("Code Suggestions", IconName::Copilot, "edit_prediction::ToggleMenu", None),
];

const RUNNING: &[Tool] = &[
    ("Run", IconName::PlayOutlined, "device_panel::ToggleFocus", None),
    ("Debug", IconName::Debug, "debug_panel::ToggleFocus", None),
    ("Services", IconName::Server, "task::Spawn", None),
    ("Coverage", IconName::Check, "device_panel::RunCoverage", None),
];

const FLUTTER: &[Tool] = &[
    ("Flutter Inspector", IconName::Crosshair, "device_panel::OpenInspector", None),
    ("Profiler", IconName::Flame, "device_panel::OpenProfiler", None),
    ("Memory", IconName::Binary, "device_panel::OpenMemory", None),
    ("App Inspection", IconName::Public, "device_panel::OpenAppInspection", None),
    ("App Links Assistant", IconName::Link, "device_panel::OpenDeepLinks", None),
];

fn action(tool: &Tool, cx: &App) -> Option<Box<dyn Action>> {
    let (_, _, name, arguments) = tool;
    let arguments = arguments.and_then(|arguments| serde_json::from_str(arguments).log_err());
    cx.build_action(name, arguments).log_err()
}

fn build(
    workspace: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ContextMenu> {
    // Editor tools such as Hierarchy act on the file in front, not on the menu.
    let focus_handle = workspace
        .upgrade()
        .and_then(|workspace| workspace.read(cx).active_item(cx))
        .map(|item| item.item_focus_handle(cx));
    ContextMenu::build(window, cx, move |mut menu, _, cx| {
        if let Some(focus_handle) = focus_handle {
            menu = menu.context(focus_handle);
        }
        for (index, group) in [EDITING, RUNNING, FLUTTER].into_iter().enumerate() {
            if index > 0 {
                menu = menu.separator();
            }
            for tool in group {
                let Some(action) = action(tool, cx) else {
                    continue;
                };
                let to_dispatch = action.boxed_clone();
                menu = menu.item(
                    ContextMenuEntry::new(tool.0)
                        .icon(tool.1)
                        .icon_color(Color::Muted)
                        .action(action)
                        .handler(move |window, cx| {
                            window.dispatch_action(to_dispatch.boxed_clone(), cx)
                        }),
                );
            }
        }
        menu
    })
}

impl Render for ToolsMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors();
        let workspace = self.workspace.clone();
        div()
            .rounded_full()
            .border_1()
            .border_color(colors.border_variant)
            .bg(colors.surface_background)
            .child(
                PopoverMenu::new("tools-menu")
                    .trigger_with_tooltip(
                        ButtonLike::new_rounded_all("more-tools")
                            .width(BUTTON_SIZE)
                            .height(BUTTON_SIZE.into())
                            .child(Icon::new(IconName::Ellipsis).size(IconSize::Small)),
                        Tooltip::text("More Tools"),
                    )
                    .anchor(Anchor::TopLeft)
                    .attach(Anchor::TopRight)
                    .menu(move |window, cx| Some(build(&workspace, window, cx))),
            )
    }
}
