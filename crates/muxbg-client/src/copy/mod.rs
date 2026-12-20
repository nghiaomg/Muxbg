use muxbg_proto::cell::Cell;
use muxbg_proto::color::Attrs;
use muxbg_proto::frame::Render;
use muxbg_proto::key::{Key, KeyCode, Modifiers};

pub enum CopyOutcome {
    Continue,
    Exit,
    Yank(String),
}

pub struct CopyState {
    screen: Vec<Cell>,
    cols: u16,
    rows: u16,
    cursor: (u16, u16),
    anchor: Option<(u16, u16)>,
    selecting: bool,
}

impl CopyState {
    pub fn new(render: &Render) -> Self {
        let (screen, size) = crate::render::compose(render);
        let status = if render.status.is_empty() { 0 } else { 1 };
        Self {
            screen,
            cols: size.cols,
            rows: size.rows.saturating_sub(status).max(1),
            cursor: (0, 0),
            anchor: None,
            selecting: false,
        }
    }

    pub fn cursor(&self) -> (u16, u16) {
        self.cursor
    }

    pub fn handle_key(&mut self, key: Key) -> CopyOutcome {
        let ctrl = key.modifiers.contains(Modifiers::CTRL);
        match key.code {
            KeyCode::Esc => CopyOutcome::Exit,
            KeyCode::Char('c') if ctrl => CopyOutcome::Exit,
            KeyCode::Char('q') if !ctrl => CopyOutcome::Exit,
            KeyCode::Char('v') | KeyCode::Char(' ') => {
                if self.selecting {
                    self.selecting = false;
                    self.anchor = None;
                } else {
                    self.selecting = true;
                    self.anchor = Some(self.cursor);
                }
                CopyOutcome::Continue
            }
            KeyCode::Char('y') | KeyCode::Enter => CopyOutcome::Yank(self.selected_text()),
            KeyCode::Char('h') | KeyCode::Left => {
                self.move_by(-1, 0);
                CopyOutcome::Continue
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_by(0, 1);
                CopyOutcome::Continue
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_by(0, -1);
                CopyOutcome::Continue
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.move_by(1, 0);
                CopyOutcome::Continue
            }
            KeyCode::Char('0') | KeyCode::Home => {
                self.cursor.0 = 0;
                CopyOutcome::Continue
            }
            KeyCode::Char('$') | KeyCode::End => {
                self.cursor.0 = self.cols.saturating_sub(1);
                CopyOutcome::Continue
            }
            KeyCode::Char('g') => {
                self.cursor.1 = 0;
                CopyOutcome::Continue
            }
            KeyCode::Char('G') => {
                self.cursor.1 = self.rows.saturating_sub(1);
                CopyOutcome::Continue
            }
            KeyCode::PageUp => {
                self.move_by(0, -((self.rows as i32 / 2).max(1)));
                CopyOutcome::Continue
            }
            KeyCode::PageDown => {
                self.move_by(0, (self.rows as i32 / 2).max(1));
                CopyOutcome::Continue
            }
            _ => CopyOutcome::Continue,
        }
    }

    pub fn apply_highlight(&self, cells: &mut [Cell]) {
        if !self.selecting {
            return;
        }
        let (start, end) = self.bounds();
        for y in start.1..=end.1 {
            for x in start.0..=end.0 {
                if let Some(cell) = cells.get_mut(y as usize * self.cols as usize + x as usize) {
                    cell.attrs.insert(Attrs::REVERSE);
                }
            }
        }
    }

    pub fn bounds(&self) -> ((u16, u16), (u16, u16)) {
        let anchor = self.anchor.unwrap_or(self.cursor);
        let (x0, y0) = anchor;
        let (x1, y1) = self.cursor;
        ((x0.min(x1), y0.min(y1)), (x0.max(x1), y0.max(y1)))
    }

    pub fn selected_text(&self) -> String {
        if self.selecting {
            let (start, end) = self.bounds();
            let mut lines = Vec::new();
            for y in start.1..=end.1 {
                lines.push(self.line_text(y, start.0, end.0));
            }
            lines.join("\n")
        } else {
            self.line_text(self.cursor.1, 0, self.cols.saturating_sub(1))
        }
    }

    fn line_text(&self, y: u16, x0: u16, x1: u16) -> String {
        let mut text = String::new();
        let last = x1.min(self.cols.saturating_sub(1));
        for x in x0..=last {
            if let Some(cell) = self
                .screen
                .get(y as usize * self.cols as usize + x as usize)
            {
                if !cell.is_continuation() {
                    text.push_str(&cell.text());
                }
            }
        }
        text.trim_end().to_string()
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        let x = (self.cursor.0 as i32 + dx).clamp(0, self.cols.saturating_sub(1) as i32) as u16;
        let y = (self.cursor.1 as i32 + dy).clamp(0, self.rows.saturating_sub(1) as i32) as u16;
        self.cursor = (x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use muxbg_proto::color::Color;
    use muxbg_proto::frame::PaneFrame;
    use muxbg_proto::geometry::{Rect, Size};
    use muxbg_proto::ids::PaneId;

    fn render(rows: &[&str]) -> Render {
        let cols = rows
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0) as u16;
        let rect = Rect::new(0, 0, cols, rows.len() as u16);
        let mut cells = Vec::new();
        for row in rows {
            for col in 0..cols {
                let symbol = row.chars().nth(col as usize).unwrap_or(' ');
                cells.push(Cell::new(
                    symbol,
                    Color::Default,
                    Color::Default,
                    Attrs::default(),
                ));
            }
        }
        Render {
            size: Size::new(cols, rows.len() as u16),
            panes: vec![PaneFrame {
                pane: PaneId(1),
                rect,
                size: rect.size(),
                cells,
                cursor: None,
                title: String::new(),
                active: false,
                scroll_offset: 0,
                alive: true,
            }],
            status: Vec::new(),
            cursor: None,
            message: None,
        }
    }

    fn key(code: KeyCode) -> Key {
        Key::plain(code)
    }

    #[test]
    fn moves_with_vi_keys() {
        let mut state = CopyState::new(&render(&["abc", "def"]));
        state.handle_key(key(KeyCode::Char('l')));
        state.handle_key(key(KeyCode::Char('j')));
        assert_eq!(state.cursor(), (1, 1));
        state.handle_key(key(KeyCode::Char('h')));
        state.handle_key(key(KeyCode::Char('k')));
        assert_eq!(state.cursor(), (0, 0));
    }

    #[test]
    fn clamps_at_edges() {
        let mut state = CopyState::new(&render(&["abc", "def"]));
        state.handle_key(key(KeyCode::Char('h')));
        state.handle_key(key(KeyCode::Char('k')));
        assert_eq!(state.cursor(), (0, 0));
        state.handle_key(key(KeyCode::Char('G')));
        state.handle_key(key(KeyCode::Char('$')));
        assert_eq!(state.cursor(), (2, 1));
    }

    #[test]
    fn selects_rectangle_and_yanks() {
        let mut state = CopyState::new(&render(&["abcd", "efgh", "ijkl"]));
        state.handle_key(key(KeyCode::Char('l')));
        state.handle_key(key(KeyCode::Char('v')));
        state.handle_key(key(KeyCode::Char('j')));
        state.handle_key(key(KeyCode::Char('j')));
        state.handle_key(key(KeyCode::Char('l')));
        assert_eq!(state.selected_text(), "bc\nfg\njk");
    }

    #[test]
    fn yank_without_selection_returns_line() {
        let mut state = CopyState::new(&render(&["hello", "world"]));
        state.handle_key(key(KeyCode::Char('j')));
        match state.handle_key(key(KeyCode::Char('y'))) {
            CopyOutcome::Yank(text) => assert_eq!(text, "world"),
            _ => panic!("expected yank"),
        }
    }

    #[test]
    fn quit_keys_exit() {
        let mut state = CopyState::new(&render(&["x"]));
        assert!(matches!(
            state.handle_key(key(KeyCode::Esc)),
            CopyOutcome::Exit
        ));
    }

    #[test]
    fn highlight_marks_selection() {
        let mut state = CopyState::new(&render(&["abc", "def"]));
        state.handle_key(key(KeyCode::Char('v')));
        state.handle_key(key(KeyCode::Char('l')));
        let mut cells = vec![Cell::blank(); 6];
        state.apply_highlight(&mut cells);
        assert!(cells[0].attrs.contains(Attrs::REVERSE));
        assert!(cells[1].attrs.contains(Attrs::REVERSE));
        assert!(!cells[2].attrs.contains(Attrs::REVERSE));
    }

    #[test]
    fn excludes_status_row() {
        let mut render = render(&["abc", "def"]);
        render.status = vec![Cell::blank(); 3];
        let mut state = CopyState::new(&render);
        state.handle_key(key(KeyCode::Char('G')));
        assert_eq!(state.cursor().1, 0);
    }
}
