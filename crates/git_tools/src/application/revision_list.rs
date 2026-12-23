use crate::domain::line_history::{DiffSource, KnownLines, Revision, diff_source};

/// The revisions in the table and the selected one.
pub struct RevisionList {
    revisions: Vec<Revision>,
    head: KnownLines,
    /// Indexes in `revisions`.
    visible: Vec<usize>,
    selected: usize,
    changes_only: bool,
}

impl RevisionList {
    pub fn new(revisions: Vec<Revision>, head: KnownLines) -> Self {
        let mut list = Self {
            revisions,
            head,
            visible: Vec::new(),
            selected: 0,
            changes_only: true,
        };
        list.set_changes_only(true);
        list
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn get(&self, row: usize) -> Option<&Revision> {
        self.revisions.get(*self.visible.get(row)?)
    }

    pub fn selected_row(&self) -> usize {
        self.selected
    }

    pub fn selected(&self) -> Option<&Revision> {
        self.get(self.selected)
    }

    pub fn changes_only(&self) -> bool {
        self.changes_only
    }

    pub fn select(&mut self, row: usize) {
        self.selected = row.min(self.len().saturating_sub(1));
    }

    /// Keeps the selected revision when it's still in the table.
    pub fn set_changes_only(&mut self, changes_only: bool) {
        let selected = self.visible.get(self.selected).copied();
        self.changes_only = changes_only;
        self.visible = (0..self.revisions.len())
            .filter(|index| !changes_only || self.revisions[*index].change.is_some())
            .collect();
        let position = |index| self.visible.iter().position(|visible| *visible == index);
        self.selected = selected.and_then(position).unwrap_or(0);
    }

    pub fn diff_source(&self) -> Option<DiffSource> {
        diff_source(
            &self.revisions,
            *self.visible.get(self.selected)?,
            &self.head,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::line_history::LineChange;

    fn revision(sha: &str, is_changed: bool) -> Revision {
        Revision {
            sha: sha.into(),
            parent: None,
            author: "Ada".into(),
            timestamp: 0,
            subject: String::new(),
            message: String::new(),
            path: "a".into(),
            change: is_changed.then(|| LineChange {
                old_path: None,
                old_rows: 0..0,
                new_rows: 0..1,
            }),
        }
    }

    #[test]
    fn filtering_keeps_the_selection_when_it_can() {
        let revisions = vec![
            revision("c", false),
            revision("b", true),
            revision("a", true),
        ];
        let head = KnownLines {
            revision: "c".into(),
            path: "a".into(),
            rows: 0..1,
        };
        let mut list = RevisionList::new(revisions, head);
        assert_eq!(list.len(), 2);
        list.select(9);
        assert_eq!(list.selected().map(Revision::short_sha), Some("a"));
        list.set_changes_only(false);
        assert_eq!((list.len(), list.selected_row()), (3, 2));
        list.select(0);
        list.set_changes_only(true);
        assert_eq!(list.selected().map(Revision::short_sha), Some("b"));
    }
}
