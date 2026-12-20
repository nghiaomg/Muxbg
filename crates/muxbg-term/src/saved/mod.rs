use crate::charset::CharsetState;
use crate::grid::Cursor;
use crate::pen::Pen;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedCursor {
    pub cursor: Cursor,
    pub pen: Pen,
    pub origin: bool,
    pub charset: CharsetState,
}
