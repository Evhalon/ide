//! Keeps the history within its limits.

use anyhow::Result;

use super::store::HistoryStore;
use crate::domain::retention::{CLEANUP_INTERVAL_MS, Limits, StoredEntry, entries_to_forget};

impl HistoryStore {
    /// Cleans up once a day, or at once when the contents take too much space.
    pub fn clean_up_if_needed(&mut self, now_ms: i64) -> Result<()> {
        let last = self
            .connection
            .select_row::<Option<i64>>("SELECT MAX(time_ms) FROM cleanups")?()?
        .flatten();
        let is_due = last.is_none_or(|last| (now_ms - last).abs() >= CLEANUP_INTERVAL_MS);
        let is_full = self.total_bytes > self.limits.max_total_bytes;
        if !is_due && !is_full {
            return Ok(());
        }
        let mut limits = self.limits;
        if is_full {
            // Leaves some room, or every following save would clean up again.
            limits.max_total_bytes = limits.max_total_bytes / 10 * 9;
        }
        self.clean_up(now_ms, limits)
    }

    fn clean_up(&mut self, now_ms: i64, limits: Limits) -> Result<()> {
        let rows = self.connection.select::<(i64, String, i64, String, u64)>(
            "SELECT id, path, time_ms, hash, bytes FROM entries ORDER BY id DESC",
        )?()?;
        let entries = rows
            .into_iter()
            .map(|(id, path, time_ms, hash, bytes)| StoredEntry {
                id,
                path,
                time_ms,
                hash,
                bytes,
            })
            .collect::<Vec<_>>();
        let forgotten = entries_to_forget(&entries, now_ms, limits);
        self.connection.with_savepoint("clean_up_history", || {
            let mut delete = self
                .connection
                .exec_bound::<i64>("DELETE FROM entries WHERE id = ?1")?;
            for id in forgotten {
                delete(id)?;
            }
            self.connection.exec("DELETE FROM cleanups")?()?;
            self.connection
                .exec_bound::<i64>("INSERT INTO cleanups (time_ms) VALUES (?1)")?(now_ms)
        })?;
        let hashes = self
            .connection
            .select::<String>("SELECT DISTINCT hash FROM entries WHERE hash <> ''")?(
        )?;
        self.blobs.retain(&hashes.into_iter().collect())?;
        self.total_bytes = self.stored_bytes()?;
        Ok(())
    }

    /// Frequent automatic saves must not wait for the cleanup of the day.
    pub(super) fn forget_surplus_versions(&self, path: &str) -> Result<()> {
        self.connection.exec_bound::<(&str, usize)>(
            "DELETE FROM entries WHERE path = ?1 AND kind <> 4 AND id <= (
                 SELECT id FROM entries WHERE path = ?1 AND kind <> 4
                 ORDER BY id DESC LIMIT 1 OFFSET ?2
             )",
        )?((path, self.limits.max_entries_per_path))
    }

    pub(super) fn stored_bytes(&self) -> Result<u64> {
        let total = self.connection.select_row::<Option<i64>>(
            "SELECT SUM(bytes) FROM (SELECT MAX(bytes) AS bytes FROM entries GROUP BY hash)",
        )?()?;
        Ok(total.flatten().unwrap_or_default().max(0) as u64)
    }
}
