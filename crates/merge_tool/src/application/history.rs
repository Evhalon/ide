use clock::Lamport;
use text::UndoOperation;

use super::result_rows::ResultRows;
use crate::domain::resolution::Resolution;

/// What the user decided about a chunk and where it is in the result.
#[derive(Clone, Debug)]
pub struct ChunkState {
    pub rows: ResultRows,
    pub resolution: Resolution,
}

/// An edit made by accepting something, with the chunks it touched before and after.
pub struct AcceptedEdit {
    pub edit: Lamport,
    pub before: Vec<(usize, ChunkState)>,
    pub after: Vec<(usize, ChunkState)>,
}

/// Undoing an accept in the result makes the chunk pending again: the arrows come back together
/// with the text, and anchors taken on the old text are valid again.
#[derive(Default)]
pub struct History {
    edits: Vec<AcceptedEdit>,
}

impl History {
    pub fn push(&mut self, edit: AcceptedEdit) {
        self.edits.push(edit);
    }

    /// Returns whether some state was restored.
    pub fn restore(&self, undo: &UndoOperation, states: &mut [ChunkState]) -> bool {
        let count = |accepted: &AcceptedEdit| undo.counts.get(&accepted.edit).copied();
        // An odd count means undone, an even one redone.
        let undone = self
            .edits
            .iter()
            .rev()
            .filter(|edit| count(edit).is_some_and(|count| count % 2 == 1))
            .flat_map(|edit| &edit.before);
        let redone = self
            .edits
            .iter()
            .filter(|edit| count(edit).is_some_and(|count| count % 2 == 0))
            .flat_map(|edit| &edit.after);

        let mut restored = false;
        for (index, old_state) in undone.chain(redone) {
            if let Some(state) = states.get_mut(*index) {
                *state = old_state.clone();
                restored = true;
            }
        }
        restored
    }
}
