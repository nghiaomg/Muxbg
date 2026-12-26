use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::geometry::{Rect, Size};
use crate::ids::PaneId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneFrame {
    pub pane: PaneId,
    pub rect: Rect,
    pub size: Size,
    pub cells: Vec<Cell>,
    pub cursor: Option<(u16, u16)>,
    pub title: String,
    pub active: bool,
    pub scroll_offset: u32,
    pub alive: bool,
}

impl PaneFrame {
    pub fn row(&self, index: u16) -> &[Cell] {
        let cols = self.size.cols as usize;
        let start = index as usize * cols;
        let end = (start + cols).min(self.cells.len());
        &self.cells[start..end]
    }
}

/// A line of a pane's history or screen, as copy mode reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyLine {
    /// Trailing blanks are left out unless the line is `wrapped`.
    pub cells: Vec<Cell>,
    /// The text goes on in the next line without a line break.
    pub wrapped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Render {
    pub size: Size,
    pub panes: Vec<PaneFrame>,
    pub status: Vec<Cell>,
    pub cursor: Option<(u16, u16)>,
    pub message: Option<String>,
}

impl Render {
    pub fn empty(size: Size) -> Self {
        Self {
            size,
            panes: Vec::new(),
            status: Vec::new(),
            cursor: None,
            message: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_slices_cells() {
        let frame = PaneFrame {
            pane: PaneId(1),
            rect: Rect::new(0, 0, 2, 2),
            size: Size::new(2, 2),
            cells: vec![Cell::blank(), Cell::blank(), Cell::blank(), Cell::blank()],
            cursor: None,
            title: String::new(),
            active: true,
            scroll_offset: 0,
            alive: true,
        };
        assert_eq!(frame.row(0).len(), 2);
        assert_eq!(frame.row(1).len(), 2);
        assert_eq!(frame.row(2).len(), 0);
    }
}
