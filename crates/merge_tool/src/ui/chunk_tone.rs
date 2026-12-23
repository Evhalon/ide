use gpui::{App, Hsla};
use ui::ActiveTheme as _;

use crate::{
    application::merge_session::MergeSession,
    domain::chunk::{Chunk, ChunkKind, Decision, Side},
};

/// How a chunk is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkTone {
    Added,
    Modified,
    Removed,
    Conflict,
    /// Accepted or ignored: still visible, but it no longer asks for attention.
    Handled,
}

impl ChunkTone {
    pub const ALL: [Self; 5] = [
        Self::Added,
        Self::Modified,
        Self::Removed,
        Self::Conflict,
        Self::Handled,
    ];

    fn of(chunk: &Chunk, side: Side) -> Option<Self> {
        let rows = match side {
            Side::Left => &chunk.left,
            Side::Right => &chunk.right,
        };
        match chunk.kind {
            ChunkKind::Conflict => Some(Self::Conflict),
            ChunkKind::Changed(changed) if changed != side => None,
            ChunkKind::Changed(_) | ChunkKind::SameChange => Some(if chunk.base.is_empty() {
                Self::Added
            } else if rows.is_empty() {
                Self::Removed
            } else {
                Self::Modified
            }),
        }
    }

    /// The tone of a chunk on one side, or `None` when that side didn't change anything there.
    pub fn of_side(session: &MergeSession, index: usize, side: Side) -> Option<Self> {
        let tone = Self::of(session.chunks().get(index)?, side)?;
        // The same change on both sides is handled as a whole as soon as one is accepted.
        let is_pending =
            session.decision(index, side) == Decision::Pending && !session.is_handled(index);
        Some(if is_pending { tone } else { Self::Handled })
    }

    /// The tone of a chunk in the result, strong until both sides are handled.
    pub fn of_result(session: &MergeSession, index: usize) -> Self {
        [Side::Left, Side::Right]
            .into_iter()
            .filter_map(|side| Self::of_side(session, index, side))
            .find(|tone| *tone != Self::Handled)
            .unwrap_or(Self::Handled)
    }

    pub fn color(self) -> fn(&App) -> Hsla {
        match self {
            Self::Added => |cx| cx.theme().status().created.opacity(0.18),
            Self::Modified => |cx| cx.theme().status().info.opacity(0.18),
            Self::Removed => |cx| cx.theme().colors().text_muted.opacity(0.2),
            Self::Conflict => |cx| cx.theme().status().error.opacity(0.2),
            Self::Handled => |cx| cx.theme().colors().text_muted.opacity(0.06),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: ChunkKind, base: std::ops::Range<u32>, left: std::ops::Range<u32>) -> Chunk {
        Chunk {
            kind,
            right: base.clone(),
            base,
            left,
        }
    }

    #[test]
    fn the_tone_says_what_the_side_did() {
        let changed = ChunkKind::Changed(Side::Left);
        let tone = |chunk: &Chunk| ChunkTone::of(chunk, Side::Left);
        assert_eq!(tone(&chunk(changed, 3..3, 3..5)), Some(ChunkTone::Added));
        assert_eq!(tone(&chunk(changed, 3..5, 3..3)), Some(ChunkTone::Removed));
        assert_eq!(tone(&chunk(changed, 3..5, 3..4)), Some(ChunkTone::Modified));
        let conflict = chunk(ChunkKind::Conflict, 3..5, 3..4);
        assert_eq!(tone(&conflict), Some(ChunkTone::Conflict));
    }

    #[test]
    fn the_untouched_side_has_no_tone() {
        let chunk = chunk(ChunkKind::Changed(Side::Left), 3..5, 3..4);
        assert_eq!(ChunkTone::of(&chunk, Side::Right), None);
    }
}
