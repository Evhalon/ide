//! The versions of a file in which some of its lines changed.

use std::ops::Range;

use anyhow::Result;

use super::{service::HistoryService, timeline::TimelineRow};
use crate::domain::{
    entry::{Entry, EntryKind},
    line_mapping::{map_rows_to_older, text_of_rows},
};

/// Follows the rows from the current text to the oldest version, reading one
/// content at a time to not keep them all in memory.
pub async fn selection_timeline(
    service: &HistoryService,
    path: String,
    mut rows: Range<u32>,
    current: String,
) -> Result<Vec<TimelineRow>> {
    let entries = service
        .request(move |store| store.file_history(&path))
        .await??;
    let mut timeline = Vec::new();
    // The next version in time, which is shown only if the older one differs.
    let mut candidate: Option<(Entry, Range<u32>)> = None;
    let mut newer_text = current;
    for entry in entries {
        if matches!(entry.kind, EntryKind::Label | EntryKind::Deleted) {
            continue;
        }
        let hash = entry.hash.clone();
        let text = service.request(move |store| store.content(&hash)).await?;
        let Ok(text) = text else {
            // One unreadable version doesn't hide the others.
            continue;
        };
        let older_rows = map_rows_to_older(rows.clone(), &language::line_diff(&text, &newer_text));
        let has_changed = text_of_rows(&text, &older_rows) != text_of_rows(&newer_text, &rows);
        if let Some((entry, rows)) = candidate.take()
            && has_changed
        {
            timeline.push(to_row(entry, rows));
        }
        candidate = Some((entry, older_rows.clone()));
        rows = older_rows;
        newer_text = text;
    }
    timeline.extend(candidate.map(|(entry, rows)| to_row(entry, rows)));
    Ok(timeline)
}

fn to_row(entry: Entry, rows: Range<u32>) -> TimelineRow {
    TimelineRow {
        version: Some(entry.clone()),
        entry,
        rows: Some(rows),
    }
}
