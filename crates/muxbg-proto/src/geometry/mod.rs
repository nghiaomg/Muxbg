use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Size {
    pub const fn new(cols: u16, rows: u16) -> Self {
        Self { cols, rows }
    }

    pub const fn zero() -> Self {
        Self { cols: 0, rows: 0 }
    }

    pub const fn area(self) -> u32 {
        self.cols as u32 * self.rows as u32
    }

    pub const fn is_empty(self) -> bool {
        self.cols == 0 || self.rows == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
}

impl Rect {
    pub const fn new(x: u16, y: u16, cols: u16, rows: u16) -> Self {
        Self { x, y, cols, rows }
    }

    pub const fn size(self) -> Size {
        Size::new(self.cols, self.rows)
    }

    pub const fn right(self) -> u16 {
        self.x.saturating_add(self.cols)
    }

    pub const fn bottom(self) -> u16 {
        self.y.saturating_add(self.rows)
    }

    pub const fn is_empty(self) -> bool {
        self.cols == 0 || self.rows == 0
    }

    pub fn contains(self, x: u16, y: u16) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn intersect(self, other: Rect) -> Rect {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= x || bottom <= y {
            Rect::default()
        } else {
            Rect::new(x, y, right - x, bottom - y)
        }
    }

    pub fn center(self) -> (u32, u32) {
        (
            self.x as u32 * 2 + self.cols as u32,
            self.y as u32 * 2 + self.rows as u32,
        )
    }

    pub fn inset(self, n: u16) -> Rect {
        if self.cols <= n.saturating_mul(2) || self.rows <= n.saturating_mul(2) {
            Rect::default()
        } else {
            Rect::new(self.x + n, self.y + n, self.cols - n * 2, self.rows - n * 2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_edges() {
        let r = Rect::new(2, 3, 4, 5);
        assert!(r.contains(2, 3));
        assert!(r.contains(5, 7));
        assert!(!r.contains(6, 7));
        assert!(!r.contains(2, 8));
    }

    #[test]
    fn intersection() {
        let a = Rect::new(0, 0, 10, 10);
        let b = Rect::new(5, 5, 10, 10);
        assert_eq!(a.intersect(b), Rect::new(5, 5, 5, 5));
        assert_eq!(a.intersect(Rect::new(20, 20, 1, 1)), Rect::default());
    }

    #[test]
    fn inset_keeps_center() {
        assert_eq!(Rect::new(0, 0, 10, 10).inset(1), Rect::new(1, 1, 8, 8));
        assert!(Rect::new(0, 0, 2, 2).inset(1).is_empty());
    }
}
