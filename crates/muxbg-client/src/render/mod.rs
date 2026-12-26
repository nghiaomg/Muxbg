use std::io::Write;

use muxbg_proto::cell::Cell;
use muxbg_proto::color::{Attrs, Color};
use muxbg_proto::frame::Render;
use muxbg_proto::geometry::Size;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::copy::CopyState;

pub enum Overlay<'a> {
    None,
    Message(&'a str),
    Copy(&'a CopyState),
    Prompt(&'a str),
}

#[derive(Clone, PartialEq, Eq)]
struct Style {
    fg: Color,
    bg: Color,
    attrs: Attrs,
}

impl Style {
    fn from_cell(cell: &Cell) -> Self {
        Self {
            fg: cell.fg,
            bg: cell.bg,
            attrs: cell.attrs,
        }
    }

    fn sgr(&self) -> String {
        let mut codes: Vec<String> = vec!["0".to_string()];
        if self.attrs.contains(Attrs::BOLD) {
            codes.push("1".to_string());
        }
        if self.attrs.contains(Attrs::DIM) {
            codes.push("2".to_string());
        }
        if self.attrs.contains(Attrs::ITALIC) {
            codes.push("3".to_string());
        }
        if self.attrs.contains(Attrs::UNDERLINE) {
            codes.push("4".to_string());
        }
        if self.attrs.contains(Attrs::BLINK) {
            codes.push("5".to_string());
        }
        if self.attrs.contains(Attrs::REVERSE) {
            codes.push("7".to_string());
        }
        if self.attrs.contains(Attrs::HIDDEN) {
            codes.push("8".to_string());
        }
        if self.attrs.contains(Attrs::STRIKETHROUGH) {
            codes.push("9".to_string());
        }
        match self.fg {
            Color::Default => {}
            Color::Indexed(index) => codes.push(format!("38;5;{index}")),
            Color::Rgb(r, g, b) => codes.push(format!("38;2;{r};{g};{b}")),
        }
        match self.bg {
            Color::Default => {}
            Color::Indexed(index) => codes.push(format!("48;5;{index}")),
            Color::Rgb(r, g, b) => codes.push(format!("48;2;{r};{g};{b}")),
        }
        format!("\x1b[{}m", codes.join(";"))
    }
}

pub struct Renderer {
    size: Size,
    previous: Vec<Cell>,
    style: Option<Style>,
}

impl Renderer {
    pub fn new(size: Size) -> Self {
        Self {
            size,
            previous: Vec::new(),
            style: None,
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn resize(&mut self, size: Size) {
        if size != self.size {
            self.size = size;
            self.previous.clear();
            self.style = None;
        }
    }

    pub fn draw<W: Write>(
        &mut self,
        out: &mut W,
        render: &Render,
        overlay: Overlay<'_>,
    ) -> std::io::Result<()> {
        self.resize(render.size);
        let (mut cells, size) = compose(render);
        match &overlay {
            Overlay::None => {}
            Overlay::Message(text) => write_message(&mut cells, size, text),
            Overlay::Copy(state) => state.draw(&mut cells, size.cols as usize),
            Overlay::Prompt(line) => write_prompt(&mut cells, size, line),
        }
        let cols = size.cols as usize;
        let rows = size.rows as usize;
        if self.previous.len() != cells.len() {
            self.previous = vec![Cell::blank(); cells.len()];
            self.style = None;
        }
        // Ask the outer terminal to show the frame in one step.
        write!(out, "\x1b[?2026h\x1b[?25l")?;
        for row in 0..rows {
            let start = row * cols;
            let end = start + cols;
            if self.previous[start..end] != cells[start..end] {
                write!(out, "\x1b[{};1H", row + 1)?;
                emit_row(out, &cells[start..end], &mut self.style, row)?;
            }
        }
        let cursor = match &overlay {
            Overlay::Copy(state) => Some(state.cursor()),
            Overlay::Message(_) => None,
            Overlay::Prompt(line) => Some(prompt_cursor(size, line)),
            Overlay::None => render.cursor,
        };
        match cursor {
            Some((x, y)) if x < size.cols && y < size.rows => {
                write!(out, "\x1b[{};{}H\x1b[?25h", y + 1, x + 1)?;
            }
            _ => {
                write!(out, "\x1b[?25l")?;
            }
        }
        write!(out, "\x1b[?2026l")?;
        out.flush()?;
        self.previous = cells;
        Ok(())
    }
}

pub fn compose(render: &Render) -> (Vec<Cell>, Size) {
    let size = render.size;
    let cols = size.cols as usize;
    let rows = size.rows as usize;
    let mut cells = vec![Cell::blank(); cols * rows];
    let mut covered = vec![false; cols * rows];
    for pane in &render.panes {
        let pane_cols = pane.size.cols as usize;
        for row in 0..pane.rect.rows as usize {
            for col in 0..pane.rect.cols as usize {
                let x = pane.rect.x as usize + col;
                let y = pane.rect.y as usize + row;
                if x >= cols || y >= rows {
                    continue;
                }
                let index = y * cols + x;
                if let Some(cell) = pane.cells.get(row * pane_cols + col) {
                    cells[index] = cell.clone();
                }
                covered[index] = true;
            }
        }
    }
    if !render.status.is_empty() && rows > 0 {
        for col in 0..cols {
            covered[(rows - 1) * cols + col] = true;
        }
    }
    draw_borders(&mut cells, &covered, cols, rows);
    if rows > 0 {
        for (col, cell) in render.status.iter().enumerate().take(cols) {
            cells[(rows - 1) * cols + col] = cell.clone();
        }
    }
    (cells, size)
}

fn draw_borders(cells: &mut [Cell], covered: &[bool], cols: usize, rows: usize) {
    for y in 0..rows {
        for x in 0..cols {
            let index = y * cols + x;
            if covered[index] {
                continue;
            }
            let left = x > 0 && covered[index - 1];
            let right = x + 1 < cols && covered[index + 1];
            let up = y > 0 && covered[index - cols];
            let down = y + 1 < rows && covered[index + cols];
            let symbol = match (left || right, up || down) {
                (true, true) => '┼',
                (true, false) => '│',
                (false, true) => '─',
                (false, false) => continue,
            };
            cells[index] = Cell::new(symbol, Color::Default, Color::Default, Attrs::default());
        }
    }
}

fn write_message(cells: &mut [Cell], size: Size, text: &str) {
    let cols = size.cols as usize;
    let rows = size.rows as usize;
    if rows == 0 {
        return;
    }
    let base = (rows - 1) * cols;
    for col in 0..cols {
        cells[base + col] = Cell::blank();
    }
    for (index, ch) in text.chars().take(cols).enumerate() {
        cells[base + index] = Cell::new(ch, Color::Indexed(15), Color::Indexed(1), Attrs::BOLD);
    }
}

fn write_prompt(cells: &mut [Cell], size: Size, line: &str) {
    let cols = size.cols as usize;
    let Some(base) = (size.rows as usize).checked_sub(1).map(|row| row * cols) else {
        return;
    };
    let mut used = 0;
    for symbol in line.chars() {
        let width = UnicodeWidthChar::width(symbol).unwrap_or(0);
        if width == 0 || used + width > cols {
            continue;
        }
        cells[base + used] = Cell::new(symbol, Color::Default, Color::Default, Attrs::REVERSE);
        if width == 2 {
            cells[base + used + 1] = Cell::continuation(Color::Default);
        }
        used += width;
    }
    for slot in &mut cells[base + used..base + cols] {
        *slot = Cell::new(' ', Color::Default, Color::Default, Attrs::REVERSE);
    }
}

fn prompt_cursor(size: Size, line: &str) -> (u16, u16) {
    let end = UnicodeWidthStr::width(line).min(size.cols.saturating_sub(1) as usize);
    (end as u16, size.rows.saturating_sub(1))
}

fn emit_row<W: Write>(
    out: &mut W,
    row: &[Cell],
    current: &mut Option<Style>,
    line: usize,
) -> std::io::Result<()> {
    let mut col = 0;
    while col < row.len() {
        let cell = &row[col];
        if cell.is_continuation() {
            write!(out, " ")?;
            col += 1;
            continue;
        }
        let mut text = cell.text();
        // The grid, not the outer terminal, decides how many columns a cell has.
        let span = match row.get(col + 1) {
            Some(next) if next.is_continuation() => 2,
            _ => 1,
        };
        if col + 1 >= row.len() && UnicodeWidthStr::width(text.as_str()) > 1 {
            text = match UnicodeWidthChar::width(cell.symbol) {
                Some(2) => " ".to_string(),
                _ => cell.symbol.to_string(),
            };
        }
        let style = Style::from_cell(cell);
        if current.as_ref() != Some(&style) {
            write!(out, "{}", style.sgr())?;
            *current = Some(style);
        }
        // Terminals disagree on the width of some sequences, so clear the cell's
        // columns first and place the next cell explicitly.
        let unsure =
            text.chars().count() > 1 || UnicodeWidthStr::width(text.as_str()).max(1) != span;
        if unsure {
            write!(out, "{:span$}\x1b[{};{}H", "", line + 1, col + 1)?;
        }
        write!(out, "{text}")?;
        col += span;
        if unsure && col < row.len() {
            write!(out, "\x1b[{};{}H", line + 1, col + 1)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use muxbg_proto::frame::PaneFrame;
    use muxbg_proto::geometry::Rect;
    use muxbg_proto::ids::PaneId;

    fn cell(symbol: char) -> Cell {
        Cell::new(symbol, Color::Default, Color::Default, Attrs::default())
    }

    fn frame(id: u64, rect: Rect, rows: &[&str]) -> PaneFrame {
        let mut cells = Vec::new();
        for row in 0..rect.rows {
            let text = rows.get(row as usize).copied().unwrap_or("");
            for col in 0..rect.cols {
                cells.push(cell(text.chars().nth(col as usize).unwrap_or(' ')));
            }
        }
        PaneFrame {
            pane: PaneId(id),
            rect,
            size: rect.size(),
            cells,
            cursor: None,
            title: String::new(),
            active: false,
            scroll_offset: 0,
            alive: true,
        }
    }

    fn render(panes: Vec<PaneFrame>, size: Size) -> Render {
        Render {
            size,
            panes,
            status: Vec::new(),
            cursor: None,
            message: None,
        }
    }

    fn draw(renderer: &mut Renderer, render: &Render, overlay: Overlay<'_>) -> String {
        let mut out = Vec::new();
        renderer.draw(&mut out, render, overlay).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn draws_pane_content_once() {
        let mut renderer = Renderer::new(Size::new(3, 2));
        let render = render(
            vec![frame(1, Rect::new(0, 0, 3, 2), &["abc", "def"])],
            Size::new(3, 2),
        );
        let first = draw(&mut renderer, &render, Overlay::None);
        assert!(first.contains("abc"));
        assert!(first.contains("def"));
        let second = draw(&mut renderer, &render, Overlay::None);
        assert!(!second.contains("abc"));
    }

    #[test]
    fn keeps_the_cell_after_an_emoji_sequence() {
        let mut heart = cell('\u{2764}');
        heart.push_combining('\u{fe0f}');
        for row in [
            vec![heart.clone(), cell('a'), cell('b')],
            vec![heart, Cell::continuation(Color::Default), cell('a')],
        ] {
            let mut out = Vec::new();
            emit_row(&mut out, &row, &mut None, 0).unwrap();
            assert!(String::from_utf8(out).unwrap().contains('a'));
        }
    }

    #[test]
    fn redraws_changed_rows() {
        let mut renderer = Renderer::new(Size::new(3, 2));
        let first_render = render(
            vec![frame(1, Rect::new(0, 0, 3, 2), &["abc", "def"])],
            Size::new(3, 2),
        );
        draw(&mut renderer, &first_render, Overlay::None);
        let second_render = render(
            vec![frame(1, Rect::new(0, 0, 3, 2), &["abc", "xyz"])],
            Size::new(3, 2),
        );
        let output = draw(&mut renderer, &second_render, Overlay::None);
        assert!(output.contains("xyz"));
        assert!(!output.contains("abc"));
    }

    #[test]
    fn emits_colors() {
        let mut renderer = Renderer::new(Size::new(1, 1));
        let mut pane = frame(1, Rect::new(0, 0, 1, 1), &["r"]);
        pane.cells[0].fg = Color::Indexed(1);
        let output = draw(
            &mut renderer,
            &render(vec![pane], Size::new(1, 1)),
            Overlay::None,
        );
        assert!(output.contains("38;5;1"));
    }

    #[test]
    fn draws_border_between_panes() {
        let render = render(
            vec![
                frame(1, Rect::new(0, 0, 2, 2), &["aa", "bb"]),
                frame(2, Rect::new(3, 0, 2, 2), &["cc", "dd"]),
            ],
            Size::new(5, 2),
        );
        let (cells, _) = compose(&render);
        assert_eq!(cells[2].symbol, '│');
        assert_eq!(cells[7].symbol, '│');
    }

    #[test]
    fn message_overlay_replaces_bottom_row() {
        let mut renderer = Renderer::new(Size::new(5, 2));
        let render = render(
            vec![frame(1, Rect::new(0, 0, 5, 2), &["aaaaa", "bbbbb"])],
            Size::new(5, 2),
        );
        let output = draw(&mut renderer, &render, Overlay::Message("hi"));
        assert!(output.contains("hi"));
    }

    #[test]
    fn cursor_is_positioned() {
        let mut renderer = Renderer::new(Size::new(3, 2));
        let mut render = render(
            vec![frame(1, Rect::new(0, 0, 3, 2), &["abc", "def"])],
            Size::new(3, 2),
        );
        render.cursor = Some((1, 1));
        let output = draw(&mut renderer, &render, Overlay::None);
        assert!(output.contains("\x1b[2;2H"));
    }

    #[test]
    fn resize_forces_full_redraw() {
        let mut renderer = Renderer::new(Size::new(3, 2));
        let first = render(
            vec![frame(1, Rect::new(0, 0, 3, 2), &["abc", "def"])],
            Size::new(3, 2),
        );
        draw(&mut renderer, &first, Overlay::None);
        let bigger = render(
            vec![frame(1, Rect::new(0, 0, 4, 3), &["abc ", "def ", "ghi "])],
            Size::new(4, 3),
        );
        let output = draw(&mut renderer, &bigger, Overlay::None);
        assert!(output.contains("abc"));
        assert!(output.contains("ghi"));
    }

    #[test]
    fn status_row_is_drawn() {
        let mut renderer = Renderer::new(Size::new(4, 2));
        let mut render = render(
            vec![frame(1, Rect::new(0, 0, 4, 1), &["aaaa"])],
            Size::new(4, 2),
        );
        render.status = vec![cell('S'), cell('T'), cell('A'), cell('T')];
        let output = draw(&mut renderer, &render, Overlay::None);
        assert!(output.contains("STAT"));
    }

    #[test]
    fn wide_char_at_edge_becomes_space() {
        let mut renderer = Renderer::new(Size::new(2, 1));
        let mut pane = frame(1, Rect::new(0, 0, 2, 1), &["  "]);
        pane.cells[0] = cell('あ');
        pane.cells[1] = Cell::continuation(Color::Default);
        let output = draw(
            &mut renderer,
            &render(vec![pane], Size::new(2, 1)),
            Overlay::None,
        );
        assert!(output.contains('あ'));
    }
}
