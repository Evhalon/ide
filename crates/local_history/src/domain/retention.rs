//! Which entries are too many, too old or too heavy to keep.

use std::collections::{HashMap, HashSet};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Larger files are not recorded.
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const CLEANUP_INTERVAL_MS: i64 = DAY_MS;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_age_ms: i64,
    pub max_total_bytes: u64,
    pub max_entries_per_path: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_age_ms: 7 * DAY_MS,
            max_total_bytes: 300 * 1024 * 1024,
            max_entries_per_path: 500,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StoredEntry {
    pub id: i64,
    pub path: String,
    pub time_ms: i64,
    pub hash: String,
    /// The bytes that the content takes on disk.
    pub bytes: u64,
}

/// The ids to forget, given the entries from the newest to the oldest. Equal
/// contents are stored once, so they count once.
pub fn entries_to_forget(entries: &[StoredEntry], now_ms: i64, limits: Limits) -> Vec<i64> {
    let mut entries_per_path: HashMap<&str, usize> = HashMap::new();
    let mut contents: HashSet<&str> = HashSet::new();
    let mut total_bytes = 0;
    let mut is_full = false;
    let mut forgotten = Vec::new();
    for entry in entries {
        let count = entries_per_path.entry(&entry.path).or_default();
        let is_expired = now_ms.saturating_sub(entry.time_ms) > limits.max_age_ms;
        if is_full || is_expired || *count >= limits.max_entries_per_path {
            forgotten.push(entry.id);
            continue;
        }
        if !contents.contains(entry.hash.as_str()) {
            if total_bytes + entry.bytes > limits.max_total_bytes {
                is_full = true;
                forgotten.push(entry.id);
                continue;
            }
            total_bytes += entry.bytes;
            contents.insert(&entry.hash);
        }
        *count += 1;
    }
    forgotten
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        max_age_ms: 100,
        max_total_bytes: 10,
        max_entries_per_path: 2,
    };

    fn entry(id: i64, path: &str, time_ms: i64, hash: &str, bytes: u64) -> StoredEntry {
        StoredEntry {
            id,
            path: path.into(),
            time_ms,
            hash: hash.into(),
            bytes,
        }
    }

    #[test]
    fn forgets_old_entries() {
        let entries = [entry(2, "a", 150, "x", 1), entry(1, "a", 99, "y", 1)];
        assert_eq!(entries_to_forget(&entries, 200, LIMITS), [1]);
    }

    #[test]
    fn keeps_the_newest_entries_of_each_path() {
        let entries = [
            entry(4, "a", 200, "x", 1),
            entry(3, "b", 200, "x", 1),
            entry(2, "a", 200, "y", 1),
            entry(1, "a", 200, "z", 1),
        ];
        assert_eq!(entries_to_forget(&entries, 200, LIMITS), [1]);
    }

    #[test]
    fn counts_equal_contents_once_and_drops_the_oldest_when_full() {
        let entries = [
            entry(4, "a", 200, "x", 6),
            entry(3, "b", 200, "x", 6),
            entry(2, "c", 200, "y", 6),
            entry(1, "d", 200, "z", 1),
        ];
        assert_eq!(entries_to_forget(&entries, 200, LIMITS), [2, 1]);
    }
}
