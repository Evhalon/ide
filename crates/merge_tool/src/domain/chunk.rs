use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkKind {
    /// Only one side differs from the base.
    Changed(Side),
    /// Both sides made the same change.
    SameChange,
    Conflict,
}

/// A changed block. The ranges are rows, end excluded; unchanged rows have no chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub kind: ChunkKind,
    pub base: Range<u32>,
    pub left: Range<u32>,
    pub right: Range<u32>,
}

/// What the user did with one side of a chunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Decision {
    #[default]
    Pending,
    Accepted,
    Ignored,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

impl Chunk {
    pub fn rows(&self, side: Side) -> Range<u32> {
        match side {
            Side::Left => self.left.clone(),
            Side::Right => self.right.clone(),
        }
    }
}
