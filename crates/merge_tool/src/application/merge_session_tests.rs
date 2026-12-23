use gpui::{AppContext as _, Entity, TestAppContext};
use settings::SettingsStore;

use super::merge_session::{MergeSession, MergeSources};
use crate::domain::chunk::{ChunkKind, Decision::*, Side::*};

pub fn session(
    cx: &mut TestAppContext,
    base: &str,
    left: &str,
    right: &str,
) -> Entity<MergeSession> {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
    });
    let sources = MergeSources {
        base: base.into(),
        left: left.into(),
        right: right.into(),
        left_label: "main".into(),
        right_label: "feature".into(),
    };
    cx.new(|cx| MergeSession::new(sources, None, None, cx))
}

pub fn text(session: &Entity<MergeSession>, cx: &TestAppContext) -> String {
    session.read_with(cx, |session, cx| session.result_text(cx))
}

#[gpui::test]
fn starts_from_the_base_and_applies_what_does_not_conflict(cx: &mut TestAppContext) {
    // Left changes `a`, both change `c` in the same way, right changes `e`, `g` conflicts.
    let session = session(
        cx,
        "a\nb\nc\nd\ne\nf\ng\n",
        "A\nb\nC\nd\ne\nf\nleft\n",
        "a\nb\nC\nd\nE1\nE2\nf\nright\n",
    );
    session.read_with(cx, |session, cx| {
        assert!(session.left.read(cx).read_only() && session.right.read(cx).read_only());
        assert!(!session.result.read(cx).read_only());
        assert_eq!(session.chunks()[1].kind, ChunkKind::SameChange);
        assert_eq!(session.remaining(), (3, 1));
    });
    session.update(cx, |session, cx| {
        session.apply_non_conflicting(Some(Left), cx)
    });
    assert_eq!(text(&session, cx), "A\nb\nC\nd\ne\nf\ng\n");
    session.update(cx, |session, cx| {
        assert_eq!(session.remaining(), (1, 1));
        assert_eq!(session.decision(1, Right), Accepted);
        session.apply_non_conflicting(None, cx);
        assert_eq!(session.remaining(), (0, 1));
        assert_eq!(session.result_rows(3, cx), 7..8);
    });
    assert_eq!(text(&session, cx), "A\nb\nC\nd\nE1\nE2\nf\ng\n");
}

#[gpui::test]
fn the_second_side_of_a_conflict_goes_below_the_first(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl1\nl2\nc\n", "a\nr\nc\n");
    session.update(cx, |session, cx| {
        session.accept(0, Right, cx);
        assert_eq!(session.result_rows(0, cx), 1..2);
        assert_eq!(session.remaining(), (0, 1));
        session.accept(0, Right, cx);
        session.accept(0, Left, cx);
        assert_eq!(session.result_rows(0, cx), 1..4);
        assert_eq!(session.remaining(), (0, 0));
    });
    assert_eq!(text(&session, cx), "a\nr\nl1\nl2\nc\n");
}

#[gpui::test]
fn ignoring_leaves_the_text_alone(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\n", "a\nl\nc\n", "a\nr\nc\n");
    session.update(cx, |session, cx| {
        session.ignore(0, Left, cx);
        assert_eq!(session.remaining(), (0, 1));
        session.accept(0, Left, cx);
        assert_eq!(session.decision(0, Left), Ignored);
        session.ignore(0, Right, cx);
        assert!(session.is_handled(0));
    });
    assert_eq!(text(&session, cx), "a\nb\nc\n");
}

#[gpui::test]
fn accepting_a_whole_side(cx: &mut TestAppContext) {
    let session = session(cx, "a\nb\nc\nd", "A\nb\nc\nd\ne\n", "a\nb\nC1\nC2\nd");
    session.update(cx, |session, cx| {
        session.accept(0, Left, cx);
        session.accept_all(Right, cx);
        assert_eq!(session.remaining(), (0, 0));
        assert_eq!(session.decision(0, Left), Ignored);
        assert_eq!(session.result_rows(1, cx), 2..4);
    });
    assert_eq!(text(&session, cx), "a\nb\nC1\nC2\nd");
}

#[gpui::test]
fn files_added_on_both_sides_and_final_newlines(cx: &mut TestAppContext) {
    let added = session(cx, "", "l\n", "r\n");
    added.update(cx, |session, cx| {
        session.accept(0, Left, cx);
        session.accept(0, Right, cx);
    });
    assert_eq!(text(&added, cx), "l\nr\n");

    let unterminated = session(cx, "a\nb", "a\nl", "a");
    unterminated.update(cx, |session, cx| {
        session.accept(0, Right, cx);
        assert_eq!(session.result_rows(0, cx), 1..1);
        session.accept(0, Left, cx);
        assert_eq!(session.result_rows(0, cx), 1..2);
    });
    assert_eq!(text(&unterminated, cx), "a\nl");
}

#[gpui::test]
fn keeps_windows_line_endings(cx: &mut TestAppContext) {
    let session = session(cx, "", "l1\r\nl2\r\n", "r\r\n");
    session.update(cx, |session, cx| session.accept(0, Left, cx));
    assert_eq!(text(&session, cx), "l1\r\nl2\r\n");
}
