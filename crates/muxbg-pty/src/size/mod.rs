use muxbg_proto::geometry::Size;
use portable_pty::PtySize;

pub fn pty_size(size: Size) -> PtySize {
    PtySize {
        rows: size.rows.max(1),
        cols: size.cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_preserves_dimensions() {
        let converted = pty_size(Size::new(120, 40));
        assert_eq!(converted.cols, 120);
        assert_eq!(converted.rows, 40);
        assert_eq!(converted.pixel_width, 0);
    }

    #[test]
    fn clamps_zero_dimensions() {
        let converted = pty_size(Size::zero());
        assert_eq!(converted.cols, 1);
        assert_eq!(converted.rows, 1);
    }
}
