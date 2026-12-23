use gpui::{Entity, TestAppContext};
use language::Point;

use super::merge_session::MergeSession;
use super::merge_session_tests::{session, text};
use crate::domain::chunk::{Decision::*, Side::*};

fn edit(
    session: &Entity<MergeSession>,
    range: ((u32, u32), (u32, u32)),
    text: &str,
    cx: &mut TestAppContext,
) {
    let result = session.read_with(cx, |session, _| session.result.clone());
    let ((start_row, start_column), (end_row, end_column)) = range;
    let range = Point::new(start_row, start_column)..Point::new(end_row, end_column);
    result.update(cx, |result, cx| result.edit([(range, text)], None, cx));
}

fn undo(session: &Entity<MergeSession>, cx: &mut TestAppContext) {
    let result = session.read_with(cx, |session, _| session.result.clone());
    result.update(cx, |result, cx| result.undo(cx));
}

fn redo(session: &Entity<MergeSession>, cx: &mut TestAppContext) {
    let result = session.read_with(cx, |session, _| session.result.clone());
    result.update(cx, |result, cx| result.redo(cx));
}

fn rows(session: &Entity<MergeSession>, cx: &TestAppContext) -> std::ops::Range<u32> {
    session.read_with(cx, |session, cx| session.result_rows(0, cx))
}

#[gpui::test]
fn chunks_follow_edits_around_them(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl\nc\n", "a\nr\nc\n");
    edit(&session, ((0, 0), (0, 0)), "new\n", cx);
    assert_eq!(rows(&session, cx), 2..3);
    edit(&session, ((1, 1), (1, 1)), " more", cx);
    edit(&session, ((3, 0), (3, 0)), "next ", cx);
    assert_eq!(rows(&session, cx), 2..3);
    edit(&session, ((2, 1), (2, 1)), "\nb2", cx);
    assert_eq!(rows(&session, cx), 2..4);
    session.update(cx, |session, cx| session.accept(0, Left, cx));
    assert_eq!(text(&session, cx), "new\na more\nl\nnext c\n");
}

#[gpui::test]
fn accepting_never_deletes_rows_joined_to_the_chunk(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl\nc\n", "a\nr\nc\n");
    edit(&session, ((1, 1), (2, 0)), "", cx);
    assert_eq!(text(&session, cx), "a\nbc\n");
    session.update(cx, |session, cx| session.accept(0, Left, cx));
    assert_eq!(text(&session, cx), "a\nl\nbc\n");
}

#[gpui::test]
fn a_chunk_deleted_by_hand_can_still_be_accepted(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl\nc\n", "a\nr\nc\n");
    edit(&session, ((1, 0), (2, 0)), "", cx);
    assert_eq!(rows(&session, cx), 1..1);
    session.update(cx, |session, cx| session.accept(0, Left, cx));
    assert_eq!(text(&session, cx), "a\nl\nc\n");
}

#[gpui::test]
fn undoing_an_accept_makes_the_chunk_pending_again(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl1\nl2\nc\n", "a\nc\n");
    session.update(cx, |session, cx| {
        session.accept(0, Right, cx);
        session.accept(0, Left, cx);
    });
    assert_eq!(text(&session, cx), "a\nl1\nl2\nc\n");

    undo(&session, cx);
    assert_eq!(text(&session, cx), "a\nc\n");
    assert_eq!(rows(&session, cx), 1..1);
    undo(&session, cx);
    assert_eq!(text(&session, cx), "a\nb\nc\n");
    assert_eq!(rows(&session, cx), 1..2);
    session.read_with(cx, |session, _| {
        assert_eq!(session.decision(0, Right), Pending);
        assert_eq!(session.remaining(), (0, 1));
    });

    redo(&session, cx);
    redo(&session, cx);
    assert_eq!(text(&session, cx), "a\nl1\nl2\nc\n");
    assert_eq!(rows(&session, cx), 1..3);
    session.read_with(cx, |session, _| assert_eq!(session.remaining(), (0, 0)));
}

#[gpui::test]
fn applying_many_changes_is_one_undo_step(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\nd", "A\nb\nc\nd", "a\nb\nC1\nC2\nd");
    session.update(cx, |session, cx| session.apply_non_conflicting(None, cx));
    assert_eq!(text(&session, cx), "A\nb\nC1\nC2\nd");
    undo(&session, cx);
    assert_eq!(text(&session, cx), "a\nb\nc\nd");
    session.read_with(cx, |session, _| assert_eq!(session.remaining(), (2, 0)));

    session.update(cx, |session, cx| session.accept_all(Right, cx));
    undo(&session, cx);
    assert_eq!(text(&session, cx), "a\nb\nc\nd");
    session.read_with(cx, |session, cx| {
        assert_eq!(session.remaining(), (2, 0));
        assert_eq!(session.result_rows(1, cx), 2..3);
    });
}
