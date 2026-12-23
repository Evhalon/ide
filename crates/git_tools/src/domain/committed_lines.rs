use std::ops::Range;

/// Finds the lines of the committed file behind the selected ones. `changes` are the differences
/// from the committed text to the current one, in order. Returns `None` when every selected line
/// is new. Rows start from zero and the end is excluded.
pub fn committed_lines(
    selected: Range<u32>,
    changes: &[(Range<u32>, Range<u32>)],
    committed_line_count: u32,
) -> Option<Range<u32>> {
    let mut found: Option<Range<u32>> = None;
    let mut extend = |rows: Range<u32>| {
        let rows = rows.start..rows.end.min(committed_line_count);
        if rows.start >= rows.end {
            return;
        }
        found = Some(match &found {
            Some(found) => found.start.min(rows.start)..found.end.max(rows.end),
            None => rows,
        });
    };
    let mut old_row = 0;
    let mut new_row = 0;
    let end = (u32::MAX..u32::MAX, u32::MAX..u32::MAX);
    for (old, new) in changes.iter().chain([&end]) {
        let start = selected.start.max(new_row);
        let stop = selected.end.min(new.start);
        if start < stop {
            extend(old_row + (start - new_row)..old_row + (stop - new_row));
        }
        if selected.start < new.end && new.start < selected.end {
            extend(old.clone());
        }
        old_row = old.end;
        new_row = new.end;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_lines_moved_by_other_edits() {
        let inserted_above = [(0..0, 0..2)];
        assert_eq!(committed_lines(3..5, &inserted_above, 10), Some(1..3));
        let removed_above = [(0..2, 0..0)];
        assert_eq!(committed_lines(0..1, &removed_above, 10), Some(2..3));
        assert_eq!(committed_lines(2..4, &[], 10), Some(2..4));
    }

    #[test]
    fn a_changed_line_stands_for_the_ones_it_replaced() {
        assert_eq!(committed_lines(2..3, &[(1..4, 1..3)], 10), Some(1..4));
        assert_eq!(committed_lines(0..5, &[(1..2, 1..3)], 10), Some(0..4));
    }

    #[test]
    fn new_lines_have_no_history() {
        assert_eq!(committed_lines(1..2, &[(1..1, 1..3)], 10), None);
        // The empty row after the last line break isn't a line for Git.
        assert_eq!(committed_lines(3..4, &[], 3), None);
    }
}
