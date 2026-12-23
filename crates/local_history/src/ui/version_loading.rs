//! Chooses a version and prepares its difference with the current file.

use std::{ops::Range, path::Path};

use anyhow::Result;
use gpui::{
    AppContext as _, AsyncWindowContext, Context, Entity, ScrollStrategy, WeakEntity, Window,
};
use language::{Buffer, BufferEvent, Capability};
use text::{Point, ToPoint as _};

use super::{
    diff_pane::DiffPane,
    history_view::{HistoryView, Target},
    timeline_list::ListLine,
};
use crate::{application::service::HistoryService, domain::entry::Entry};

/// The version on the right.
pub struct ShownVersion {
    pub entry: Entry,
    pub content: String,
    pub rows: Option<Range<u32>>,
    /// The current file, unless it doesn't exist any more.
    pub current: Option<Entity<Buffer>>,
    pub pane: DiffPane,
}

impl HistoryView {
    pub fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = index;
        let line = self
            .lines
            .iter()
            .position(|line| matches!(line, ListLine::Entry(row) if *row == index));
        if let Some(line) = line {
            self.scroll_handle
                .scroll_to_item(line, ScrollStrategy::Nearest);
        }
        cx.notify();
        let Some(row) = self.rows.get(index).cloned() else {
            self.shown = None;
            return;
        };
        let Some(entry) = row.version else {
            self.shown = None;
            self.message = Some("A label marks a moment. Choose a version to compare it.".into());
            return;
        };
        self._show_task = cx.spawn_in(window, async move |this, cx| {
            let shown = Self::load_version(&this, entry, row.rows, cx).await;
            this.update_in(cx, |this, window, cx| match shown {
                Ok(shown) => {
                    this._saved_subscription = shown.current.as_ref().map(|buffer| {
                        cx.subscribe_in(buffer, window, |this, _, event, window, cx| {
                            if matches!(event, BufferEvent::Saved) {
                                let selected = this.rows.get(this.selected);
                                this.reload(selected.map(|row| row.entry.id), window, cx);
                            }
                        })
                    });
                    this.message = None;
                    this.shown = Some(shown);
                    cx.notify();
                }
                Err(error) => this.fail(&error, cx),
            })
            .ok();
        });
    }

    async fn load_version(
        this: &WeakEntity<Self>,
        entry: Entry,
        rows: Option<Range<u32>>,
        cx: &mut AsyncWindowContext,
    ) -> Result<ShownVersion> {
        let (content, project, workspace, target) = this.read_with(cx, |this, cx| {
            let hash = entry.hash.clone();
            let content = HistoryService::global(cx).request(move |store| store.content(&hash));
            let workspace = this.workspace.clone();
            (
                content,
                this.project.clone(),
                workspace,
                this.target.clone(),
            )
        })?;
        let content = content.await??;
        let fs = project.read_with(cx, |project, _| project.fs().clone());
        let current = if fs.is_file(Path::new(&entry.path)).await {
            let buffer =
                project.update(cx, |project, cx| project.open_local_buffer(&entry.path, cx));
            Some(buffer.await?)
        } else {
            None
        };
        let buffer = current.clone().unwrap_or_else(|| {
            cx.new(|cx| {
                let mut missing_file = Buffer::local("", cx);
                missing_file.set_capability(Capability::ReadOnly, cx);
                missing_file
            })
        });
        let shown = match &target {
            Target::Selection { range, .. } if current.is_some() => {
                Some(buffer.read_with(cx, |buffer, _| {
                    let end = range.end.to_point(buffer).row;
                    Point::new(range.start.to_point(buffer).row, 0)
                        ..Point::new(end, buffer.line_len(end))
                }))
            }
            _ => None,
        };
        let pane = DiffPane::open(&content, buffer, shown, project, workspace, cx).await?;
        Ok(ShownVersion {
            entry,
            content,
            rows,
            current,
            pane,
        })
    }
}
