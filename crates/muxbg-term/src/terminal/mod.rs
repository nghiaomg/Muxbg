use muxbg_proto::geometry::Size;
use vte::Parser;

use crate::charset::CharsetState;
use crate::grid::{Cursor, Grid};
use crate::modes::Modes;
use crate::pen::Pen;
use crate::saved::SavedCursor;
use crate::scrollback::Scrollback;
use crate::tabs::Tabs;

pub const DEFAULT_SCROLLBACK: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorStyle {
    #[default]
    Block,
    BlockBlink,
    Underline,
    UnderlineBlink,
    Bar,
    BarBlink,
}

impl CursorStyle {
    pub fn from_decscusr(value: u16) -> Self {
        match value {
            2 => CursorStyle::Block,
            3 => CursorStyle::UnderlineBlink,
            4 => CursorStyle::Underline,
            5 => CursorStyle::BarBlink,
            6 => CursorStyle::Bar,
            _ => CursorStyle::BlockBlink,
        }
    }

    pub fn decscusr(self) -> u8 {
        match self {
            CursorStyle::BlockBlink => 1,
            CursorStyle::Block => 2,
            CursorStyle::UnderlineBlink => 3,
            CursorStyle::Underline => 4,
            CursorStyle::BarBlink => 5,
            CursorStyle::Bar => 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Title(String),
    Bell,
    Clipboard(String),
    Response(Vec<u8>),
}

pub struct Terminal {
    pub(crate) size: Size,
    pub(crate) primary: Grid,
    pub(crate) alternate: Grid,
    pub(crate) alt_active: bool,
    pub(crate) alt_return: Option<SavedCursor>,
    pub(crate) scrollback: Scrollback,
    pub(crate) parser: Parser,
    pub(crate) pen: Pen,
    pub(crate) modes: Modes,
    pub(crate) charset: CharsetState,
    pub(crate) tabs: Tabs,
    pub(crate) title: String,
    pub(crate) scroll_offset: usize,
    pub(crate) events: Vec<Event>,
    pub(crate) saved: [SavedCursor; 2],
    pub(crate) cursor_style: Option<CursorStyle>,
    pub(crate) last_cell: Option<(u16, u16)>,
    pub(crate) last_char: Option<char>,
}

impl Terminal {
    pub fn new(size: Size, scrollback_limit: usize) -> Self {
        let size = Size::new(size.cols.max(1), size.rows.max(1));
        Self {
            size,
            primary: Grid::new(size),
            alternate: Grid::new(size),
            alt_active: false,
            alt_return: None,
            scrollback: Scrollback::new(scrollback_limit),
            parser: Parser::new(),
            pen: Pen::default(),
            modes: Modes::default(),
            charset: CharsetState::default(),
            tabs: Tabs::new(size.cols),
            title: String::new(),
            scroll_offset: 0,
            events: Vec::new(),
            saved: [SavedCursor::default(); 2],
            cursor_style: None,
            last_cell: None,
            last_char: None,
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn advance(&mut self, bytes: &[u8]) {
        let mut parser = std::mem::take(&mut self.parser);
        {
            let mut performer = crate::performer::Performer { term: self };
            for byte in bytes {
                parser.advance(&mut performer, *byte);
            }
        }
        self.parser = parser;
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn resize(&mut self, size: Size) {
        let size = Size::new(size.cols.max(1), size.rows.max(1));
        if size == self.size {
            return;
        }
        let removed = self.primary.resize(size);
        self.alternate.resize(size);
        self.alternate.forget_cut_cells();
        for row in removed {
            self.scrollback.push(row);
        }
        self.scrollback.resize(size.cols);
        self.tabs.resize(size.cols);
        self.size = size;
        self.scroll_offset = self.scroll_offset.min(self.scrollback.len());
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn modes(&self) -> Modes {
        self.modes
    }

    pub fn application_cursor(&self) -> bool {
        self.modes.cursor_keys
    }

    pub fn bracketed_paste(&self) -> bool {
        self.modes.bracketed_paste
    }

    pub fn cursor_visible(&self) -> bool {
        self.modes.cursor_visible
    }

    /// The shape the program asked for, `None` for the outer terminal's own.
    pub fn cursor_style(&self) -> Option<CursorStyle> {
        self.cursor_style
    }

    pub fn synchronized(&self) -> bool {
        self.modes.synchronized
    }

    pub fn alternate_screen(&self) -> bool {
        self.alt_active
    }

    pub fn screen(&self) -> &Grid {
        if self.alt_active {
            &self.alternate
        } else {
            &self.primary
        }
    }

    pub(crate) fn screen_mut(&mut self) -> &mut Grid {
        if self.alt_active {
            &mut self.alternate
        } else {
            &mut self.primary
        }
    }

    pub fn scroll(&mut self, delta: i32) {
        if self.alt_active {
            return;
        }
        let max = self.scrollback.len() as i32;
        self.scroll_offset = (self.scroll_offset as i32 + delta).clamp(0, max) as usize;
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn scroll_offset(&self) -> usize {
        if self.alt_active {
            return 0;
        }
        self.scroll_offset.min(self.scrollback.len())
    }

    pub fn max_scroll(&self) -> usize {
        self.scrollback.len()
    }

    pub(crate) fn snapshot_cursor(&self) -> SavedCursor {
        SavedCursor {
            cursor: self.screen().cursor,
            pen: self.pen,
            origin: self.modes.origin,
            charset: self.charset,
        }
    }

    pub(crate) fn apply_snapshot(&mut self, saved: SavedCursor) {
        self.screen_mut().cursor = saved.cursor;
        self.pen = saved.pen;
        self.modes.origin = saved.origin;
        self.charset = saved.charset;
    }

    pub(crate) fn reset(&mut self) {
        self.primary.clear();
        self.alternate.clear();
        self.primary.cursor = Cursor::default();
        self.alternate.cursor = Cursor::default();
        self.primary.scroll_top = 0;
        self.primary.scroll_bottom = self.size.rows.saturating_sub(1);
        self.alternate.scroll_top = 0;
        self.alternate.scroll_bottom = self.size.rows.saturating_sub(1);
        self.alt_active = false;
        self.alt_return = None;
        self.pen = Pen::default();
        self.modes = Modes::default();
        self.charset = CharsetState::default();
        self.tabs = Tabs::new(self.size.cols);
        self.saved = [SavedCursor::default(); 2];
        self.cursor_style = None;
        self.scroll_offset = 0;
        self.last_cell = None;
        self.last_char = None;
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub fn terminal(cols: u16, rows: u16) -> Terminal {
        Terminal::new(Size::new(cols, rows), 100)
    }

    pub fn line_text(term: &Terminal, row: u16) -> String {
        let mut text = String::new();
        for col in 0..term.size.cols {
            let cell = term.screen().cell(row, col);
            if cell.is_continuation() {
                continue;
            }
            text.push_str(&cell.text());
        }
        text.trim_end().to_string()
    }

    pub fn feed_line(term: &mut Terminal, text: &str) {
        term.advance(text.as_bytes());
    }
}
