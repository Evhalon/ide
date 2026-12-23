use super::*;

/// Real output of `git log -L6,7:"b c.txt"`, where `five` is older than a rename.
const LINES: &str = "\u{1e}98a63f388a78416462a8f6661645690594ff6395\x001a7a8d8\x00Ada\x001798015224\x00ren+six\x00ren+six\n\nbody line\n\x00\n\ndiff --git a/è a.txt b/b c.txt\n--- a/è a.txt\t\n+++ b/b c.txt\t\n@@ -6,2 +6,2 @@\n FIVE\n-6\n+SIX\n\u{1e}1505e56\x003fe3838\x00Ada\x001798015223\x00five\x00five\n\x00\n\ndiff --git a/è a.txt b/è a.txt\n--- a/è a.txt\t\n+++ b/è a.txt\t\n@@ -5,2 +5,2 @@\n-5\n+FIVE\n 6\n\u{1e}3fe3838\x00\x00Ada\x001798015222\x00one\x00one\n\x00\n\ndiff --git a/è a.txt b/è a.txt\n--- /dev/null\n+++ b/è a.txt\t\n@@ -0,0 +5,2 @@\n+5\n+6\n";

const FILE: &str = "\u{1e}9da1806\x0098a63f3\x00Ada\x001798015225\x00del7\x00del7\n\x00\x00\nb c.txt\x00\u{1e}98a63f388a78416462a8f6661645690594ff6395\x001a7a8d8\x00Ada\x001798015224\x00ren+six\x00ren+six\n\x00\x00\nb c.txt\x00\u{1e}1a7a8d8\x001505e56\x00Ada\x001798015224\x00top\x00top\n\x00\x00\nè a.txt\x00\u{1e}1505e56\x003fe3838\x00Ada\x001798015223\x00five\x00five\n\x00\x00\nè a.txt\x00\u{1e}3fe3838\x00\x00Ada\x001798015222\x00one\x00one\n\x00\x00\nè a.txt\x00";

fn all() -> Vec<Revision> {
    merge_histories(
        parse_file_history(FILE, "b c.txt"),
        parse_line_history(LINES, "b c.txt"),
    )
}

fn head() -> KnownLines {
    KnownLines {
        revision: "9da1806".into(),
        path: "b c.txt".into(),
        rows: 5..7,
    }
}

#[test]
fn reads_the_changes_of_the_lines_across_a_rename() {
    let revisions = parse_line_history(LINES, "b c.txt");
    assert_eq!(revisions.len(), 3);
    assert_eq!(revisions[0].short_sha(), "98a63f3");
    assert_eq!(revisions[0].message, "ren+six\n\nbody line");
    assert_eq!(revisions[0].path, "b c.txt");
    let change = revisions[0].change.as_ref().expect("has a change");
    assert_eq!(change.old_path.as_deref(), Some("è a.txt"));
    assert_eq!((&change.old_rows, &change.new_rows), (&(5..7), &(5..7)));
    let first = revisions[2].change.as_ref().expect("has a change");
    assert_eq!(first.old_path, None);
    assert_eq!((&first.old_rows, &first.new_rows), (&(0..0), &(4..6)));
    assert_eq!(revisions[2].parent, None);
    assert!(parse_line_history("", "a").is_empty());
}

#[test]
fn the_text_of_a_patch_is_never_a_header() {
    let output = "\u{1e}a\x00b\x00Ada\x001\x00s\x00s\x00\n\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n--- a/fake\n+++ b/fake\n";
    let revisions = parse_line_history(output, "x");
    assert_eq!(revisions[0].path, "x");
    let change = revisions[0].change.as_ref().expect("has a change");
    assert_eq!((&change.old_rows, &change.new_rows), (&(0..1), &(0..2)));
}

#[test]
fn keeps_every_revision_and_marks_the_changes() {
    let changed: Vec<_> = all().iter().map(|each| each.change.is_some()).collect();
    assert_eq!(changed, [false, true, false, true, true]);
    // A commit that only `git log -L` found.
    let mut file = parse_file_history(FILE, "b c.txt");
    file.remove(1);
    let merged = merge_histories(file, parse_line_history(LINES, "b c.txt"));
    assert_eq!(merged.len(), 5);
    assert_eq!(merged[0].short_sha(), "98a63f3");
}

#[test]
fn finds_lines_moved_by_other_commits() {
    let revisions = all();
    let source = |index| diff_source(&revisions, index, &head()).expect("is in the list");
    assert_eq!(source(0).new_rows, NewRows::SameAs(head()));
    assert_eq!(source(1).new_rows, NewRows::Known(5..7));
    let moved = source(2);
    assert_eq!(moved.old, Some(("1505e56".into(), "è a.txt".into())));
    assert_eq!(
        moved.new_rows,
        NewRows::SameAs(KnownLines {
            revision: "1a7a8d8".into(),
            path: "è a.txt".into(),
            rows: 5..7,
        })
    );
    assert_eq!(source(4).old, None);

    let mut before = revisions.clone();
    before.push(Revision {
        change: None,
        ..revisions[2].clone()
    });
    let source = diff_source(&before, 5, &head()).expect("is in the list");
    assert_eq!(source.new_rows, NewRows::Missing);
}
