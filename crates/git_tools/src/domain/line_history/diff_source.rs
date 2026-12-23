use std::ops::Range;

use super::{KnownLines, Revision};

/// What to read from Git to show how a commit changed the lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffSource {
    pub sha: String,
    pub path: String,
    /// The revision and the path of the older side. `None` when there is nothing before.
    pub old: Option<(String, String)>,
    pub new_rows: NewRows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewRows {
    Known(Range<u32>),
    /// The commit didn't change the lines: they are the same as in this newer revision, but other
    /// edits can have moved them.
    SameAs(KnownLines),
    /// The lines were written later.
    Missing,
}

/// `head` says where the lines are in the newest revision.
pub fn diff_source(revisions: &[Revision], index: usize, head: &KnownLines) -> Option<DiffSource> {
    let revision = revisions.get(index)?;
    let old_path = match &revision.change {
        Some(change) => change.old_path.clone(),
        None => {
            let older = revisions.get(index + 1);
            Some(older.map_or(&revision.path, |older| &older.path).clone())
        }
    };
    Some(DiffSource {
        sha: revision.sha.clone(),
        path: revision.path.clone(),
        old: revision.parent.clone().zip(old_path),
        new_rows: match &revision.change {
            Some(change) => NewRows::Known(change.new_rows.clone()),
            None => unchanged_rows(revisions.get(..index)?, head),
        },
    })
}

fn unchanged_rows(newer: &[Revision], head: &KnownLines) -> NewRows {
    let Some((revision, change)) = newer
        .iter()
        .rev()
        .find_map(|revision| Some((revision, revision.change.as_ref()?)))
    else {
        return NewRows::SameAs(head.clone());
    };
    match (&revision.parent, &change.old_path) {
        (Some(parent), Some(path)) if !change.old_rows.is_empty() => NewRows::SameAs(KnownLines {
            revision: parent.clone(),
            path: path.clone(),
            rows: change.old_rows.clone(),
        }),
        _ => NewRows::Missing,
    }
}
