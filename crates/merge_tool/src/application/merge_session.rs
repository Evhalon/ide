use std::{ops::Range, sync::Arc};

use gpui::{App, AppContext as _, Context, Entity, Subscription};
use language::{Buffer, Capability, Language, LanguageRegistry, LineEnding};

use super::history::{ChunkState, History};
use super::result_rows::{ResultRows, rows_text};
use crate::domain::chunk::{Chunk, ChunkKind, Decision, Side};
use crate::domain::merge::merge_chunks;
use crate::domain::resolution::Resolution;

/// The three versions of a conflicted file, as Git keeps them in the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeSources {
    pub base: String,
    pub left: String,
    pub right: String,
    pub left_label: String,
    pub right_label: String,
}

/// One merge in progress. `result` starts as the base and is editable.
pub struct MergeSession {
    pub left: Entity<Buffer>,
    pub result: Entity<Buffer>,
    pub right: Entity<Buffer>,
    pub(super) chunks: Vec<Chunk>,
    pub(super) states: Vec<ChunkState>,
    pub(super) history: History,
    /// The base text of every chunk, to tell whether the user edited it.
    pub(super) conflict_bases: Vec<Option<String>>,
    _result_subscription: Subscription,
}

impl MergeSession {
    pub fn new(
        sources: MergeSources,
        language: Option<Arc<Language>>,
        language_registry: Option<Arc<LanguageRegistry>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let line_ending = [&sources.left, &sources.right, &sources.base]
            .into_iter()
            .find(|text| text.contains('\n'))
            .map_or_else(LineEnding::default, |text| LineEnding::detect(text));
        let mut buffer = |text: String, capability: Capability| {
            cx.new(|cx| {
                let mut buffer = Buffer::local(text, cx);
                if let Some(registry) = &language_registry {
                    buffer.set_language_registry(registry.clone());
                }
                buffer.set_language(language.clone(), cx);
                buffer.set_capability(capability, cx);
                buffer
            })
        };
        let left = buffer(sources.left, Capability::ReadOnly);
        let right = buffer(sources.right, Capability::ReadOnly);
        let result = buffer(sources.base, Capability::ReadWrite);
        result.update(cx, |result, cx| result.set_line_ending(line_ending, cx));

        let snapshot = result.read(cx).text_snapshot();
        let chunks = merge_chunks(
            &snapshot.text(),
            &left.read(cx).text(),
            &right.read(cx).text(),
        );
        let states = chunks
            .iter()
            .map(|chunk| ChunkState {
                rows: ResultRows::new(chunk.base.clone(), &snapshot),
                resolution: Resolution::default(),
            })
            .collect();
        let conflict_bases = chunks
            .iter()
            .map(|chunk| rows_text(&snapshot, chunk.base.clone()))
            .collect();
        Self {
            conflict_bases,
            _result_subscription: cx.subscribe(&result, Self::on_result_event),
            left,
            result,
            right,
            chunks,
            states,
            history: History::default(),
        }
    }

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    pub fn decision(&self, chunk: usize, side: Side) -> Decision {
        self.states
            .get(chunk)
            .map(|state| state.resolution.get(side))
            .unwrap_or_default()
    }

    /// Whether every side with something to accept has been accepted or ignored.
    pub fn is_handled(&self, chunk: usize) -> bool {
        match (self.chunks.get(chunk), self.states.get(chunk)) {
            (Some(chunk), Some(state)) => state.resolution.is_handled(chunk.kind),
            _ => true,
        }
    }

    /// The rows of the result that the chunk occupies now, after edits.
    pub fn result_rows(&self, chunk: usize, cx: &App) -> Range<u32> {
        self.states
            .get(chunk)
            .map(|state| state.rows.get(self.result.read(cx)))
            .unwrap_or_default()
    }

    /// The whole result, with the line endings of the original file.
    pub fn result_text(&self, cx: &App) -> String {
        self.result.read(cx).text_with_line_endings()
    }

    /// Changes and conflicts still to be handled. The changes don't include the conflicts.
    pub fn remaining(&self) -> (usize, usize) {
        let pending = self.chunks.iter().enumerate();
        let (conflicts, changes): (Vec<_>, Vec<_>) = pending
            .filter(|(index, _)| !self.is_handled(*index))
            .partition(|(_, chunk)| chunk.kind == ChunkKind::Conflict);
        (changes.len(), conflicts.len())
    }

    /// Keeps the edits separate from what the user types before and after.
    pub(super) fn in_one_undo_step(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        self.result.update(cx, |result, _| {
            result.finalize_last_transaction();
            result.start_transaction();
        });
        edit(self, cx);
        self.result.update(cx, |result, cx| {
            result.end_transaction(cx);
            result.finalize_last_transaction();
        });
        cx.notify();
    }
}
