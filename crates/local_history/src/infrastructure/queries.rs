//! Reads the history, always from the newest entry to the oldest.

use anyhow::Result;

use super::store::HistoryStore;
use crate::domain::entry::{Entry, EntryKind};

const COLUMNS: &str = "id, path, kind, time_ms, hash, windows_line_endings, name";
/// More rows than anyone would scroll through.
const MAX_ROWS: usize = 1000;

type Row = (i64, String, i64, i64, String, bool, String);

fn to_entry((id, path, kind, time_ms, hash, windows_line_endings, name): Row) -> Option<Entry> {
    Some(Entry {
        id,
        path,
        kind: EntryKind::from_code(kind)?,
        time_ms,
        hash,
        windows_line_endings,
        name,
    })
}

impl HistoryStore {
    pub fn latest(&self, path: &str) -> Result<Option<Entry>> {
        let row = self.connection.select_row_bound::<&str, Row>(&format!(
            "SELECT {COLUMNS} FROM entries WHERE path = ?1 AND kind <> 4
             ORDER BY id DESC LIMIT 1"
        ))?(path)?;
        Ok(row.and_then(to_entry))
    }

    /// The versions of a file and the labels of the folders that contain it.
    pub fn file_history(&self, path: &str) -> Result<Vec<Entry>> {
        let rows = self.connection.select_bound::<(&str, &str), Row>(&format!(
            "SELECT {COLUMNS} FROM entries WHERE path = ?1
             OR (kind = 4 AND substr(?1, 1, length(path) + 1) = path || ?2)
             ORDER BY id DESC LIMIT {MAX_ROWS}"
        ))?((path, std::path::MAIN_SEPARATOR_STR))?;
        Ok(rows.into_iter().filter_map(to_entry).collect())
    }

    pub fn project_history(&self, roots: &[String]) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for root in roots {
            let rows = self.connection.select_bound::<(&str, &str), Row>(&format!(
                "SELECT {COLUMNS} FROM entries WHERE path = ?1
                 OR substr(path, 1, length(?1) + 1) = ?1 || ?2
                 ORDER BY id DESC LIMIT {MAX_ROWS}"
            ))?((root.as_str(), std::path::MAIN_SEPARATOR_STR))?;
            entries.extend(rows.into_iter().filter_map(to_entry));
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.id));
        entries.dedup_by(|first, second| {
            // A project with more folders has the same label in each of them.
            first.id == second.id
                || (first.kind == EntryKind::Label
                    && second.kind == EntryKind::Label
                    && first.name == second.name
                    && first.time_ms == second.time_ms)
        });
        entries.truncate(MAX_ROWS);
        Ok(entries)
    }

    pub fn content(&self, hash: &str) -> Result<String> {
        self.blobs.read(hash)
    }
}
