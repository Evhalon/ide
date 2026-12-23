//! Opens the tab of a history, or goes back to the one already open.

use editor::Editor;
use gpui::{App, AppContext as _, Context, Window};
use language::Buffer;
use text::{Point, ToPoint as _};
use workspace::Workspace;

use super::history_view::{HistoryView, Target};
use crate::application::eligibility::buffer_path;

/// The selected lines, whole. Without a selection, the line of the cursor.
pub fn selection_target(workspace: &Workspace, cx: &App) -> Option<Target> {
    let editor = workspace.active_item_as::<Editor>(cx)?;
    let editor = editor.read(cx);
    let contents = editor.buffer().read(cx);
    let snapshot = contents.snapshot(cx);
    let selection = editor.selections.newest_anchor().range();
    let (selected, range) = snapshot.anchor_range_to_buffer_anchor_range(selection)?;
    let buffer = contents.buffer(selected.remote_id())?;
    let (start, end) = (range.start.to_point(selected), range.end.to_point(selected));
    // A selection that stops at the start of a line doesn't include it.
    let ends_before_line = end.column == 0 && end.row > start.row;
    let last_row = if ends_before_line {
        end.row - 1
    } else {
        end.row
    };
    let contents: &Buffer = buffer.read(cx);
    let range = contents.anchor_before(Point::new(start.row, 0))
        ..contents.anchor_after(Point::new(last_row, contents.line_len(last_row)));
    let path = buffer_path(&buffer, cx)?;
    Some(Target::Selection {
        path,
        buffer,
        range,
    })
}

pub fn open_history(
    workspace: &mut Workspace,
    target: Target,
    selected_id: Option<i64>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let is_open = |view: &HistoryView| match (&view.target, &target) {
        (Target::File(open), Target::File(path)) => open == path,
        (Target::Project, Target::Project) => true,
        _ => false,
    };
    let open_view = workspace
        .items_of_type::<HistoryView>(cx)
        .find(|view| is_open(view.read(cx)));
    if let Some(view) = open_view {
        workspace.activate_item(&view, true, true, window, cx);
        view.update(cx, |view, cx| view.reload(selected_id, window, cx));
        return;
    }
    let project = workspace.project().clone();
    let handle = workspace.weak_handle();
    let view = cx.new(|cx| HistoryView::new(target, selected_id, project, handle, window, cx));
    workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
}
