//! Loads the lists that the views show.

use std::ops::Range;

use anyhow::Result;
use gpui::{App, Task};
use project::Project;

use super::{selection_history::selection_timeline, service::HistoryService};
use crate::domain::entry::{Entry, EntryKind, version_at};

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    File(String),
    /// Some rows of a file, as they are in `current`.
    Selection {
        path: String,
        rows: Range<u32>,
        current: String,
    },
    Project(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct TimelineRow {
    pub entry: Entry,
    /// The version to show for this row: a label has the one before it.
    pub version: Option<Entry>,
    /// The rows of the selection in this version.
    pub rows: Option<Range<u32>>,
}

pub fn project_roots(project: &Project, cx: &App) -> Vec<String> {
    project
        .visible_worktrees(cx)
        .filter_map(|worktree| worktree.read(cx).abs_path().to_str().map(str::to_owned))
        .collect()
}

pub fn load(service: &HistoryService, scope: Scope, cx: &App) -> Task<Result<Vec<TimelineRow>>> {
    let service = service.clone();
    cx.background_executor().spawn(async move {
        match scope {
            Scope::File(path) => {
                let entries = service.request(move |store| store.file_history(&path));
                let entries = entries.await??;
                Ok((0..entries.len())
                    .filter_map(|index| {
                        Some(TimelineRow {
                            entry: entries.get(index)?.clone(),
                            version: version_at(&entries, index).cloned(),
                            rows: None,
                        })
                    })
                    .collect())
            }
            Scope::Project(roots) => {
                let entries = service.request(move |store| store.project_history(&roots));
                let to_row = |entry: Entry| TimelineRow {
                    version: (entry.kind != EntryKind::Label).then(|| entry.clone()),
                    entry,
                    rows: None,
                };
                Ok(entries.await??.into_iter().map(to_row).collect())
            }
            Scope::Selection {
                path,
                rows,
                current,
            } => selection_timeline(&service, path, rows, current).await,
        }
    })
}
