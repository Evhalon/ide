use std::ops::Range;

use editor::{Editor, ToPoint as _};
use gpui::{App, Entity};
use language::{Buffer, OffsetRangeExt as _};
use time::{OffsetDateTime, UtcOffset};
use ui::{IconName, SharedString};

use super::choice_picker::Choice;
use crate::domain::commit::Commit;

/// A selection that stops at the start of a line doesn't include that line.
pub fn selected_rows(editor: &Entity<Editor>, cx: &App) -> Option<(Entity<Buffer>, Range<u32>)> {
    let editor = editor.read(cx);
    let multibuffer = editor.buffer().read(cx);
    let snapshot = multibuffer.snapshot(cx);
    let selection = editor.selections.newest_anchor().range();
    let is_empty = selection.start.to_point(&snapshot) == selection.end.to_point(&snapshot);
    let (buffer, range) = snapshot.anchor_range_to_buffer_anchor_range(selection)?;
    let range = range.to_point(buffer);
    let excludes_last = !is_empty && range.end.column == 0 && range.end.row > range.start.row;
    let end = range.end.row + u32::from(!excludes_last);
    let buffer = multibuffer.buffer(buffer.remote_id())?;
    Some((buffer, range.start.row..end))
}

pub fn commit_choice(commit: &Commit) -> Choice {
    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    let date = OffsetDateTime::from_unix_timestamp(commit.timestamp)
        .map(|date| {
            let now = OffsetDateTime::now_utc();
            let format = time_format::TimestampFormat::EnhancedAbsolute;
            time_format::format_localized_timestamp(date, now, offset, format)
        })
        .unwrap_or_default();
    Choice {
        icon: IconName::GitCommit,
        title: SharedString::from(commit.subject.clone()),
        detail: format!("{}  {}  {date}", commit.short_sha(), commit.author).into(),
    }
}
