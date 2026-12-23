use gpui::{App, Context};

use super::history::AcceptedEdit;
use super::merge_session::MergeSession;
use super::result_rows::{ResultRows, replace_rows, rows_text};
use crate::domain::chunk::{Chunk, ChunkKind, Side};
use crate::domain::simple_conflict::merge_words;

impl MergeSession {
    /// The untouched conflicts whose two sides changed different words.
    pub fn simple_conflicts(&self, cx: &App) -> usize {
        self.simple_merges(cx).len()
    }

    /// Joins both sides of every simple conflict, as a single undo step.
    pub fn resolve_simple_conflicts(&mut self, cx: &mut Context<Self>) {
        let merges = self.simple_merges(cx);
        self.in_one_undo_step(cx, |session, cx| {
            for (index, text) in merges {
                session.join_sides(index, text, cx);
            }
        });
    }

    fn simple_merges(&self, cx: &App) -> Vec<(usize, String)> {
        let chunks = self.chunks.iter().enumerate();
        chunks
            .filter(|(_, chunk)| chunk.kind == ChunkKind::Conflict)
            .filter_map(|(index, chunk)| Some((index, self.simple_merge(index, chunk, cx)?)))
            .collect()
    }

    fn simple_merge(&self, index: usize, chunk: &Chunk, cx: &App) -> Option<String> {
        let state = self.states.get(index)?;
        let untouched = [Side::Left, Side::Right]
            .into_iter()
            .all(|side| state.resolution.is_pending(chunk.kind, side));
        let result = self.result.read(cx);
        let current = rows_text(result, state.rows.get(result))?;
        // What the user typed in the result must not be replaced.
        if !untouched || self.conflict_bases.get(index)?.as_ref() != Some(&current) {
            return None;
        }
        let left = rows_text(self.left.read(cx), chunk.left.clone())?;
        let right = rows_text(self.right.read(cx), chunk.right.clone())?;
        merge_words(&current, &left, &right)
    }

    fn join_sides(&mut self, index: usize, text: String, cx: &mut Context<Self>) -> Option<()> {
        let kind = self.chunks.get(index)?.kind;
        let state = self.states.get_mut(index)?;
        let before = state.clone();
        let rows = state.rows.get(self.result.read(cx));
        let new_rows = rows.start..rows.start + text.split('\n').count() as u32;
        let edit = self.result.update(cx, |result, cx| {
            let edit = replace_rows(result, rows, Some(text), cx);
            state.rows = ResultRows::new(new_rows, result);
            edit
        })?;
        for side in [Side::Left, Side::Right] {
            state.resolution.accept(kind, side);
        }
        let after = state.clone();
        self.history.push(AcceptedEdit {
            edit,
            before: vec![(index, before)],
            after: vec![(index, after)],
        });
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use crate::application::merge_session_tests::{session, text};

    #[gpui::test]
    fn joins_only_the_simple_conflicts(cx: &mut TestAppContext) {
        let session = session(
            cx,
            "int a = 1;\n-\nb = 1\n",
            "int a = 2;\n-\nb = 2\n",
            "long a = 1;\n-\nb = 3\n",
        );
        session.update(cx, |session, cx| {
            assert_eq!(session.simple_conflicts(cx), 1);
            session.resolve_simple_conflicts(cx);
            assert_eq!(session.remaining(), (0, 1));
            assert_eq!(session.simple_conflicts(cx), 0);
        });
        assert_eq!(text(&session, cx), "long a = 2;\n-\nb = 1\n");

        session.update(cx, |session, cx| {
            session.result.update(cx, |result, cx| result.undo(cx));
        });
        assert_eq!(text(&session, cx), "int a = 1;\n-\nb = 1\n");
        session.read_with(cx, |session, cx| {
            assert_eq!(session.remaining(), (0, 2));
            assert_eq!(session.simple_conflicts(cx), 1);
        });
    }

    #[gpui::test]
    fn keeps_what_the_user_typed(cx: &mut TestAppContext) {
        let session = session(cx, "int a = 1;\n", "int a = 2;\n", "long a = 1;\n");
        session.update(cx, |session, cx| {
            session
                .result
                .update(cx, |result, cx| result.edit([(0..3, "short")], None, cx));
            assert_eq!(session.simple_conflicts(cx), 0);
        });
    }
}
