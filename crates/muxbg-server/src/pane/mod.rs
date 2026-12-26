use std::path::PathBuf;

use muxbg_proto::geometry::Size;
use muxbg_proto::ids::PaneId;
use muxbg_term::{Event as TerminalEvent, Terminal};

use crate::holder::HolderLink;

pub struct Pane {
    pub id: PaneId,
    pub term: Terminal,
    pub holder: HolderLink,
    pub size: Size,
    pub cwd: PathBuf,
    pub socket: PathBuf,
    pub title: String,
    pub last_seq: u64,
    pub alive: bool,
    pub disconnected: bool,
    /// Set while the next output is history that an earlier server already acted on.
    pub replaying: bool,
}

impl Pane {
    pub fn new(
        id: PaneId,
        size: Size,
        holder: HolderLink,
        cwd: PathBuf,
        socket: PathBuf,
        scrollback: usize,
    ) -> Self {
        Self {
            id,
            term: Terminal::new(size, scrollback),
            holder,
            size,
            cwd,
            socket,
            title: String::new(),
            last_seq: 0,
            alive: true,
            disconnected: false,
            replaying: false,
        }
    }

    pub fn feed(&mut self, seq: u64, data: &[u8]) -> Vec<TerminalEvent> {
        let end = seq + data.len() as u64;
        if end <= self.last_seq {
            return Vec::new();
        }
        let (seq, data) = if seq < self.last_seq {
            let skip = (self.last_seq - seq) as usize;
            (self.last_seq, &data[skip..])
        } else {
            (seq, data)
        };
        if seq > self.last_seq {
            tracing::warn!(pane = %self.id, expected = self.last_seq, got = seq, "terminal output gap");
        }
        self.last_seq = seq + data.len() as u64;
        self.term.advance(data);
        self.title = self.term.title().to_string();
        let events = self.term.take_events();
        // The holder sends its history as a single message.
        if std::mem::take(&mut self.replaying) {
            return Vec::new();
        }
        events
    }

    pub fn working_dir(&self) -> PathBuf {
        self.holder
            .pid()
            .and_then(crate::cwd::current)
            .unwrap_or_else(|| self.cwd.clone())
    }

    pub fn resize(&mut self, size: Size) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.term.resize(size);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use muxbg_proto::holder::ServerToHolder;

    pub fn pane(id: u64, cols: u16, rows: u16) -> Pane {
        let (sender, receiver) = tokio::sync::mpsc::channel::<ServerToHolder>(8);
        std::mem::forget(receiver);
        Pane::new(
            PaneId(id),
            Size::new(cols, rows),
            HolderLink::new(sender),
            PathBuf::from("/"),
            PathBuf::from(format!("/tmp/muxbg-{id}.sock")),
            100,
        )
    }

    #[test]
    fn feed_updates_cursor_and_title() {
        let mut pane = pane(1, 10, 3);
        pane.feed(0, b"\x1b]2;hello\x07abc");
        assert_eq!(pane.title, "hello");
        assert_eq!(pane.last_seq, 3 + b"\x1b]2;hello\x07".len() as u64);
    }

    #[test]
    fn duplicate_feed_is_ignored() {
        let mut pane = pane(1, 10, 3);
        pane.feed(0, b"abc");
        let before = pane.last_seq;
        pane.feed(0, b"abc");
        assert_eq!(pane.last_seq, before);
        assert_eq!(pane.term.screen().cursor.col, 3);
    }

    #[test]
    fn overlapping_feed_skips_prefix() {
        let mut pane = pane(1, 10, 3);
        pane.feed(0, b"abc");
        pane.feed(2, b"cde");
        assert_eq!(pane.last_seq, 5);
        let text: String = (0..5)
            .map(|col| pane.term.screen().cell(0, col).symbol)
            .collect();
        assert_eq!(text, "abcde");
    }

    #[test]
    fn replayed_queries_are_not_answered() {
        let mut pane = pane(1, 10, 3);
        pane.replaying = true;
        assert!(pane.feed(0, b"\x1b[6n").is_empty());
        assert!(!pane.replaying);
        assert!(matches!(
            pane.feed(4, b"\x1b[6n").as_slice(),
            [TerminalEvent::Response(_)]
        ));
    }

    #[test]
    fn resize_updates_terminal() {
        let mut pane = pane(1, 10, 3);
        pane.resize(Size::new(20, 5));
        assert_eq!(pane.term.size(), Size::new(20, 5));
        assert_eq!(pane.size, Size::new(20, 5));
    }
}
