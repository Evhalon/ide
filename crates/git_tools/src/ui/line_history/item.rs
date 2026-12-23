use gpui::{EventEmitter, FocusHandle, Focusable};
use ui::prelude::*;
use workspace::Item;

use super::LineHistoryView;

impl EventEmitter<()> for LineHistoryView {}

impl Focusable for LineHistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for LineHistoryView {
    type Event = ();

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        "History for Selection".into()
    }

    fn tab_tooltip_text(&self, _: &App) -> Option<SharedString> {
        Some(self.path.clone())
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::HistoryRerun).color(Color::Muted))
    }

    fn show_toolbar(&self) -> bool {
        false
    }
}
