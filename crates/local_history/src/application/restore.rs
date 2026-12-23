//! Brings a version back.

use std::{ops::Range, path::PathBuf};

use anyhow::{Context as _, Result, ensure};
use gpui::{AsyncApp, Entity, WeakEntity};
use language::Buffer;
use project::Project;
use rope::Rope;
use text::LineEnding;

use crate::domain::line_mapping::byte_range;

/// Puts `version` in the buffer as one undoable edit, without saving. With
/// `rows`, replaces only those lines of the buffer.
pub async fn restore_in_buffer(
    buffer: &Entity<Buffer>,
    version: String,
    rows: Option<Range<u32>>,
    cx: &mut AsyncApp,
) -> Result<()> {
    let diff = buffer.read_with(cx, |buffer, cx| {
        let text = match rows {
            Some(rows) => {
                let mut text = buffer.text();
                let range = byte_range(&text, &rows);
                let needs_line_break =
                    range.end < text.len() && !version.is_empty() && !version.ends_with('\n');
                text.replace_range(range, &version);
                if needs_line_break {
                    let end = byte_range(&buffer.text(), &rows).start + version.len();
                    text.insert(end, '\n');
                }
                text
            }
            None => version,
        };
        buffer.diff(text, cx)
    });
    let diff = diff.await;
    buffer.update(cx, |buffer, cx| {
        // Keeps the restore apart from what was typed just before and after.
        buffer.finalize_last_transaction();
        // The history stores normalized text, whose diff would change them.
        let line_ending = buffer.line_ending();
        buffer.apply_diff(diff, cx);
        if buffer.line_ending() != line_ending {
            buffer.set_line_ending(line_ending, cx);
        }
        buffer.finalize_last_transaction();
    });
    Ok(())
}

/// Writes a deleted file back to disk, unless something took its place.
pub async fn restore_on_disk(
    project: &WeakEntity<Project>,
    path: PathBuf,
    content: String,
    windows_line_endings: bool,
    cx: &mut AsyncApp,
) -> Result<()> {
    let fs = project.read_with(cx, |project, _| project.fs().clone())?;
    ensure!(
        fs.metadata(&path).await?.is_none(),
        "{} already exists",
        path.display()
    );
    let folder = path.parent().context("the file has no folder")?;
    fs.create_dir(folder).await?;
    let line_ending = if windows_line_endings {
        LineEnding::Windows
    } else {
        LineEnding::Unix
    };
    fs.save(&path, &Rope::from(content.as_str()), line_ending)
        .await
}
