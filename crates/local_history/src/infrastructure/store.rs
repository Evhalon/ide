//! Writes the history to disk. Everything here blocks: background only.

use std::path::Path;

use anyhow::Result;
use sqlez::connection::Connection;

use super::{blobs::BlobDirectory, database};
use crate::domain::{
    entry::EntryKind,
    retention::{Limits, MAX_FILE_BYTES},
};

pub struct HistoryStore {
    pub(super) connection: Connection,
    pub(super) blobs: BlobDirectory,
    pub(super) limits: Limits,
    /// Bytes of the contents, so that a write knows when they are too many.
    pub(super) total_bytes: u64,
}

pub struct Content<'a> {
    pub text: &'a str,
    pub windows_line_endings: bool,
}

impl HistoryStore {
    pub fn open(directory: &Path, limits: Limits) -> Result<Self> {
        let connection = database::open(directory)?;
        let mut store = Self {
            connection,
            blobs: BlobDirectory::new(directory.join("contents")),
            limits,
            total_bytes: 0,
        };
        store.total_bytes = store.stored_bytes()?;
        Ok(store)
    }

    /// Records what a file contains now, unless the history already knows it.
    pub fn record(
        &mut self,
        path: &str,
        kind: EntryKind,
        content: Content,
        now_ms: i64,
    ) -> Result<bool> {
        if content.text.len() > MAX_FILE_BYTES || content.text.contains('\0') {
            return Ok(false);
        }
        let hash = BlobDirectory::hash(content.text);
        let latest = self.latest(path)?;
        let is_known = latest.as_ref().is_some_and(|latest| {
            latest.hash == hash
                && (latest.kind != EntryKind::Deleted || kind == EntryKind::Original)
        });
        if is_known {
            return Ok(false);
        }
        // An original that differs from the last version was changed while
        // the file was closed.
        let kind = match (kind, &latest) {
            (EntryKind::Original, Some(_)) => EntryKind::External,
            _ => kind,
        };
        let (bytes, is_new) = self.blobs.write(&hash, content.text)?;
        self.insert(
            (path, kind, now_ms, hash.as_str()),
            (bytes, content.windows_line_endings, ""),
        )?;
        self.forget_surplus_versions(path)?;
        if is_new {
            self.total_bytes += bytes;
        }
        Ok(true)
    }

    /// Marks a file as deleted, if the history knows it.
    pub fn record_deletion(&mut self, path: &str, now_ms: i64) -> Result<bool> {
        let Some(latest) = self.latest(path)? else {
            return Ok(false);
        };
        if latest.kind == EntryKind::Deleted {
            return Ok(false);
        }
        let bytes = self
            .connection
            .select_row_bound::<i64, u64>("SELECT bytes FROM entries WHERE id = ?1")?(
            latest.id
        )?
        .unwrap_or_default();
        self.insert(
            (path, EntryKind::Deleted, now_ms, latest.hash.as_str()),
            (bytes, latest.windows_line_endings, ""),
        )?;
        Ok(true)
    }

    pub fn put_label(&mut self, root: &str, name: &str, now_ms: i64) -> Result<()> {
        self.insert((root, EntryKind::Label, now_ms, ""), (0, false, name))
    }

    /// Moves the history of a file, or of everything in a folder.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<()> {
        let separator = std::path::MAIN_SEPARATOR_STR;
        let matches = "kind <> 4 AND (path = ?1 OR substr(path, 1, length(?1) + 1) = ?1 || ?2)";
        self.connection.with_savepoint("rename_history", || {
            // The old path may have been seen disappearing before the rename.
            self.connection.exec_bound::<(&str, &str)>(&format!(
                "DELETE FROM entries WHERE kind = 3 AND {matches} AND id IN
                 (SELECT MAX(id) FROM entries WHERE kind <> 4 GROUP BY path)"
            ))?((old, separator))?;
            self.connection.exec_bound::<(&str, &str, &str)>(&format!(
                "UPDATE entries SET path = ?3 || substr(path, length(?1) + 1) WHERE {matches}"
            ))?((old, separator, new))
        })
    }

    fn insert(
        &self,
        (path, kind, time_ms, hash): (&str, EntryKind, i64, &str),
        (bytes, windows_line_endings, name): (u64, bool, &str),
    ) -> Result<()> {
        self.connection
            .exec_bound::<(&str, i64, i64, &str, u64, bool, &str)>(
                "INSERT INTO entries (path, kind, time_ms, hash, bytes, windows_line_endings, name)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?((
            path,
            kind.to_code(),
            time_ms,
            hash,
            bytes,
            windows_line_endings,
            name,
        ))
    }
}
