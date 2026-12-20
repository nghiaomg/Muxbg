use muxbg_proto::command::FocusDir;
use muxbg_proto::geometry::Rect;

use crate::tree::Layout;

pub fn move_focus(layout: &mut Layout, dir: FocusDir, area: Rect) -> bool {
    let Some(active) = layout.active() else {
        return false;
    };
    let entries = layout.rects(area);
    let Some(current) = entries.iter().find(|entry| entry.pane == active) else {
        return false;
    };
    let (cx, cy) = current.rect.center();
    let mut best: Option<(u64, muxbg_proto::ids::PaneId)> = None;
    for entry in entries.iter().filter(|entry| entry.pane != active) {
        let (ex, ey) = entry.rect.center();
        let dx = ex as i64 - cx as i64;
        let dy = ey as i64 - cy as i64;
        let (primary, cross) = match dir {
            FocusDir::Left => (-dx, dy.unsigned_abs()),
            FocusDir::Right => (dx, dy.unsigned_abs()),
            FocusDir::Up => (-dy, dx.unsigned_abs()),
            FocusDir::Down => (dy, dx.unsigned_abs()),
        };
        if primary <= 0 {
            continue;
        }
        let score = primary as u64 * 1000 + cross;
        if best.map_or(true, |(best_score, _)| score < best_score) {
            best = Some((score, entry.pane));
        }
    }
    match best {
        Some((_, pane)) => {
            layout.set_active(pane);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Layout, SplitDir};
    use muxbg_proto::ids::PaneId;

    #[test]
    fn focus_moves_right() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.set_active(PaneId(1));
        assert!(move_focus(
            &mut layout,
            FocusDir::Right,
            Rect::new(0, 0, 80, 24)
        ));
        assert_eq!(layout.active(), Some(PaneId(2)));
    }

    #[test]
    fn focus_moves_up_from_bottom() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Rows);
        layout.set_active(PaneId(2));
        assert!(move_focus(
            &mut layout,
            FocusDir::Up,
            Rect::new(0, 0, 80, 24)
        ));
        assert_eq!(layout.active(), Some(PaneId(1)));
    }

    #[test]
    fn focus_without_neighbor_does_nothing() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.set_active(PaneId(1));
        assert!(!move_focus(
            &mut layout,
            FocusDir::Up,
            Rect::new(0, 0, 80, 24)
        ));
        assert_eq!(layout.active(), Some(PaneId(1)));
    }

    #[test]
    fn focus_prefers_aligned_neighbor() {
        let mut layout = Layout::single(PaneId(1));
        layout.split(PaneId(1), PaneId(2), SplitDir::Columns);
        layout.split(PaneId(1), PaneId(3), SplitDir::Rows);
        layout.set_active(PaneId(1));
        assert!(move_focus(
            &mut layout,
            FocusDir::Right,
            Rect::new(0, 0, 80, 24)
        ));
        assert_eq!(layout.active(), Some(PaneId(2)));
    }
}
