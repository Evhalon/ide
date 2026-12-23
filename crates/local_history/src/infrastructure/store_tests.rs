use std::path::Path;

use super::store::{Content, HistoryStore};
use crate::domain::{
    entry::EntryKind::{self, *},
    retention::Limits,
};

const FILE: &str = "/project/a.txt";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn open(directory: &Path) -> HistoryStore {
    HistoryStore::open(directory, Limits::default()).expect("opens the store")
}

fn record(store: &mut HistoryStore, kind: EntryKind, text: &str, now_ms: i64) -> bool {
    let content = Content {
        text,
        windows_line_endings: false,
    };
    store
        .record(FILE, kind, content, now_ms)
        .expect("records the content")
}

fn kinds(store: &HistoryStore, path: &str) -> Vec<EntryKind> {
    let entries = store.file_history(path).expect("reads the history");
    entries.into_iter().map(|entry| entry.kind).collect()
}

#[test]
fn skips_equal_consecutive_contents_and_survives_a_restart() {
    let directory = tempfile::tempdir().expect("creates a folder");
    let mut store = open(directory.path());
    assert!(record(&mut store, Original, "one", 1));
    assert!(record(&mut store, Saved, "two", 2));
    assert!(!record(&mut store, Saved, "two", 3));
    assert!(!record(&mut store, Saved, "a\0b", 4));
    drop(store);

    let store = open(directory.path());
    let entries = store.file_history(FILE).expect("reads the history");
    let contents = entries
        .iter()
        .map(|entry| store.content(&entry.hash).expect("reads the content"))
        .collect::<Vec<_>>();
    assert_eq!(contents, ["two", "one"]);
}

#[test]
fn a_damaged_index_starts_again() {
    let directory = tempfile::tempdir().expect("creates a folder");
    std::fs::write(directory.path().join("index.sqlite"), "x".repeat(8192)).expect("writes");
    let mut store = open(directory.path());
    assert!(record(&mut store, Saved, "one", 1));
    assert_eq!(kinds(&store, FILE), [Saved]);
}

#[test]
fn remembers_deleted_files_only_if_known() {
    let directory = tempfile::tempdir().expect("creates a folder");
    let mut store = open(directory.path());
    record(&mut store, Saved, "one", 1);
    assert!(store.record_deletion(FILE, 2).expect("records"));
    assert!(!store.record_deletion(FILE, 3).expect("records"));
    assert!(!store.record_deletion("/project/b.txt", 3).expect("records"));
    assert_eq!(kinds(&store, FILE), [Deleted, Saved]);
}

#[test]
fn a_renamed_folder_keeps_its_history_and_labels_reach_its_files() {
    let directory = tempfile::tempdir().expect("creates a folder");
    let mut store = open(directory.path());
    record(&mut store, Saved, "one", 1);
    store.put_label("/project", "Before", 2).expect("labels");
    store
        .put_label("/proj", "Another project", 3)
        .expect("labels");
    store.rename("/project", "/moved").expect("renames");
    assert_eq!(kinds(&store, "/moved/a.txt"), [Saved]);
    assert_eq!(kinds(&store, FILE), [Label]);
}

#[test]
fn cleans_up_once_a_day() {
    let directory = tempfile::tempdir().expect("creates a folder");
    let mut store = open(directory.path());
    store.clean_up_if_needed(DAY_MS).expect("cleans up");
    record(&mut store, Saved, "one", 0);
    record(&mut store, Saved, "two", 7 * DAY_MS);
    store.clean_up_if_needed(DAY_MS + 1).expect("cleans up");
    assert_eq!(kinds(&store, FILE).len(), 2);

    let old = store.file_history(FILE).expect("reads")[1].hash.clone();
    store.clean_up_if_needed(8 * DAY_MS).expect("cleans up");
    assert_eq!(kinds(&store, FILE).len(), 1);
    assert!(store.content(&old).is_err());
}
