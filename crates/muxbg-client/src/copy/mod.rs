use muxbg_proto::cell::Cell;
use muxbg_proto::color::{Attrs, Color};
use muxbg_proto::frame::{CopyLine, Render};
use muxbg_proto::geometry::Rect;
use muxbg_proto::ids::PaneId;
use muxbg_proto::key::{Key, KeyCode, Modifiers};

pub enum CopyOutcome {
    Continue,
    Exit,
    Yank(String),
}

/// A position in the copied text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Point {
    line: usize,
    col: u16,
}

/// Copy mode over one pane: its history and screen, seen through the pane's area.
pub struct CopyState {
    pane: PaneId,
    area: Rect,
    lines: Vec<CopyLine>,
    /// First line shown in the area.
    top: usize,
    cursor: Point,
    anchor: Option<Point>,
    block: bool,
}

impl CopyState {
    /// Starts on what the active pane shows. `load` adds its history afterwards.
    pub fn new(render: &Render) -> Option<Self> {
        let frame = render.panes.iter().find(|pane| pane.active)?;
        let lines = (0..frame.size.rows)
            .map(|row| CopyLine {
                cells: frame.row(row).to_vec(),
                wrapped: false,
            })
            .collect::<Vec<_>>();
        if lines.is_empty() || frame.rect.cols == 0 {
            return None;
        }
        Some(Self {
            pane: frame.pane,
            area: frame.rect,
            lines,
            top: 0,
            cursor: Point { line: 0, col: 0 },
            anchor: None,
            block: false,
        })
    }

    /// Replaces the visible lines with the whole buffer, in which `top` is the
    /// line that was first on screen. The cursor stays where it is shown.
    pub fn load(&mut self, pane: PaneId, lines: Vec<CopyLine>, top: usize) {
        if pane != self.pane || lines.is_empty() {
            return;
        }
        let last = lines.len() - 1;
        let old_top = self.top;
        for point in std::iter::once(&mut self.cursor).chain(self.anchor.as_mut()) {
            point.line = (point.line + top).saturating_sub(old_top).min(last);
        }
        self.lines = lines;
        self.top = top.min(last);
        self.follow_cursor();
    }

    /// Where the cursor is on the client's screen.
    pub fn cursor(&self) -> (u16, u16) {
        let row = self.cursor.line.saturating_sub(self.top) as u16;
        (self.area.x + self.cursor.col, self.area.y + row)
    }

    /// Moves the view by `delta` lines, negative towards older text.
    pub fn scroll(&mut self, delta: isize) {
        let rows = self.rows();
        let max = self.lines.len().saturating_sub(rows);
        self.top = self.top.saturating_add_signed(delta).min(max);
        let bottom = (self.top + rows - 1).min(self.lines.len() - 1);
        self.cursor.line = self.cursor.line.clamp(self.top, bottom);
    }

    pub fn handle_key(&mut self, key: Key) -> CopyOutcome {
        let ctrl = key.modifiers.contains(Modifiers::CTRL);
        let half = (self.rows() / 2).max(1) as isize;
        match key.code {
            KeyCode::Esc => return CopyOutcome::Exit,
            KeyCode::Char('c') if ctrl => return CopyOutcome::Exit,
            KeyCode::Char('q') if !ctrl => return CopyOutcome::Exit,
            KeyCode::Char('y') | KeyCode::Enter => return CopyOutcome::Yank(self.selected_text()),
            KeyCode::Char('v') | KeyCode::Char(' ') => {
                self.anchor = match self.anchor {
                    Some(_) => None,
                    None => Some(self.cursor),
                };
                self.block = false;
            }
            KeyCode::Char('r') => match self.anchor {
                Some(_) => self.block = !self.block,
                None => {
                    self.anchor = Some(self.cursor);
                    self.block = true;
                }
            },
            KeyCode::Char('h') | KeyCode::Left => self.move_by(-1, 0),
            KeyCode::Char('j') | KeyCode::Down => self.move_by(0, 1),
            KeyCode::Char('k') | KeyCode::Up => self.move_by(0, -1),
            KeyCode::Char('l') | KeyCode::Right => self.move_by(1, 0),
            KeyCode::Char('0') | KeyCode::Home => self.cursor.col = 0,
            KeyCode::Char('$') | KeyCode::End => self.cursor.col = self.last_col(),
            KeyCode::Char('g') => self.move_to_line(0),
            KeyCode::Char('G') => self.move_to_line(self.lines.len() - 1),
            KeyCode::PageUp => self.move_by(0, -half),
            KeyCode::PageDown => self.move_by(0, half),
            _ => {}
        }
        CopyOutcome::Continue
    }

    /// Draws the view and selection over the pane's area of a composed screen.
    pub fn draw(&self, screen: &mut [Cell], screen_cols: usize) {
        for row in 0..self.area.rows as usize {
            let line = self.top + row;
            for col in 0..self.area.cols {
                let index = (self.area.y as usize + row) * screen_cols
                    + self.area.x as usize
                    + col as usize;
                let Some(slot) = screen.get_mut(index) else {
                    continue;
                };
                *slot = self
                    .lines
                    .get(line)
                    .and_then(|line| line.cells.get(col as usize))
                    .cloned()
                    .unwrap_or_else(Cell::blank);
                if self.is_selected(Point { line, col }) {
                    slot.attrs.insert(Attrs::REVERSE);
                }
            }
        }
        self.draw_position(screen, screen_cols);
    }

    /// How far back the view is, as `[lines above the bottom/lines of history]`.
    fn draw_position(&self, screen: &mut [Cell], screen_cols: usize) {
        let history = self.lines.len().saturating_sub(self.rows());
        if history == 0 {
            return;
        }
        let text = format!("[{}/{history}]", history.saturating_sub(self.top));
        let Some(start) = (self.area.cols as usize).checked_sub(text.len()) else {
            return;
        };
        let row = self.area.y as usize * screen_cols + self.area.x as usize;
        // Covering half of a wide character takes the other half with it.
        if start > 0 && screen.get(row + start).is_some_and(Cell::is_continuation) {
            screen[row + start - 1] = Cell::blank();
        }
        for (offset, symbol) in text.chars().enumerate() {
            if let Some(slot) = screen.get_mut(row + start + offset) {
                *slot = Cell::new(symbol, Color::Default, Color::Default, Attrs::REVERSE);
            }
        }
    }

    fn is_selected(&self, point: Point) -> bool {
        let Some(anchor) = self.anchor else {
            return false;
        };
        let (start, end) = (anchor.min(self.cursor), anchor.max(self.cursor));
        if self.block {
            let left = anchor.col.min(self.cursor.col);
            let right = anchor.col.max(self.cursor.col);
            (start.line..=end.line).contains(&point.line) && (left..=right).contains(&point.col)
        } else {
            (start..=end).contains(&point)
        }
    }

    /// The selection, or the whole line under the cursor, wrapped parts included.
    pub fn selected_text(&self) -> String {
        let (start, end) = match self.anchor {
            Some(anchor) => (anchor.min(self.cursor), anchor.max(self.cursor)),
            None => {
                let mut first = self.cursor.line;
                while first > 0 && self.lines[first - 1].wrapped {
                    first -= 1;
                }
                let mut last = self.cursor.line;
                while last + 1 < self.lines.len() && self.lines[last].wrapped {
                    last += 1;
                }
                (
                    Point {
                        line: first,
                        col: 0,
                    },
                    Point {
                        line: last,
                        col: self.last_col(),
                    },
                )
            }
        };
        if let Some(anchor) = self.anchor.filter(|_| self.block) {
            let left = anchor.col.min(self.cursor.col);
            let right = anchor.col.max(self.cursor.col);
            return (start.line..=end.line)
                .map(|line| self.line_text(line, left, right).trim_end().to_string())
                .collect::<Vec<_>>()
                .join("\n");
        }
        let mut text = String::new();
        for line in start.line..=end.line {
            let from = if line == start.line { start.col } else { 0 };
            let to = if line == end.line {
                end.col
            } else {
                self.last_col()
            };
            let part = self.line_text(line, from, to);
            if line == end.line {
                text.push_str(part.trim_end());
            } else if self.lines[line].wrapped {
                text.push_str(&part);
            } else {
                text.push_str(part.trim_end());
                text.push('\n');
            }
        }
        text
    }

    fn line_text(&self, line: usize, from: u16, to: u16) -> String {
        let Some(line) = self.lines.get(line) else {
            return String::new();
        };
        let mut from = from as usize;
        // Starting on the second half of a wide character takes all of it.
        if from > 0 && line.cells.get(from).is_some_and(Cell::is_continuation) {
            from -= 1;
        }
        line.cells
            .iter()
            .take(to as usize + 1)
            .skip(from)
            .filter(|cell| !cell.is_continuation())
            .map(Cell::text)
            .collect()
    }

    fn rows(&self) -> usize {
        (self.area.rows as usize).max(1)
    }

    fn last_col(&self) -> u16 {
        self.area.cols.saturating_sub(1)
    }

    fn move_by(&mut self, dx: i32, dy: isize) {
        self.cursor.col = (self.cursor.col as i32 + dx).clamp(0, self.last_col() as i32) as u16;
        self.move_to_line(self.cursor.line.saturating_add_signed(dy));
    }

    fn move_to_line(&mut self, line: usize) {
        self.cursor.line = line.min(self.lines.len() - 1);
        self.follow_cursor();
    }

    fn follow_cursor(&mut self) {
        let rows = self.rows();
        if self.cursor.line < self.top {
            self.top = self.cursor.line;
        } else if self.cursor.line >= self.top + rows {
            self.top = self.cursor.line + 1 - rows;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use muxbg_proto::frame::PaneFrame;
    use muxbg_proto::geometry::Size;

    fn cells(text: &str, cols: u16) -> Vec<Cell> {
        (0..cols as usize)
            .map(|col| {
                let symbol = text.chars().nth(col).unwrap_or(' ');
                Cell::new(symbol, Color::Default, Color::Default, Attrs::default())
            })
            .collect()
    }

    fn frame(id: u64, x: u16, active: bool, rows: &[&str]) -> PaneFrame {
        let rect = Rect::new(x, 0, 10, rows.len() as u16);
        PaneFrame {
            pane: PaneId(id),
            rect,
            size: rect.size(),
            cells: rows.iter().flat_map(|row| cells(row, 10)).collect(),
            cursor: None,
            title: String::new(),
            active,
            scroll_offset: 0,
            alive: true,
        }
    }

    fn render(panes: Vec<PaneFrame>) -> Render {
        Render {
            size: Size::new(21, 4),
            panes,
            status: Vec::new(),
            cursor: None,
            message: None,
        }
    }

    fn state(rows: &[&str]) -> CopyState {
        CopyState::new(&render(vec![frame(1, 0, true, rows)])).unwrap()
    }

    fn line(text: &str, wrapped: bool) -> CopyLine {
        CopyLine {
            cells: cells(text, text.chars().count() as u16),
            wrapped,
        }
    }

    fn press(state: &mut CopyState, keys: &str) {
        for key in keys.chars() {
            state.handle_key(Key::char(key));
        }
    }

    #[test]
    fn stays_inside_the_active_pane() {
        let panes = vec![
            frame(1, 0, false, &["left one", "left two"]),
            frame(2, 11, true, &["right one", "right two"]),
        ];
        let mut state = CopyState::new(&render(panes)).unwrap();
        assert_eq!(state.selected_text(), "right one");
        press(&mut state, "hhhjjj$");
        assert_eq!(state.cursor(), (20, 1));
    }

    #[test]
    fn selection_flows_along_the_lines() {
        let mut state = state(&["left one", "left two", "left six"]);
        press(&mut state, "lllllvj");
        press(&mut state, "hh");
        assert_eq!(state.selected_text(), "one\nleft");
    }

    #[test]
    fn rectangle_selection_keeps_its_columns() {
        let mut state = state(&["abcd", "efgh", "ijkl"]);
        press(&mut state, "lrjjl");
        assert_eq!(state.selected_text(), "bc\nfg\njk");
    }

    #[test]
    fn wrapped_lines_copy_as_one() {
        let mut state = state(&["", ""]);
        state.load(
            PaneId(1),
            vec![line("0123456789", true), line("abc", false)],
            0,
        );
        press(&mut state, "j");
        assert_eq!(state.selected_text(), "0123456789abc");
    }

    #[test]
    fn history_is_reached_by_moving_up() {
        let mut state = state(&["new one", "new two"]);
        press(&mut state, "j");
        let lines = vec![
            line("old one", false),
            line("old two", false),
            line("new one", false),
            line("new two", false),
        ];
        state.load(PaneId(1), lines, 2);
        assert_eq!(state.cursor(), (0, 1));
        assert_eq!(state.selected_text(), "new two");
        press(&mut state, "kkk");
        assert_eq!(state.cursor(), (0, 0));
        assert_eq!(state.selected_text(), "old one");
        press(&mut state, "G");
        assert_eq!(state.selected_text(), "new two");
        state.scroll(-9);
        assert_eq!(state.selected_text(), "old two");
    }

    #[test]
    fn history_of_another_pane_is_ignored() {
        let mut state = state(&["here"]);
        state.load(PaneId(7), vec![line("there", false)], 0);
        assert_eq!(state.selected_text(), "here");
    }

    #[test]
    fn draws_over_its_own_area_only() {
        let panes = vec![frame(1, 0, false, &["aaa"]), frame(2, 11, true, &["bbb"])];
        let mut state = CopyState::new(&render(panes)).unwrap();
        press(&mut state, "vl");
        let mut screen = vec![Cell::blank(); 21];
        state.draw(&mut screen, 21);
        assert!(screen[..11].iter().all(Cell::is_blank));
        assert!(screen[11].attrs.contains(Attrs::REVERSE));
        assert!(screen[12].attrs.contains(Attrs::REVERSE));
        assert!(!screen[13].attrs.contains(Attrs::REVERSE));
    }

    #[test]
    fn quit_keys_exit() {
        let mut state = state(&["x"]);
        assert!(matches!(
            state.handle_key(Key::plain(KeyCode::Esc)),
            CopyOutcome::Exit
        ));
    }
}
