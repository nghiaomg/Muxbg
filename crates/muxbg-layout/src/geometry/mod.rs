use muxbg_proto::geometry::Rect;
use muxbg_proto::ids::PaneId;
use serde::{Deserialize, Serialize};

use crate::tree::{Node, SplitDir};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneRect {
    pub pane: PaneId,
    pub rect: Rect,
}

pub fn collect(node: &Node, area: Rect, out: &mut Vec<PaneRect>) {
    match node {
        Node::Pane(id) => out.push(PaneRect {
            pane: *id,
            rect: area,
        }),
        Node::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            let (first_area, second_area) = split_area(area, *dir, *ratio);
            collect(first, first_area, out);
            collect(second, second_area, out);
        }
    }
}

pub fn split_area(area: Rect, dir: SplitDir, ratio: u16) -> (Rect, Rect) {
    match dir {
        SplitDir::Columns => {
            let avail = area.cols.saturating_sub(1);
            let first_cols = clamp_first(avail, ratio);
            let second_cols = avail - first_cols;
            (
                Rect::new(area.x, area.y, first_cols, area.rows),
                Rect::new(area.x + first_cols + 1, area.y, second_cols, area.rows),
            )
        }
        SplitDir::Rows => {
            let avail = area.rows.saturating_sub(1);
            let first_rows = clamp_first(avail, ratio);
            let second_rows = avail - first_rows;
            (
                Rect::new(area.x, area.y, area.cols, first_rows),
                Rect::new(area.x, area.y + first_rows + 1, area.cols, second_rows),
            )
        }
    }
}

fn clamp_first(avail: u16, ratio: u16) -> u16 {
    if avail == 0 {
        return 0;
    }
    let raw = (avail as u32 * ratio as u32 / 1000) as u16;
    raw.clamp(1, avail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_column_split_leaves_border() {
        let (first, second) = split_area(Rect::new(0, 0, 80, 24), SplitDir::Columns, 500);
        assert_eq!(first, Rect::new(0, 0, 39, 24));
        assert_eq!(second, Rect::new(40, 0, 40, 24));
    }

    #[test]
    fn even_row_split_leaves_border() {
        let (first, second) = split_area(Rect::new(0, 0, 80, 24), SplitDir::Rows, 500);
        assert_eq!(first, Rect::new(0, 0, 80, 11));
        assert_eq!(second, Rect::new(0, 12, 80, 12));
    }

    #[test]
    fn ratio_is_respected() {
        let (first, second) = split_area(Rect::new(0, 0, 101, 10), SplitDir::Columns, 250);
        assert_eq!(first.cols, 25);
        assert_eq!(second.cols, 75);
    }

    #[test]
    fn tiny_area_does_not_underflow() {
        let (first, second) = split_area(Rect::new(0, 0, 1, 1), SplitDir::Columns, 500);
        assert_eq!(first.cols, 0);
        assert_eq!(second.cols, 0);
    }

    #[test]
    fn nested_rects_tile_area() {
        let root = Node::Split {
            dir: SplitDir::Columns,
            ratio: 500,
            first: Box::new(Node::Pane(PaneId(1))),
            second: Box::new(Node::Split {
                dir: SplitDir::Rows,
                ratio: 500,
                first: Box::new(Node::Pane(PaneId(2))),
                second: Box::new(Node::Pane(PaneId(3))),
            }),
        };
        let mut out = Vec::new();
        collect(&root, Rect::new(0, 0, 80, 24), &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].rect, Rect::new(0, 0, 39, 24));
        assert_eq!(out[1].rect, Rect::new(40, 0, 40, 11));
        assert_eq!(out[2].rect, Rect::new(40, 12, 40, 12));
    }
}
