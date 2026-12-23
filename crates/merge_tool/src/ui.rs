mod button;
mod chunk_buttons;
mod chunk_tone;
mod completion_banner;
mod conflict_button;
mod connectors;
mod footer;
mod gutter;
mod header;
mod highlights;
mod line_numbers;
mod merge_actions;
mod merge_item;
mod merge_render;
mod merge_view;
mod next_file;
mod open;
mod pane;
mod pane_editor;
mod scroll_map;
mod scroll_sync;
mod summary;
#[cfg(test)]
mod tests;
mod toolbar;

use gpui::{App, actions};
use workspace::Workspace;

pub use conflict_button::ConflictButton;

actions!(
    merge_tool,
    [
        /// Opens the merge tool for the current file, or for the first file with conflicts.
        OpenMergeTool
    ]
);

pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| open::register(workspace))
        .detach();
}
