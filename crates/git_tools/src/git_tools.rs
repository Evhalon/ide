mod application;
mod domain;
mod infrastructure;
mod ui;

use gpui::App;

pub fn init(cx: &mut App) {
    ui::init(cx);
}
