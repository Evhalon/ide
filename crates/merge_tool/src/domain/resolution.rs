use super::chunk::{ChunkKind, Decision, Side};

/// Where the rows of an accepted side go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Replace,
    Append,
}

/// The decisions taken on the two sides of a chunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    left: Decision,
    right: Decision,
}

impl ChunkKind {
    /// Whether the side has something to accept or ignore.
    pub fn applies_to(self, side: Side) -> bool {
        match self {
            ChunkKind::Changed(changed) => changed == side,
            ChunkKind::SameChange | ChunkKind::Conflict => true,
        }
    }
}

impl Resolution {
    pub fn get(&self, side: Side) -> Decision {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }

    pub fn is_handled(&self, kind: ChunkKind) -> bool {
        [Side::Left, Side::Right]
            .into_iter()
            .all(|side| !self.is_pending(kind, side))
    }

    pub fn is_pending(&self, kind: ChunkKind, side: Side) -> bool {
        kind.applies_to(side) && self.get(side) == Decision::Pending
    }

    /// `None` when there is nothing to accept on that side.
    pub fn accept(&mut self, kind: ChunkKind, side: Side) -> Option<Placement> {
        if !self.is_pending(kind, side) {
            return None;
        }
        let placement = if self.get(side.opposite()) == Decision::Accepted {
            Placement::Append
        } else {
            Placement::Replace
        };
        self.decide(kind, side, Decision::Accepted);
        Some(placement)
    }

    /// Returns whether something changed.
    pub fn ignore(&mut self, kind: ChunkKind, side: Side) -> bool {
        let pending = self.is_pending(kind, side);
        if pending {
            self.decide(kind, side, Decision::Ignored);
        }
        pending
    }

    /// The decisions after taking the whole file from `side`.
    pub fn whole_file(kind: ChunkKind, side: Side) -> Self {
        let mut resolution = Self::default();
        resolution.decide(kind, side.opposite(), Decision::Ignored);
        resolution.decide(kind, side, Decision::Accepted);
        resolution
    }

    fn decide(&mut self, kind: ChunkKind, side: Side, decision: Decision) {
        // The two sides of the same change are one thing: deciding one decides the other.
        let both = kind == ChunkKind::SameChange;
        if kind.applies_to(side) && (both || side == Side::Left) {
            self.left = decision;
        }
        if kind.applies_to(side) && (both || side == Side::Right) {
            self.right = decision;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::{Accepted, Ignored, Pending};

    #[test]
    fn a_conflict_needs_both_sides() {
        let kind = ChunkKind::Conflict;
        let mut resolution = Resolution::default();
        assert_eq!(
            resolution.accept(kind, Side::Right),
            Some(Placement::Replace)
        );
        assert!(!resolution.is_handled(kind));
        assert_eq!(resolution.accept(kind, Side::Right), None);
        assert_eq!(resolution.accept(kind, Side::Left), Some(Placement::Append));
        assert!(resolution.is_handled(kind));
    }

    #[test]
    fn accepting_after_ignoring_replaces() {
        let mut resolution = Resolution::default();
        assert!(resolution.ignore(ChunkKind::Conflict, Side::Left));
        assert_eq!(
            resolution.accept(ChunkKind::Conflict, Side::Right),
            Some(Placement::Replace)
        );
    }

    #[test]
    fn only_the_changed_side_counts() {
        let kind = ChunkKind::Changed(Side::Left);
        let mut resolution = Resolution::default();
        assert_eq!(resolution.accept(kind, Side::Right), None);
        assert!(!resolution.ignore(kind, Side::Right));
        assert!(resolution.ignore(kind, Side::Left));
        assert!(resolution.is_handled(kind));
        assert_eq!(resolution.get(Side::Right), Pending);
    }

    #[test]
    fn whole_file_and_same_change() {
        let conflict = Resolution::whole_file(ChunkKind::Conflict, Side::Left);
        assert_eq!((conflict.left, conflict.right), (Accepted, Ignored));
        let same = Resolution::whole_file(ChunkKind::SameChange, Side::Left);
        assert_eq!((same.left, same.right), (Accepted, Accepted));
        let other = Resolution::whole_file(ChunkKind::Changed(Side::Right), Side::Left);
        assert_eq!((other.left, other.right), (Pending, Ignored));
    }
}
