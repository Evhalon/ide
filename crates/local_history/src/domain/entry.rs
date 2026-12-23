//! What the history remembers, newest first in every list.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// The content a file had when the history first saw it.
    Original,
    Saved,
    External,
    Deleted,
    /// A moment named by the user. It has no content of its own.
    Label,
}

impl EntryKind {
    pub fn to_code(self) -> i64 {
        match self {
            Self::Original => 0,
            Self::Saved => 1,
            Self::External => 2,
            Self::Deleted => 3,
            Self::Label => 4,
        }
    }

    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            0 => Self::Original,
            1 => Self::Saved,
            2 => Self::External,
            3 => Self::Deleted,
            4 => Self::Label,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    /// The absolute path of the file, or of the project folder for a label.
    pub path: String,
    pub kind: EntryKind,
    pub time_ms: i64,
    /// The key of the content; empty for a label.
    pub hash: String,
    pub windows_line_endings: bool,
    /// The name of a label; empty for a version.
    pub name: String,
}

impl Entry {
    pub fn title(&self) -> String {
        match self.kind {
            EntryKind::Original => "Before the first save".into(),
            EntryKind::Saved => "Saved".into(),
            EntryKind::External => "Changed outside the editor".into(),
            EntryKind::Deleted => "Deleted".into(),
            EntryKind::Label => self.name.clone(),
        }
    }
}

/// The version of a file that was current at `index` of its history. A label
/// may be older than the first version: then the original content, recorded
/// later by the first save, is what the file had at that moment.
pub fn version_at(entries: &[Entry], index: usize) -> Option<&Entry> {
    let entry = entries.get(index)?;
    if entry.kind != EntryKind::Label {
        return Some(entry);
    }
    let is_version = |entry: &&Entry| entry.kind != EntryKind::Label;
    entries.iter().skip(index).find(is_version).or_else(|| {
        entries
            .iter()
            .take(index)
            .rev()
            .find(is_version)
            .filter(|entry| entry.kind == EntryKind::Original)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, kind: EntryKind) -> Entry {
        Entry {
            id,
            path: "/a".into(),
            kind,
            time_ms: id,
            hash: String::new(),
            windows_line_endings: false,
            name: String::new(),
        }
    }

    #[test]
    fn a_label_points_to_the_version_before_it() {
        let entries = [
            entry(3, EntryKind::Saved),
            entry(2, EntryKind::Label),
            entry(1, EntryKind::Saved),
        ];
        assert_eq!(version_at(&entries, 1).map(|entry| entry.id), Some(1));
        assert_eq!(version_at(&entries, 0).map(|entry| entry.id), Some(3));
    }

    #[test]
    fn a_label_older_than_every_version_points_to_the_original() {
        let mut entries = [
            entry(3, EntryKind::Saved),
            entry(2, EntryKind::Original),
            entry(1, EntryKind::Label),
        ];
        assert_eq!(version_at(&entries, 2).map(|entry| entry.id), Some(2));
        entries[1].kind = EntryKind::Saved;
        assert_eq!(version_at(&entries, 2), None);
    }
}
