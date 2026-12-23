use std::ops::Range;

use crate::domain::chunk::{Chunk, Side};

/// The three columns of the view, in the order they appear on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergePane {
    Left,
    Result,
    Right,
}

impl MergePane {
    pub const ALL: [Self; 3] = [Self::Left, Self::Result, Self::Right];

    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Result => 1,
            Self::Right => 2,
        }
    }
}

impl From<Side> for MergePane {
    fn from(side: Side) -> Self {
        match side {
            Side::Left => Self::Left,
            Side::Right => Self::Right,
        }
    }
}

/// The buffer rows of a chunk in each pane, end excluded.
#[derive(Clone, Debug)]
pub struct ChunkRows {
    pub left: Range<u32>,
    pub result: Range<u32>,
    pub right: Range<u32>,
}

impl ChunkRows {
    pub fn new(chunk: &Chunk, result: Range<u32>) -> Self {
        Self {
            left: chunk.left.clone(),
            result,
            right: chunk.right.clone(),
        }
    }

    pub fn in_pane(&self, pane: MergePane) -> &Range<u32> {
        match pane {
            MergePane::Left => &self.left,
            MergePane::Result => &self.result,
            MergePane::Right => &self.right,
        }
    }
}
