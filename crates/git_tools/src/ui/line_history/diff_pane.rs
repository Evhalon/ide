use std::{ops::Range, sync::Arc};

use anyhow::{Context as _, Result};
use editor::{HiddenUnstagedDiffHunkRenderer, MultiBuffer, SplittableEditor};
use git_ui_core::file_diff_view::build_buffer_diff;
use gpui::{App, AppContext as _, AsyncWindowContext, Entity, WeakEntity};
use language::{Buffer, Capability, Point, line_diff};
use settings::DiffViewStyle;
use workspace::Workspace;

use crate::{
    domain::line_history::{first_lines, older_end, rows_near_changes},
    infrastructure::line_history::RevisionTexts,
};

/// The difference of some lines between two revisions, with their original line numbers.
pub struct DiffPane {
    pub editor: Entity<SplittableEditor>,
}

impl DiffPane {
    pub async fn open(
        texts: &RevisionTexts,
        rows: &Range<u32>,
        current: &Entity<Buffer>,
        (style, is_collapsed): (DiffViewStyle, bool),
        workspace: WeakEntity<Workspace>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Self> {
        let changes = line_diff(&texts.old, &texts.new);
        // The left side would show one more line if there was text after the lines.
        let old_text = first_lines(&texts.old, older_end(rows.end, &changes));
        let new_text = first_lines(&texts.new, rows.end);
        let (old, new) = cx.update(|_, cx| {
            let old = read_only_buffer(old_text, current, cx);
            (old, read_only_buffer(new_text, current, cx))
        })?;
        // The editor splits only the files that already have a difference.
        let diff = build_buffer_diff(&old, &new, cx).await?;
        let parts = if is_collapsed {
            rows_near_changes(rows, changes.into_iter().map(|(_, new_rows)| new_rows))
        } else {
            vec![rows.clone()]
        };
        let workspace = workspace.upgrade().context("The window was closed")?;
        cx.update(|window, cx| {
            let contents = cx.new(|cx| {
                let mut contents = MultiBuffer::without_headers(Capability::ReadOnly);
                let snapshot = new.read(cx).snapshot();
                let ranges = parts.into_iter().map(|part| {
                    let last = part.end.saturating_sub(1).max(part.start);
                    Point::new(part.start, 0)..Point::new(last, snapshot.line_len(last))
                });
                contents.set_excerpts_for_buffer(new.clone(), ranges.collect::<Vec<_>>(), 0, cx);
                contents.add_diff(diff, cx);
                contents
            });
            let project = workspace.read(cx).project().clone();
            let editor = cx.new(|cx| {
                let editor = SplittableEditor::new(style, contents, project, workspace, window, cx);
                editor.set_diff_hunk_renderer(Some(Arc::new(HiddenUnstagedDiffHunkRenderer)), cx);
                editor
            });
            // The left editor exists only after the split, which is deferred too.
            let handle = editor.downgrade();
            window.defer(cx, move |_, cx| {
                handle
                    .update(cx, |splittable, cx| {
                        let left = splittable.lhs_editor().cloned();
                        let right = splittable.rhs_editor().clone();
                        for editor in left.into_iter().chain([right]) {
                            editor.update(cx, |editor, cx| {
                                editor.set_read_only(true);
                                editor.disable_expand_excerpt_buttons(cx);
                            });
                        }
                    })
                    .ok();
            });
            Self { editor }
        })
    }
}

fn read_only_buffer(text: &str, current: &Entity<Buffer>, cx: &mut App) -> Entity<Buffer> {
    let (language, registry) = {
        let current = current.read(cx);
        (current.language().cloned(), current.language_registry())
    };
    cx.new(|cx| {
        let mut buffer = Buffer::local(text, cx);
        if let Some(registry) = registry {
            buffer.set_language_registry(registry);
        }
        buffer.set_language(language, cx);
        buffer.set_capability(Capability::ReadOnly, cx);
        buffer
    })
}
