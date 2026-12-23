use std::ops::Range;

use clock::Lamport;
use gpui::Context;
use language::{Buffer, Point};
use text::{Anchor, BufferSnapshot};

/// One end of a chunk in the result.
#[derive(Clone, Copy, Debug)]
enum Edge {
    Top,
    /// Attached to the newline before the row, so that text typed on the rows next to the chunk
    /// stays out of it.
    Row(Anchor),
    Bottom,
}

impl Edge {
    fn new(row: u32, buffer: &BufferSnapshot) -> Self {
        if row == 0 {
            Edge::Top
        } else if row >= buffer.row_count() {
            Edge::Bottom
        } else {
            Edge::Row(buffer.anchor_before(Point::new(row, 0)))
        }
    }

    fn point(&self, buffer: &BufferSnapshot) -> Point {
        match self {
            Edge::Top => Point::zero(),
            Edge::Row(anchor) => buffer.summary_for_anchor(anchor),
            Edge::Bottom => Point::new(buffer.row_count(), 0),
        }
    }
}

/// The rows of a chunk in the result, which follow the edits made around and inside them.
#[derive(Clone, Copy, Debug)]
pub struct ResultRows {
    start: Edge,
    end: Edge,
}

impl ResultRows {
    pub fn new(rows: Range<u32>, buffer: &BufferSnapshot) -> Self {
        Self {
            start: Edge::new(rows.start, buffer),
            end: Edge::new(rows.end, buffer),
        }
    }

    pub fn get(&self, buffer: &BufferSnapshot) -> Range<u32> {
        let start = self.start.point(buffer);
        let end = self.end.point(buffer);
        // An edge in the middle of a row means that the row was joined with one outside of the
        // chunk: leave it out, so that accepting a side never deletes text of others.
        let start_row = start.row + u32::from(start.column > 0);
        start_row..end.row.max(start_row)
    }
}

/// The given rows without the last newline, or `None` if there are no rows.
pub fn rows_text(buffer: &BufferSnapshot, rows: Range<u32>) -> Option<String> {
    let last_row = rows.end.checked_sub(1).filter(|row| *row >= rows.start)?;
    let end = Point::new(last_row, buffer.line_len(last_row));
    Some(
        buffer
            .text_for_range(Point::new(rows.start, 0)..end)
            .collect(),
    )
}

/// Puts whole rows in place of others, adding or removing newlines only where rows appear or
/// disappear. Returns `None` if there was nothing to do.
pub fn replace_rows(
    buffer: &mut Buffer,
    rows: Range<u32>,
    text: Option<String>,
    cx: &mut Context<Buffer>,
) -> Option<Lamport> {
    let row_count = buffer.row_count();
    let max_point = buffer.max_point();
    let row_end = |row: u32| Point::new(row, buffer.line_len(row));
    let (range, text) = match text {
        None if rows.is_empty() => return None,
        None if rows.end < row_count => (
            Point::new(rows.start, 0)..Point::new(rows.end, 0),
            String::new(),
        ),
        None if rows.start == 0 => (Point::zero()..max_point, String::new()),
        None => (row_end(rows.start - 1)..max_point, String::new()),
        Some(text) if !rows.is_empty() => (Point::new(rows.start, 0)..row_end(rows.end - 1), text),
        Some(text) if rows.start < row_count => {
            let start = Point::new(rows.start, 0);
            (start..start, text + "\n")
        }
        Some(text) => (max_point..max_point, format!("\n{text}")),
    };
    buffer.edit([(range, text)], None, cx)
}
