use super::chunk::{Chunk, ChunkKind, Side};
use super::merge::merge_chunks;
use ChunkKind::{Changed, Conflict, SameChange};
use std::ops::Range;

fn chunk(kind: ChunkKind, base: Range<u32>, left: Range<u32>, right: Range<u32>) -> Chunk {
    Chunk {
        kind,
        base,
        left,
        right,
    }
}

#[test]
fn unchanged_files_have_no_chunks() {
    assert_eq!(merge_chunks("", "", ""), []);
    assert_eq!(merge_chunks("a\nb\n", "a\nb\n", "a\nb\n"), []);
}

#[test]
fn separate_changes_shift_the_other_side() {
    assert_eq!(
        merge_chunks(
            "a\nb\nc\nd\ne\n",
            "a\nx\ny\nb\nc\nd\ne\n",
            "a\nb\nc\nd\nE\n"
        ),
        [
            chunk(Changed(Side::Left), 1..1, 1..3, 1..1),
            chunk(Changed(Side::Right), 4..5, 6..7, 4..5),
        ]
    );
}

#[test]
fn deletions() {
    assert_eq!(
        merge_chunks("a\nb\nc\nd\n", "a\nc\nd\n", "a\nb\nc\n"),
        [
            chunk(Changed(Side::Left), 1..2, 1..1, 1..2),
            chunk(Changed(Side::Right), 3..4, 2..3, 3..3),
        ]
    );
}

#[test]
fn same_change_is_not_a_conflict() {
    assert_eq!(
        merge_chunks("a\nb\nc\n", "a\nB\nc\n", "a\nB\nc\n"),
        [chunk(SameChange, 1..2, 1..2, 1..2)]
    );
    assert_eq!(
        merge_chunks("a\nb\nc\n", "a\nc\n", "a\nc\n"),
        [chunk(SameChange, 1..2, 1..1, 1..1)]
    );
}

#[test]
fn overlapping_changes_conflict() {
    assert_eq!(
        merge_chunks("a\nb\nc\nd\ne\n", "a\n1\n2\nd\ne\n", "a\nb\n3\n4\n5\ne\n"),
        [chunk(Conflict, 1..4, 1..4, 1..5)]
    );
}

#[test]
fn touching_changes_conflict() {
    assert_eq!(
        merge_chunks("a\nb\nc\n", "A\nb\nc\n", "a\nB\nc\n"),
        [chunk(Conflict, 0..2, 0..2, 0..2)]
    );
    assert_eq!(
        merge_chunks("a\nb\n", "a\nleft\nb\n", "a\nright\nb\n"),
        [chunk(Conflict, 1..1, 1..2, 1..2)]
    );
}

#[test]
fn a_long_change_chains_several_of_the_other_side() {
    assert_eq!(
        merge_chunks("a\nb\nc\nd\ne\n", "A\nb\nC\nd\ne\n", "1\n2\n3\nd\ne\n"),
        [chunk(Conflict, 0..3, 0..3, 0..3)]
    );
}

#[test]
fn deleted_on_one_side_and_edited_on_the_other() {
    assert_eq!(
        merge_chunks("a\nb\nc\n", "a\nc\n", "a\nB\nc\n"),
        [chunk(Conflict, 1..2, 1..1, 1..2)]
    );
}

#[test]
fn both_added_and_emptied_files() {
    assert_eq!(
        merge_chunks("", "l\n", "r\ns\n"),
        [chunk(Conflict, 0..0, 0..1, 0..2)]
    );
    assert_eq!(
        merge_chunks("", "l\n", "l\n"),
        [chunk(SameChange, 0..0, 0..1, 0..1)]
    );
    assert_eq!(
        merge_chunks("a\nb\n", "", "a\nb\n"),
        [chunk(Changed(Side::Left), 0..2, 0..0, 0..2)]
    );
}

#[test]
fn final_newline() {
    assert_eq!(
        merge_chunks("a\nb\n", "a\nb", "a\nb\n"),
        [chunk(Changed(Side::Left), 2..3, 2..2, 2..3)]
    );
    assert_eq!(
        merge_chunks("a\nb", "a\nB", "a\nb\nc"),
        [chunk(Conflict, 1..2, 1..2, 1..3)]
    );
}

#[test]
fn line_endings_are_not_changes() {
    assert_eq!(
        merge_chunks("a\r\nb\r\n", "a\nb\n", "a\r\nB\r\n"),
        [chunk(Changed(Side::Right), 1..2, 1..2, 1..2)]
    );
}
