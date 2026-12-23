use std::ops::Range;

use imara_diff::{Algorithm, Diff, InternedInput};

use super::chunk::{Chunk, ChunkKind, Side};

/// A block of base rows that one side replaced with its own rows.
struct Hunk {
    side: Side,
    base: Range<u32>,
    rows: Range<u32>,
}

/// Compares both sides with the base. Changes that overlap or touch end up in the same chunk,
/// so between two chunks there is always at least one row that all three versions share.
pub fn merge_chunks(base: &str, left: &str, right: &str) -> Vec<Chunk> {
    let left_rows: Vec<&str> = rows(left).collect();
    let right_rows: Vec<&str> = rows(right).collect();

    let mut hunks = diff(base, left, Side::Left);
    hunks.extend(diff(base, right, Side::Right));
    hunks.sort_by_key(|hunk| (hunk.base.start, hunk.base.end));

    let mut left_cursor = SideCursor::new(Side::Left);
    let mut right_cursor = SideCursor::new(Side::Right);
    let mut chunks = Vec::new();
    let mut hunks = hunks.into_iter().peekable();
    while let Some(first) = hunks.next() {
        let mut base = first.base.clone();
        let mut group = vec![first];
        while let Some(hunk) = hunks.next_if(|hunk| hunk.base.start <= base.end) {
            base.end = base.end.max(hunk.base.end);
            group.push(hunk);
        }

        let (left, left_changed) = left_cursor.advance(&base, &group);
        let (right, right_changed) = right_cursor.advance(&base, &group);
        let kind = match (left_changed, right_changed) {
            (true, false) => ChunkKind::Changed(Side::Left),
            (false, true) => ChunkKind::Changed(Side::Right),
            _ if row_slice(&left_rows, &left) == row_slice(&right_rows, &right) => {
                ChunkKind::SameChange
            }
            _ => ChunkKind::Conflict,
        };
        chunks.push(Chunk {
            kind,
            base,
            left,
            right,
        });
    }
    chunks
}

/// Rows as a buffer counts them: a final newline is followed by one more, empty row. This makes
/// a missing final newline an ordinary change instead of a special case.
fn rows(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .map(|row| row.strip_suffix('\r').unwrap_or(row))
}

fn row_slice<'a, 'b>(rows: &'b [&'a str], range: &Range<u32>) -> &'b [&'a str] {
    rows.get(range.start as usize..range.end as usize)
        .unwrap_or_default()
}

fn diff(base: &str, other: &str, side: Side) -> Vec<Hunk> {
    let mut input: InternedInput<&str> = InternedInput::default();
    input.update_before(rows(base));
    input.update_after(rows(other));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    diff.hunks()
        .map(|hunk| Hunk {
            side,
            base: hunk.before,
            rows: hunk.after,
        })
        .collect()
}

/// Follows one side through the groups, to place it also where it has no changes.
struct SideCursor {
    side: Side,
    base_end: u32,
    rows_end: u32,
}

impl SideCursor {
    fn new(side: Side) -> Self {
        Self {
            side,
            base_end: 0,
            rows_end: 0,
        }
    }

    /// The rows of this side that correspond to `base`, and whether they contain changes.
    fn advance(&mut self, base: &Range<u32>, group: &[Hunk]) -> (Range<u32>, bool) {
        let start = self.rows_end + (base.start - self.base_end);
        let mut changed = false;
        for hunk in group.iter().filter(|hunk| hunk.side == self.side) {
            self.base_end = hunk.base.end;
            self.rows_end = hunk.rows.end;
            changed = true;
        }
        let end = self.rows_end + (base.end - self.base_end);
        self.base_end = base.end;
        self.rows_end = end;
        (start..end, changed)
    }
}
