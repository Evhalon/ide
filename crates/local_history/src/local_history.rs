//! Local history: the versions of the files of a project, kept apart from Git.

mod application;
mod domain;
mod infrastructure;
mod ui;

use gpui::App;

use application::service::HistoryService;

pub fn init(cx: &mut App) {
    let service = HistoryService::new(paths::data_dir().join("local_history"), false, cx);
    init_with_service(service, cx);
}

fn init_with_service(service: HistoryService, cx: &mut App) {
    cx.set_global(service);
    ui::workspace_actions::register(cx);
}
