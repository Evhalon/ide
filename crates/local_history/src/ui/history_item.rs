use std::path::Path;

use gpui::{EventEmitter, FocusHandle, Focusable};
use ui::prelude::*;
use workspace::Item;

use super::history_view::{HistoryView, Target};

impl EventEmitter<()> for HistoryView {}

impl Focusable for HistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for HistoryView {
    type Event = ();

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        let name = |path: &str| {
            let name = Path::new(path).file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        match &self.target {
            Target::File(path) => format!("History: {}", name(path)).into(),
            Target::Selection { path, .. } => format!("Selection history: {}", name(path)).into(),
            Target::Project => "Project history".into(),
        }
    }

    fn tab_tooltip_text(&self, _: &App) -> Option<SharedString> {
        match &self.target {
            Target::File(path) | Target::Selection { path, .. } => Some(path.clone().into()),
            Target::Project => None,
        }
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::HistoryRerun).color(Color::Muted))
    }

    fn show_toolbar(&self) -> bool {
        false
    }
}
