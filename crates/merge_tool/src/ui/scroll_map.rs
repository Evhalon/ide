use std::ops::Range;

/// Finds the row of one pane that corresponds to `row` in another.
///
/// Unchanged rows match one to one. Inside a chunk the position is proportional, so a long block
/// and a short one start and end together. `chunks` holds the (from, to) rows in document order.
pub fn map_row(row: f64, chunks: impl IntoIterator<Item = (Range<u32>, Range<u32>)>) -> f64 {
    let mut from_end = 0.;
    let mut to_end = 0.;
    for (from, to) in chunks {
        let from_start = f64::from(from.start);
        if row < from_start {
            break;
        }
        if row < f64::from(from.end) {
            let progress = (row - from_start) / f64::from(from.end - from.start);
            let length = f64::from(to.end.saturating_sub(to.start));
            return f64::from(to.start) + progress * length;
        }
        if row == from_start {
            return f64::from(to.start);
        }
        from_end = f64::from(from.end);
        to_end = f64::from(to.end);
    }
    to_end + (row - from_end)
}

#[cfg(test)]
mod tests {
    use super::map_row;

    #[test]
    fn unchanged_rows_match_one_to_one() {
        assert_eq!(map_row(7.5, []), 7.5);
        assert_eq!(map_row(2., [(4..6, 4..9)]), 2.);
    }

    #[test]
    fn rows_after_a_chunk_are_shifted_by_its_growth() {
        let chunks = [(4..6, 4..9), (10..10, 13..15)];
        assert_eq!(map_row(8.25, chunks.clone()), 11.25);
        assert_eq!(map_row(12., chunks), 17.);
    }

    #[test]
    fn rows_inside_a_chunk_are_proportional() {
        assert_eq!(map_row(4., [(4..6, 4..8)]), 4.);
        assert_eq!(map_row(5., [(4..6, 4..8)]), 6.);
        assert_eq!(map_row(5., [(4..6, 4..4)]), 4.);
    }

    #[test]
    fn an_insertion_point_maps_to_the_start_of_the_inserted_block() {
        assert_eq!(map_row(3., [(3..3, 3..6)]), 3.);
        assert_eq!(map_row(4., [(3..3, 3..6)]), 7.);
    }

    #[test]
    fn mapping_there_and_back_returns_to_the_same_row() {
        let forward = [(2..5, 2..3), (8..9, 6..10)];
        let backward = forward.clone().map(|(from, to)| (to, from));
        for row in [0., 1.5, 2., 4., 6., 8.5, 20.] {
            let mapped = map_row(row, forward.clone());
            assert!((map_row(mapped, backward.clone()) - row).abs() < 1e-9);
        }
    }
}
