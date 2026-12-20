use muxbg_proto::ids::PaneId;
use serde::{Deserialize, Serialize};

use crate::geometry::PaneRect;

pub const DEFAULT_RATIO: u16 = 500;
pub const MIN_RATIO: u16 = 50;
pub const MAX_RATIO: u16 = 950;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitDir {
    Columns,
    Rows,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Node {
    Pane(PaneId),
    Split {
        dir: SplitDir,
        ratio: u16,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    pub fn pane(pane: PaneId) -> Self {
        Node::Pane(pane)
    }

    pub fn split(dir: SplitDir, first: Node, second: Node) -> Self {
        Node::Split {
            dir,
            ratio: DEFAULT_RATIO,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    pub fn contains(&self, pane: PaneId) -> bool {
        match self {
            Node::Pane(id) => *id == pane,
            Node::Split { first, second, .. } => first.contains(pane) || second.contains(pane),
        }
    }

    pub fn first_pane(&self) -> PaneId {
        match self {
            Node::Pane(id) => *id,
            Node::Split { first, .. } => first.first_pane(),
        }
    }

    pub fn collect_panes(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Pane(id) => out.push(*id),
            Node::Split { first, second, .. } => {
                first.collect_panes(out);
                second.collect_panes(out);
            }
        }
    }

    pub fn replace_pane(&mut self, target: PaneId, replacement: Node) -> bool {
        match self {
            Node::Pane(id) if *id == target => {
                *self = replacement;
                true
            }
            Node::Pane(_) => false,
            Node::Split { first, second, .. } => {
                first.replace_pane(target, replacement.clone())
                    || second.replace_pane(target, replacement)
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    root: Option<Node>,
    active: Option<PaneId>,
    zoomed: Option<PaneId>,
}

impl Layout {
    pub fn single(pane: PaneId) -> Self {
        Self {
            root: Some(Node::Pane(pane)),
            active: Some(pane),
            zoomed: None,
        }
    }

    pub fn from_root(root: Node) -> Self {
        let active = Some(root.first_pane());
        Self {
            root: Some(root),
            active,
            zoomed: None,
        }
    }

    pub fn root(&self) -> Option<&Node> {
        self.root.as_ref()
    }

    pub fn root_mut(&mut self) -> Option<&mut Node> {
        self.root.as_mut()
    }

    pub fn active(&self) -> Option<PaneId> {
        self.active
    }

    pub fn zoomed(&self) -> Option<PaneId> {
        self.zoomed
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    pub fn contains(&self, pane: PaneId) -> bool {
        self.root.as_ref().is_some_and(|root| root.contains(pane))
    }

    pub fn panes(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            root.collect_panes(&mut out);
        }
        out
    }

    pub fn pane_count(&self) -> usize {
        self.panes().len()
    }

    pub fn set_active(&mut self, pane: PaneId) -> bool {
        if self.contains(pane) {
            self.active = Some(pane);
            true
        } else {
            false
        }
    }

    pub fn split(&mut self, target: PaneId, new_pane: PaneId, dir: SplitDir) -> bool {
        let Some(root) = self.root.as_mut() else {
            return false;
        };
        let replacement = Node::Split {
            dir,
            ratio: DEFAULT_RATIO,
            first: Box::new(Node::Pane(target)),
            second: Box::new(Node::Pane(new_pane)),
        };
        if root.replace_pane(target, replacement) {
            self.active = Some(new_pane);
            if self.zoomed == Some(target) {
                self.zoomed = None;
            }
            true
        } else {
            false
        }
    }

    pub fn close(&mut self, pane: PaneId) -> bool {
        let Some(root) = self.root.take() else {
            return true;
        };
        let remaining = close_node(root, pane);
        self.root = remaining;
        if self.zoomed == Some(pane) {
            self.zoomed = None;
        }
        if self.active == Some(pane) {
            self.active = self.panes().first().copied();
        }
        self.root.is_none()
    }

    pub fn zoom(&mut self, pane: PaneId) -> bool {
        if !self.contains(pane) {
            return false;
        }
        if self.zoomed == Some(pane) {
            self.zoomed = None;
        } else {
            self.zoomed = Some(pane);
        }
        true
    }

    pub fn unzoom(&mut self) {
        self.zoomed = None;
    }

    pub fn rects(&self, area: muxbg_proto::geometry::Rect) -> Vec<PaneRect> {
        if let Some(zoomed) = self.zoomed {
            if self.contains(zoomed) {
                return vec![PaneRect {
                    pane: zoomed,
                    rect: area,
                }];
            }
        }
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            crate::geometry::collect(root, area, &mut out);
        }
        out
    }

    pub fn rect_of(&self, pane: PaneId, area: muxbg_proto::geometry::Rect) -> Option<PaneRect> {
        self.rects(area)
            .into_iter()
            .find(|entry| entry.pane == pane)
    }
}

fn close_node(node: Node, target: PaneId) -> Option<Node> {
    match node {
        Node::Pane(id) => {
            if id == target {
                None
            } else {
                Some(Node::Pane(id))
            }
        }
        Node::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            let first = close_node(*first, target);
            let second = close_node(*second, target);
            match (first, second) {
                (None, None) => None,
                (Some(node), None) | (None, Some(node)) => Some(node),
                (Some(first), Some(second)) => Some(Node::Split {
                    dir,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_close_roundtrip() {
        let mut layout = Layout::single(PaneId(1));
        assert!(layout.split(PaneId(1), PaneId(2), SplitDir::Columns));
        assert_eq!(layout.panes(), vec![PaneId(1), PaneId(2)]);
        assert_eq!(layout.active(), Some(PaneId(2)));
        assert!(!layout.close(PaneId(2)));
        assert_eq!(layout.panes(), vec![PaneId(1)]);
        assert_eq!(layout.active(), Some(PaneId(1)));
        assert!(layout.close(PaneId(1)));
        assert!(layout.is_empty());
    }

    #[test]
    fn close_collapses_nested_split() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.split(PaneId(2), PaneId(3), SplitDir::Rows);
        layout.close(PaneId(2));
        assert_eq!(layout.panes(), vec![PaneId(1), PaneId(3)]);
    }

    #[test]
    fn zoom_limits_rects() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.zoom(PaneId(1));
        let rects = layout.rects(muxbg_proto::geometry::Rect::new(0, 0, 10, 10));
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].pane, PaneId(1));
        layout.zoom(PaneId(1));
        assert_eq!(
            layout
                .rects(muxbg_proto::geometry::Rect::new(0, 0, 10, 10))
                .len(),
            2
        );
    }

    #[test]
    fn split_missing_target_fails() {
        let mut layout = Layout::single(PaneId(1));
        assert!(!layout.split(PaneId(9), PaneId(2), SplitDir::Columns));
    }
}
