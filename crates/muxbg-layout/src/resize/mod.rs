use muxbg_proto::command::FocusDir;
use muxbg_proto::geometry::Rect;
use muxbg_proto::ids::PaneId;

use crate::geometry::split_area;
use crate::tree::{Layout, Node, SplitDir, MAX_RATIO, MIN_RATIO};

pub fn resize_active(layout: &mut Layout, dir: FocusDir, amount: i32, area: Rect) -> bool {
    let Some(active) = layout.active() else {
        return false;
    };
    let Some(root) = layout.root_mut() else {
        return false;
    };
    resize_node(root, active, axis(dir), signed(dir, amount), area)
}

pub fn axis(dir: FocusDir) -> SplitDir {
    match dir {
        FocusDir::Left | FocusDir::Right => SplitDir::Columns,
        FocusDir::Up | FocusDir::Down => SplitDir::Rows,
    }
}

fn signed(dir: FocusDir, amount: i32) -> i32 {
    match dir {
        FocusDir::Right | FocusDir::Down => amount,
        FocusDir::Left | FocusDir::Up => -amount,
    }
}

fn resize_node(node: &mut Node, target: PaneId, axis: SplitDir, delta: i32, area: Rect) -> bool {
    match node {
        Node::Pane(_) => false,
        Node::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            let in_first = first.contains(target);
            let in_second = second.contains(target);
            if !in_first && !in_second {
                return false;
            }
            let (child_area_first, child_area_second) = split_area(area, *dir, *ratio);
            let child = if in_first { first } else { second };
            let child_area = if in_first {
                child_area_first
            } else {
                child_area_second
            };
            if resize_node(child, target, axis, delta, child_area) {
                return true;
            }
            if *dir != axis {
                return false;
            }
            let total = match axis {
                SplitDir::Columns => area.cols,
                SplitDir::Rows => area.rows,
            };
            if total < 4 {
                return false;
            }
            let delta_ratio = (delta as f32 * 1000.0 / total as f32).round() as i32;
            let next = (*ratio as i32 + delta_ratio).clamp(MIN_RATIO as i32, MAX_RATIO as i32);
            if next as u16 == *ratio {
                return false;
            }
            *ratio = next as u16;
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Layout, SplitDir};
    use muxbg_proto::ids::PaneId;

    #[test]
    fn resize_moves_boundary() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        let area = Rect::new(0, 0, 80, 24);
        let before = layout.rect_of(PaneId(1), area).unwrap().rect.cols;
        assert!(resize_active(&mut layout, FocusDir::Right, 10, area));
        let after = layout.rect_of(PaneId(1), area).unwrap().rect.cols;
        assert!(after > before);
    }

    #[test]
    fn resize_clamps_to_limits() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        let area = Rect::new(0, 0, 80, 24);
        assert!(resize_active(&mut layout, FocusDir::Right, 10_000, area));
        let first = layout.rect_of(PaneId(1), area).unwrap().rect.cols;
        assert!(first > 70);
        assert!(first < 80);
    }

    #[test]
    fn resize_without_matching_split_does_nothing() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        let area = Rect::new(0, 0, 80, 24);
        assert!(!resize_active(&mut layout, FocusDir::Up, 5, area));
    }

    #[test]
    fn resize_prefers_nearest_split() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.split(PaneId(2), PaneId(3), SplitDir::Columns);
        let area = Rect::new(0, 0, 80, 24);
        let outer_before = layout.rect_of(PaneId(1), area).unwrap().rect.cols;
        assert!(resize_active(&mut layout, FocusDir::Left, 4, area));
        assert_eq!(
            layout.rect_of(PaneId(1), area).unwrap().rect.cols,
            outer_before
        );
    }
}
