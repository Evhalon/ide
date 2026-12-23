use anyhow::Result;
use rope::Rope;
use text::LineEnding;

use super::service::now_ms;
use crate::{
    domain::{entry::EntryKind, retention::MAX_FILE_BYTES},
    infrastructure::store::{Content, HistoryStore},
};

/// Records a snapshot of a buffer. Large ones are skipped before copying them.
pub fn record_rope(
    store: &mut HistoryStore,
    path: &str,
    kind: EntryKind,
    text: &Rope,
    line_ending: LineEnding,
) -> Result<()> {
    if text.len() > MAX_FILE_BYTES {
        return Ok(());
    }
    let content = Content {
        text: &text.to_string(),
        windows_line_endings: line_ending == LineEnding::Windows,
    };
    store.record(path, kind, content, now_ms())?;
    Ok(())
}
