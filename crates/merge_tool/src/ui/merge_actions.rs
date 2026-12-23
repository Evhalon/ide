use anyhow::Result;
use gpui::{Context, PromptLevel, Task, Window, point};
use text::Point;
use workspace::notifications::NotifyTaskExt as _;

use super::{
    chunk_tone::ChunkTone,
    merge_view::{MergeView, MergeViewEvent},
    pane::MergePane,
    scroll_sync::display_row,
    summary::unhandled_detail,
};
use crate::{
    domain::chunk::{Decision, Side},
    infrastructure,
};

/// Rows kept visible above the chunk that the arrows bring on screen.
const ROWS_ABOVE_CHUNK: f64 = 5.;

impl MergeView {
    pub(super) fn has_choices(&self, cx: &gpui::App) -> bool {
        let session = self.session.read(cx);
        self.result_edited
            || (0..session.chunks().len()).any(|chunk| {
                [Side::Left, Side::Right]
                    .into_iter()
                    .any(|side| session.decision(chunk, side) != Decision::Pending)
            })
    }

    /// The next chunk to handle in one direction, starting over at the end.
    pub(super) fn adjacent_chunk(&self, forward: bool, cx: &gpui::App) -> Option<usize> {
        let session = self.session.read(cx);
        let mut pending = (0..session.chunks().len())
            .filter(|chunk| ChunkTone::of_result(session, *chunk) != ChunkTone::Handled)
            .collect::<Vec<_>>();
        if !forward {
            pending.reverse();
        }
        let after_current = pending.iter().find(|chunk| match self.current_chunk {
            Some(current) if forward => **chunk > current,
            Some(current) => **chunk < current,
            None => true,
        });
        after_current.or_else(|| pending.first()).copied()
    }

    pub(super) fn go_to_chunk(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chunk) = self.adjacent_chunk(forward, cx) else {
            return;
        };
        self.current_chunk = Some(chunk);
        let row = self.session.read(cx).result_rows(chunk, cx).start;
        self.editors[MergePane::Result.index()].update(cx, |editor, cx| {
            let effects = editor::SelectionEffects::no_scroll();
            editor.change_selections(effects, window, cx, |selections| {
                selections.select_ranges([Point::new(row, 0)..Point::new(row, 0)]);
            });
            let top = display_row(f64::from(row), &editor.display_snapshot(cx));
            let top = (top - ROWS_ABOVE_CHUNK).max(0.);
            editor.set_scroll_position(point(0., top), window, cx);
        });
        self.scroll_leader = MergePane::Result;
        self.align_panes(window, cx);
    }

    /// Writes the result to the file. The answer is `false` when the user changes their mind.
    pub(super) fn apply(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Result<bool>> {
        if self.applying || self.applied {
            return Task::ready(Ok(false));
        }
        let remaining = self.session.read(cx).remaining();
        let confirmation = (remaining != (0, 0)).then(|| {
            window.prompt(
                PromptLevel::Warning,
                "Apply the merge with changes still to handle?",
                Some(&unhandled_detail(remaining)),
                &["Apply Anyway", "Cancel"],
                cx,
            )
        });
        self.applying = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let confirmed = match confirmation {
                Some(answer) => answer.await.is_ok_and(|answer| answer == 0),
                None => true,
            };
            let outcome = if confirmed {
                let write = this.update(cx, |this, cx| {
                    infrastructure::apply(&this.session, &this.project, &this.path, cx)
                })?;
                write.await.map(|()| true)
            } else {
                Ok(false)
            };
            this.update(cx, |this, cx| {
                this.applying = false;
                if matches!(outcome, Ok(true)) {
                    this.applied = true;
                    cx.emit(MergeViewEvent::Close);
                }
                cx.notify();
            })?;
            outcome
        })
    }

    pub(super) fn apply_and_notify(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(window, cx)
            .detach_and_notify_err(self.workspace.clone(), window, cx);
    }
}
