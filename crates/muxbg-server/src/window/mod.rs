use std::collections::HashMap;

use muxbg_layout::{Layout, SplitDir};
use muxbg_proto::geometry::{Rect, Size};
use muxbg_proto::ids::{PaneId, WindowId};

use crate::pane::Pane;

pub struct Window {
    pub id: WindowId,
    pub name: String,
    pub layout: Layout,
    pub panes: HashMap<PaneId, Pane>,
}

impl Window {
    pub fn new(id: WindowId, name: String, pane: Pane) -> Self {
        let layout = Layout::single(pane.id);
        let mut panes = HashMap::new();
        panes.insert(pane.id, pane);
        Self {
            id,
            name,
            layout,
            panes,
        }
    }

    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.get(&id)
    }

    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.get_mut(&id)
    }

    pub fn active_pane(&self) -> Option<PaneId> {
        self.layout.active()
    }

    pub fn split(&mut self, target: PaneId, pane: Pane, dir: SplitDir) -> bool {
        if !self.layout.split(target, pane.id, dir) {
            return false;
        }
        self.panes.insert(pane.id, pane);
        true
    }

    pub fn close(&mut self, pane: PaneId) -> bool {
        self.panes.remove(&pane);
        self.layout.close(pane);
        self.layout.is_empty()
    }

    pub fn pane_sizes(&self, area: Rect) -> Vec<(PaneId, Size)> {
        self.layout
            .rects(area)
            .into_iter()
            .filter(|entry| self.panes.contains_key(&entry.pane))
            .map(|entry| (entry.pane, entry.rect.size()))
            .collect()
    }

    pub fn active_rect(&self, area: Rect) -> Option<Rect> {
        let active = self.active_pane()?;
        self.layout.rect_of(active, area).map(|entry| entry.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::tests::pane;

    fn window() -> Window {
        Window::new(WindowId(1), "shell".into(), pane(1, 80, 23))
    }

    #[test]
    fn split_adds_pane_and_layout_entry() {
        let mut window = window();
        assert!(window.split(PaneId(1), pane(2, 40, 23), SplitDir::Columns));
        assert_eq!(window.panes.len(), 2);
        assert_eq!(window.layout.panes().len(), 2);
        assert_eq!(window.active_pane(), Some(PaneId(2)));
    }

    #[test]
    fn split_missing_target_fails() {
        let mut window = window();
        assert!(!window.split(PaneId(9), pane(2, 40, 23), SplitDir::Columns));
        assert_eq!(window.panes.len(), 1);
    }

    #[test]
    fn close_removes_pane_and_reports_empty() {
        let mut window = window();
        window.split(PaneId(1), pane(2, 40, 23), SplitDir::Columns);
        assert!(!window.close(PaneId(2)));
        assert_eq!(window.panes.len(), 1);
        assert!(window.close(PaneId(1)));
        assert!(window.layout.is_empty());
    }

    #[test]
    fn pane_sizes_match_layout() {
        let mut window = window();
        window.split(PaneId(1), pane(2, 40, 23), SplitDir::Columns);
        let sizes = window.pane_sizes(Rect::new(0, 0, 80, 23));
        assert_eq!(sizes.len(), 2);
        assert_eq!(sizes[0], (PaneId(1), Size::new(39, 23)));
        assert_eq!(sizes[1], (PaneId(2), Size::new(40, 23)));
    }
}
