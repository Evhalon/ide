use std::ops::Range;

use editor::{Editor, RowHighlightOptions};
use gpui::Context;
use text::Point;

use super::chunk_tone::ChunkTone;

struct AddedRows;
struct ModifiedRows;
struct RemovedRows;
struct ConflictRows;
struct HandledRows;

fn clear(editor: &mut Editor, tone: ChunkTone) {
    match tone {
        ChunkTone::Added => editor.clear_row_highlights::<AddedRows>(),
        ChunkTone::Modified => editor.clear_row_highlights::<ModifiedRows>(),
        ChunkTone::Removed => editor.clear_row_highlights::<RemovedRows>(),
        ChunkTone::Conflict => editor.clear_row_highlights::<ConflictRows>(),
        ChunkTone::Handled => editor.clear_row_highlights::<HandledRows>(),
    }
}

/// Colours the rows of every chunk, replacing the previous colours.
pub fn highlight_chunks(
    editor: &mut Editor,
    chunks: impl IntoIterator<Item = (Range<u32>, ChunkTone)>,
    cx: &mut Context<Editor>,
) {
    for tone in ChunkTone::ALL {
        clear(editor, tone);
    }
    let snapshot = editor.buffer().read(cx).snapshot(cx);
    let end_of_text = snapshot.max_point();
    let options = RowHighlightOptions::default();
    for (rows, tone) in chunks {
        if rows.is_empty() {
            continue;
        }
        let start = snapshot.anchor_before(Point::new(rows.start, 0).min(end_of_text));
        let end = snapshot.anchor_before(Point::new(rows.end, 0).min(end_of_text));
        let range = start..end;
        let color = tone.color();
        // The editor merges touching ranges of the same type, so each tone needs its own.
        match tone {
            ChunkTone::Added => editor.highlight_rows::<AddedRows>(range, color, options, cx),
            ChunkTone::Modified => editor.highlight_rows::<ModifiedRows>(range, color, options, cx),
            ChunkTone::Removed => editor.highlight_rows::<RemovedRows>(range, color, options, cx),
            ChunkTone::Conflict => editor.highlight_rows::<ConflictRows>(range, color, options, cx),
            ChunkTone::Handled => editor.highlight_rows::<HandledRows>(range, color, options, cx),
        }
    }
    cx.notify();
}
