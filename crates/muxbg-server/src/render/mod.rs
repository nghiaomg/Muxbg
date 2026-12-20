use muxbg_proto::cell::Cell;
use muxbg_proto::frame::{PaneFrame, Render};
use muxbg_proto::geometry::{Rect, Size};

use crate::session::Session;
use crate::status::status_line;
use muxbg_config::Config;

pub fn status_height(config: &Config, size: Size) -> u16 {
    if config.status.enabled && size.rows > 1 {
        1
    } else {
        0
    }
}

pub fn render_session(session: &Session, config: &Config) -> Render {
    let size = session.size;
    let status_height = status_height(config, size);
    let area = Rect::new(0, 0, size.cols, size.rows.saturating_sub(status_height));
    let status = if status_height > 0 {
        status_line(session, &config.status, size.cols)
    } else {
        Vec::new()
    };
    let Some(window) = session.window() else {
        return Render {
            size,
            panes: Vec::new(),
            status,
            cursor: None,
            message: None,
        };
    };
    let active = window.active_pane();
    let mut panes = Vec::new();
    for entry in window.layout.rects(area) {
        let Some(pane) = window.panes.get(&entry.pane) else {
            continue;
        };
        let view = pane.term.view();
        let mut cells = Vec::with_capacity(entry.rect.cols as usize * entry.rect.rows as usize);
        for row in 0..entry.rect.rows {
            match view.lines.get(row as usize) {
                Some(line) => {
                    for col in 0..entry.rect.cols {
                        cells.push(
                            line.cells
                                .get(col as usize)
                                .cloned()
                                .unwrap_or_else(Cell::blank),
                        );
                    }
                }
                None => {
                    cells.extend((0..entry.rect.cols).map(|_| Cell::blank()));
                }
            }
        }
        let cursor = view
            .cursor
            .filter(|(row, col)| *row < entry.rect.rows && *col < entry.rect.cols);
        panes.push(PaneFrame {
            pane: entry.pane,
            rect: entry.rect,
            size: entry.rect.size(),
            cells,
            cursor,
            title: pane.title.clone(),
            active: active == Some(entry.pane),
            scroll_offset: view.scroll_offset as u32,
            alive: pane.alive && !pane.disconnected,
        });
    }
    let cursor = panes.iter().find(|pane| pane.active).and_then(|pane| {
        pane.cursor
            .map(|(row, col)| (pane.rect.x + col, pane.rect.y + row))
    });
    Render {
        size,
        panes,
        status,
        cursor,
        message: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::tests::pane;
    use crate::window::Window;
    use muxbg_proto::ids::{PaneId, SessionId, WindowId};

    fn session() -> Session {
        Session::new(
            SessionId(1),
            "main".into(),
            Size::new(20, 6),
            Window::new(WindowId(1), "shell".into(), pane(1, 20, 5)),
        )
    }

    #[test]
    fn render_splits_area_and_reserves_status() {
        let mut session = session();
        session.window_mut().unwrap().split(
            PaneId(1),
            pane(2, 9, 5),
            muxbg_layout::SplitDir::Columns,
        );
        let render = render_session(&session, &Config::default());
        assert_eq!(render.size, Size::new(20, 6));
        assert_eq!(render.panes.len(), 2);
        assert_eq!(render.panes[0].rect, Rect::new(0, 0, 9, 5));
        assert_eq!(render.panes[1].rect, Rect::new(10, 0, 10, 5));
        assert_eq!(render.status.len(), 20);
        assert!(render.cursor.is_some());
    }

    #[test]
    fn render_without_status_uses_full_height() {
        let mut config = Config::default();
        config.status.enabled = false;
        let render = render_session(&session(), &config);
        assert!(render.status.is_empty());
        assert_eq!(render.panes[0].rect.rows, 6);
    }

    #[test]
    fn render_cells_match_pane_size() {
        let render = render_session(&session(), &Config::default());
        let frame = &render.panes[0];
        assert_eq!(
            frame.cells.len(),
            frame.size.cols as usize * frame.size.rows as usize
        );
    }

    #[test]
    fn cursor_is_absolute() {
        let render = render_session(&session(), &Config::default());
        assert_eq!(render.panes[0].cursor, Some((0, 0)));
        assert_eq!(render.cursor, Some((0, 0)));
    }

    #[test]
    fn status_height_respects_tiny_terminal() {
        let config = Config::default();
        assert_eq!(status_height(&config, Size::new(80, 24)), 1);
        assert_eq!(status_height(&config, Size::new(80, 1)), 0);
    }
}
