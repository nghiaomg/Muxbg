use muxbg_proto::cell::Cell;
use muxbg_proto::color::{Attrs, Color};
use unicode_width::UnicodeWidthChar;

use crate::session::Session;
use muxbg_config::Status;

pub fn status_line(session: &Session, config: &Status, cols: u16) -> Vec<Cell> {
    if !config.enabled || cols == 0 {
        return Vec::new();
    }
    let width = cols as usize;
    let mut cells = vec![Cell::new(' ', Color::Default, Color::Default, Attrs::REVERSE); width];
    let left = expand(&config.left, session);
    put_text(&mut cells, 0, &left);
    let right = expand(&config.right, session);
    let right_width = display_width(&right);
    put_text(&mut cells, width.saturating_sub(right_width), &right);
    cells
}

fn display_width(text: &str) -> usize {
    text.chars()
        .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(0))
        .sum()
}

fn put_text(cells: &mut [Cell], start: usize, text: &str) {
    let mut x = start;
    for ch in text.chars() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width == 0 {
            if x > 0 {
                cells[x - 1].push_combining(ch);
            }
            continue;
        }
        if x + width > cells.len() {
            break;
        }
        cells[x] = Cell::new(ch, Color::Default, Color::Default, Attrs::REVERSE);
        for offset in 1..width {
            cells[x + offset] = Cell::continuation(Color::Default);
        }
        x += width;
    }
}

pub fn expand(template: &str, session: &Session) -> String {
    let window = session.window();
    let windows = session
        .windows
        .iter()
        .enumerate()
        .map(|(index, window)| format!("{index}:{}", window.name))
        .collect::<Vec<_>>()
        .join(" ");
    template
        .replace("{session}", &session.name)
        .replace(
            "{window}",
            &window.map(|window| window.name.clone()).unwrap_or_default(),
        )
        .replace("{window_index}", &session.active_window.to_string())
        .replace("{windows}", &windows)
        .replace(
            "{panes}",
            &window
                .map(|window| window.panes.len())
                .unwrap_or(0)
                .to_string(),
        )
        .replace("{time}", &local_time())
        .replace("{host}", &hostname())
}

fn hostname() -> String {
    // Shells rarely export HOSTNAME, so ask the system first.
    #[cfg(unix)]
    {
        let mut buffer = [0u8; 256];
        let result = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) };
        let name = buffer.split(|byte| *byte == 0).next().unwrap_or_default();
        if result == 0 && !name.is_empty() {
            return String::from_utf8_lossy(name).into_owned();
        }
    }
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "localhost".to_string())
}

fn local_time() -> String {
    #[cfg(unix)]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
    #[cfg(not(unix))]
    {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let minutes = (seconds / 60) % (24 * 60);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::tests::pane;
    use crate::window::Window;
    use muxbg_proto::geometry::Size;
    use muxbg_proto::ids::{SessionId, WindowId};

    fn session() -> Session {
        let mut window = Window::new(WindowId(1), "shell".into(), pane(1, 80, 23));
        window.split(
            muxbg_proto::ids::PaneId(1),
            pane(2, 40, 23),
            muxbg_layout::SplitDir::Columns,
        );
        Session::new(SessionId(1), "main".into(), Size::new(80, 24), window)
    }

    #[test]
    fn placeholders_expand() {
        let session = session();
        assert_eq!(expand("{session}", &session), "main");
        assert_eq!(expand("{window}", &session), "shell");
        assert_eq!(expand("{panes}", &session), "2");
        assert!(expand("{windows}", &session).contains("0:shell"));
        assert!(!expand("{time}", &session).is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn host_comes_from_the_system() {
        let expected = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap();
        assert_eq!(expand("{host}", &session()), expected.trim_end());
    }

    #[test]
    fn line_has_requested_width() {
        let config = Status::default();
        let line = status_line(&session(), &config, 40);
        assert_eq!(line.len(), 40);
        assert!(line.iter().all(|cell| cell.attrs.contains(Attrs::REVERSE)));
    }

    #[test]
    fn left_and_right_are_placed() {
        let config = Status {
            enabled: true,
            left: "L".into(),
            right: "R".into(),
        };
        let line = status_line(&session(), &config, 5);
        assert_eq!(line[0].symbol, 'L');
        assert_eq!(line[4].symbol, 'R');
    }

    #[test]
    fn right_side_wins_when_too_wide() {
        let config = Status {
            enabled: true,
            left: "LEFT".into(),
            right: "RIGHT".into(),
        };
        let line = status_line(&session(), &config, 3);
        assert_eq!(line[0].symbol, 'R');
        assert_eq!(line[1].symbol, 'I');
        assert_eq!(line[2].symbol, 'G');
    }

    #[test]
    fn disabled_status_is_empty() {
        let config = Status {
            enabled: false,
            ..Status::default()
        };
        assert!(status_line(&session(), &config, 10).is_empty());
    }

    #[test]
    fn wide_characters_get_continuation_cells() {
        let config = Status {
            enabled: true,
            left: "🚀X".into(),
            right: "R".into(),
        };
        let line = status_line(&session(), &config, 5);
        assert_eq!(line[0].symbol, '🚀');
        assert!(line[1].is_continuation());
        assert_eq!(line[2].symbol, 'X');
        assert_eq!(line[4].symbol, 'R');
    }
}
