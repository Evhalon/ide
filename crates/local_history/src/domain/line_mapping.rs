//! Follows a block of lines from a version of a file to an older one.

use std::ops::Range;

/// Changed rows: `.0` in the older version, `.1` in the newer one.
pub type RowHunk = (Range<u32>, Range<u32>);

/// Maps rows of the newer version to the older one. A hunk that touches the
/// block belongs to it whole, so nothing that changed with it gets lost.
pub fn map_rows_to_older(rows: Range<u32>, hunks: &[RowHunk]) -> Range<u32> {
    let mut start = i64::from(rows.start);
    let mut end = i64::from(rows.end);
    for (older, newer) in hunks {
        let shift = i64::from(older.end) - i64::from(newer.end);
        if newer.end <= rows.start {
            start = i64::from(rows.start) + shift;
            end = i64::from(rows.end) + shift;
        } else if newer.start < rows.end {
            if newer.start < rows.start {
                start = i64::from(older.start);
            }
            end = if newer.end >= rows.end {
                i64::from(older.end)
            } else {
                i64::from(rows.end) + shift
            };
        } else {
            break;
        }
    }
    let to_row = |row: i64| u32::try_from(row).unwrap_or(0);
    to_row(start)..to_row(end.max(start))
}

/// The bytes of `text` covered by whole `rows`, line endings included.
pub fn byte_range(text: &str, rows: &Range<u32>) -> Range<usize> {
    let line_start = |row: u32| {
        if row == 0 {
            return 0;
        }
        text.match_indices('\n')
            .nth(row as usize - 1)
            .map_or(text.len(), |(offset, _)| offset + 1)
    };
    let start = line_start(rows.start);
    start..line_start(rows.end).max(start)
}

pub fn text_of_rows<'a>(text: &'a str, rows: &Range<u32>) -> &'a str {
    text.get(byte_range(text, rows)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_above_shift_the_rows() {
        // Two lines were added above, one below.
        let hunks = [(0..0, 0..2), (8..8, 10..11)];
        assert_eq!(map_rows_to_older(5..7, &hunks), 3..5);
    }

    #[test]
    fn a_change_inside_resizes_the_rows() {
        assert_eq!(map_rows_to_older(2..6, &[(3..4, 3..5)]), 2..5);
    }

    #[test]
    fn a_change_across_the_edge_is_taken_whole() {
        assert_eq!(map_rows_to_older(4..6, &[(2..5, 3..5)]), 2..6);
        assert_eq!(map_rows_to_older(4..6, &[(5..9, 5..8)]), 4..9);
    }

    #[test]
    fn lines_added_later_map_to_nothing() {
        assert_eq!(map_rows_to_older(4..6, &[(4..4, 4..6)]), 4..4);
    }

    #[test]
    fn slices_whole_lines() {
        let text = "a\nb\nc";
        assert_eq!(text_of_rows(text, &(1..2)), "b\n");
        assert_eq!(text_of_rows(text, &(1..3)), "b\nc");
        assert_eq!(text_of_rows(text, &(7..9)), "");
        assert_eq!(text_of_rows(text, &(0..0)), "");
    }
}
