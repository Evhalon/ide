use std::ops::Range;

/// Equal lines that stay around a change.
const CONTEXT: u32 = 2;

/// The parts of `rows` close to a change, or all of them when there are none. `changes` are the
/// new rows of each change, and are empty where lines were deleted.
pub fn rows_near_changes(
    rows: &Range<u32>,
    changes: impl IntoIterator<Item = Range<u32>>,
) -> Vec<Range<u32>> {
    let mut parts: Vec<Range<u32>> = Vec::new();
    for change in changes {
        if change.end < rows.start || change.start > rows.end {
            continue;
        }
        let start = change.start.saturating_sub(CONTEXT).max(rows.start);
        let end = (change.end + CONTEXT).min(rows.end);
        match parts.last_mut() {
            Some(last) if start <= last.end => last.end = last.end.max(end),
            _ if start < end => parts.push(start..end),
            _ => {}
        }
    }
    if parts.is_empty() {
        parts.push(rows.clone());
    }
    parts
}

/// Where the lines before the new row `end` finish in the older text.
pub fn older_end(end: u32, changes: &[(Range<u32>, Range<u32>)]) -> u32 {
    let before = changes.iter().take_while(|(_, new)| new.start < end).last();
    match before {
        Some((old, new)) => old.end + end.saturating_sub(new.end),
        None => end,
    }
}

/// The first `count` lines, without the last line break.
pub fn first_lines(text: &str, count: u32) -> &str {
    let end: usize = text
        .split_inclusive('\n')
        .take(count as usize)
        .map(str::len)
        .sum();
    let lines = text.get(..end).unwrap_or(text);
    lines.strip_suffix('\n').unwrap_or(lines)
}

#[test]
fn cuts_both_texts_after_the_lines() {
    let changes = [(1..2, 1..3), (5..7, 6..6)];
    assert_eq!(older_end(1, &changes), 1);
    assert_eq!(older_end(2, &changes), 2, "ends inside a change");
    assert_eq!(older_end(4, &changes), 3);
    assert_eq!(older_end(6, &changes), 5, "the deletion comes after");
    assert_eq!(older_end(8, &changes), 9);
    assert_eq!(first_lines("a\nb\nc\n", 2), "a\nb");
    assert_eq!(first_lines("a\nb", 9), "a\nb");
    assert_eq!(first_lines("a", 0), "");
}

#[test]
fn keeps_only_the_lines_near_a_change() {
    let near = |changes: &[Range<u32>]| rows_near_changes(&(10..40), changes.iter().cloned());
    assert_eq!(near(&[0..5, 20..21, 24..24, 35..60]), [18..26, 33..40]);
    assert_eq!(near(&[0..5]), [10..40]);
    assert_eq!(near(&[]), [10..40]);
}
