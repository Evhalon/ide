use editor::{Editor, MinimapVisibility};
use gpui::{App, AppContext as _, Entity, SharedString, Window};
use language::{Buffer, language_settings::SoftWrap};

use super::pane::MergePane;

pub fn build_editor(
    buffer: Entity<Buffer>,
    pane: MergePane,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Editor> {
    cx.new(|cx| {
        // Without a project the editor doesn't look for Git changes or conflicts by itself.
        let mut editor = Editor::for_buffer(buffer, None, window, cx);
        editor.set_read_only(pane != MergePane::Result);
        editor.set_soft_wrap_mode(SoftWrap::None, cx);
        editor.set_minimap_visibility(MinimapVisibility::Disabled, window, cx);
        editor.set_show_vertical_scrollbar(pane == MergePane::Right, cx);
        // The sides have their line numbers in the strip next to the result.
        editor.set_show_gutter(pane == MergePane::Result, cx);
        editor.set_show_line_numbers(true, cx);
        editor.set_show_git_diff_gutter(false, cx);
        editor.set_show_code_actions(false, cx);
        editor.set_show_runnables(false, cx);
        editor.set_show_breakpoints(false, cx);
        editor.set_show_bookmarks(false, cx);
        editor
    })
}

/// Branch names have no spaces: anything else is already a description, like "cherry-pick 1a2b3c4".
pub fn pane_label(source: String) -> SharedString {
    if source.contains(' ') {
        source.into()
    } else {
        format!("Changes from {source}").into()
    }
}
