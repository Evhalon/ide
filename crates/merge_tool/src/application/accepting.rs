use gpui::{Context, Entity};
use language::{Buffer, BufferEvent, Operation};

use super::history::{AcceptedEdit, ChunkState};
use super::merge_session::MergeSession;
use super::result_rows::{ResultRows, replace_rows, rows_text};
use crate::domain::chunk::{Chunk, ChunkKind, Side};
use crate::domain::resolution::{Placement, Resolution};

impl MergeSession {
    /// Puts the side in the result, below the other one if that was already accepted.
    pub fn accept(&mut self, chunk: usize, side: Side, cx: &mut Context<Self>) {
        self.accept_changes(vec![(chunk, side)], cx);
    }

    pub fn ignore(&mut self, chunk: usize, side: Side, cx: &mut Context<Self>) {
        if let (Some(chunk), Some(state)) = (self.chunks.get(chunk), self.states.get_mut(chunk))
            && state.resolution.ignore(chunk.kind, side)
        {
            cx.notify();
        }
    }

    /// Applies every pending change that doesn't conflict; `None` means both sides.
    pub fn apply_non_conflicting(&mut self, side: Option<Side>, cx: &mut Context<Self>) {
        let changes = self
            .chunks
            .iter()
            .enumerate()
            .filter_map(|(index, chunk)| {
                let source = match chunk.kind {
                    ChunkKind::Changed(changed) => changed,
                    ChunkKind::SameChange => side.unwrap_or(Side::Left),
                    ChunkKind::Conflict => return None,
                };
                side.is_none_or(|side| side == source)
                    .then_some((index, source))
            })
            .collect();
        self.accept_changes(changes, cx);
    }

    /// Makes the result equal to one side, manual edits included.
    pub fn accept_all(&mut self, side: Side, cx: &mut Context<Self>) {
        let text = self.side_buffer(side).read(cx).text();
        let before = self.states.iter().cloned().enumerate().collect();
        let (edit, snapshot) = self.result.update(cx, |result, cx| {
            result.finalize_last_transaction();
            let edit = result.set_text(text, cx);
            result.finalize_last_transaction();
            (edit, result.text_snapshot())
        });
        self.states = self
            .chunks
            .iter()
            .map(|chunk| ChunkState {
                rows: ResultRows::new(chunk.rows(side), &snapshot),
                resolution: Resolution::whole_file(chunk.kind, side),
            })
            .collect();
        if let Some(edit) = edit {
            let after = self.states.iter().cloned().enumerate().collect();
            self.history.push(AcceptedEdit {
                edit,
                before,
                after,
            });
        }
        cx.notify();
    }

    fn accept_changes(&mut self, changes: Vec<(usize, Side)>, cx: &mut Context<Self>) {
        self.in_one_undo_step(cx, |session, cx| {
            for (index, side) in changes {
                session.accept_change(index, side, cx);
            }
        });
    }

    fn accept_change(&mut self, index: usize, side: Side, cx: &mut Context<Self>) -> Option<()> {
        let chunk: &Chunk = self.chunks.get(index)?;
        let side_rows = chunk.rows(side);
        let text = rows_text(self.side_buffer(side).read(cx), side_rows.clone());
        let state = self.states.get_mut(index)?;
        let before = state.clone();
        let placement = state.resolution.accept(chunk.kind, side)?;

        let rows = state.rows.get(self.result.read(cx));
        let replaced = match placement {
            Placement::Replace => rows.clone(),
            Placement::Append => rows.end..rows.end,
        };
        let new_rows = rows.start..replaced.start + side_rows.len() as u32;
        let edit = self.result.update(cx, |result, cx| {
            let edit = replace_rows(result, replaced, text, cx);
            state.rows = ResultRows::new(new_rows, result);
            edit
        })?;
        let after = state.clone();
        self.history.push(AcceptedEdit {
            edit,
            before: vec![(index, before)],
            after: vec![(index, after)],
        });
        Some(())
    }

    fn side_buffer(&self, side: Side) -> &Entity<Buffer> {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub(super) fn on_result_event(
        &mut self,
        _: Entity<Buffer>,
        event: &BufferEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            BufferEvent::Operation {
                operation: Operation::Buffer(text::Operation::Undo(undo)),
                ..
            } => {
                if self.history.restore(undo, &mut self.states) {
                    cx.notify();
                }
            }
            BufferEvent::Edited { .. } => cx.notify(),
            _ => {}
        }
    }
}
