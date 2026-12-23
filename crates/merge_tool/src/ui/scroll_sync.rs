use editor::{
    DisplayPoint,
    display_map::{DisplayRow, DisplaySnapshot, ToDisplayPoint as _},
};
use gpui::{Context, Window, point};
use text::{Bias, Point};

use super::{merge_view::MergeView, pane::MergePane, scroll_map::map_row};

/// Folded and wrapped lines make the rows on screen differ from the rows of the buffer.
pub fn buffer_row(display_row: f64, snapshot: &DisplaySnapshot) -> f64 {
    let whole = display_row
        .floor()
        .min(f64::from(snapshot.max_point().row().0));
    let top = DisplayPoint::new(DisplayRow(whole as u32), 0);
    let row = snapshot.display_point_to_point(top, Bias::Left).row;
    f64::from(row) + (display_row - whole)
}

pub fn display_row(buffer_row: f64, snapshot: &DisplaySnapshot) -> f64 {
    let last_row = snapshot.buffer_snapshot().max_point().row;
    let whole = buffer_row.floor().min(f64::from(last_row));
    let top = Point::new(whole as u32, 0).to_display_point(snapshot);
    f64::from(top.row().0) + (buffer_row - whole)
}

impl MergeView {
    /// Moves the other panes after `pane` was scrolled by the user or by its own editor.
    pub(super) fn follow_scroll(
        &mut self,
        pane: MergePane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position =
            self.editors[pane.index()].update(cx, |editor, cx| editor.scroll_position(cx));
        // The panes moved from here report a scroll too: following it would never settle.
        if (position.y - self.synced_scroll[pane.index()]).abs() < 0.001 {
            cx.notify();
            return;
        }
        self.scroll_leader = pane;
        self.align_panes(window, cx);
    }

    /// Puts the other panes at the rows that match the last scrolled one.
    pub(super) fn align_panes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let leader = self.scroll_leader;
        let chunks = self.chunk_rows(cx);
        let (leader_scroll, row) = self.editors[leader.index()].update(cx, |editor, cx| {
            let scroll = editor.scroll_position(cx).y;
            (scroll, buffer_row(scroll, &editor.display_snapshot(cx)))
        });
        self.synced_scroll[leader.index()] = leader_scroll;
        for pane in MergePane::ALL {
            if pane == leader {
                continue;
            }
            let pairs = chunks
                .iter()
                .map(|rows| (rows.in_pane(leader).clone(), rows.in_pane(pane).clone()));
            let target = map_row(row, pairs);
            self.synced_scroll[pane.index()] =
                self.editors[pane.index()].update(cx, |editor, cx| {
                    let x = editor.scroll_position(cx).x;
                    let y = display_row(target, &editor.display_snapshot(cx));
                    editor.set_scroll_position(point(x, y), window, cx);
                    // The editor may stop before the requested row, at the end of the file.
                    editor.scroll_position(cx).y
                });
        }
        cx.notify();
    }
}
