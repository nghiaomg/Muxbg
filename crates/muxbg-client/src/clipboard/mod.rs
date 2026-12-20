use std::io::Write;

pub fn osc52(text: &str) -> String {
    format!(
        "\x1b]52;c;{}\x07",
        muxbg_proto::base64::encode(text.as_bytes())
    )
}

pub fn write(text: &str) -> std::io::Result<()> {
    let mut out = std::io::stdout();
    out.write_all(osc52(text).as_bytes())?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc52_is_base64_encoded() {
        let sequence = osc52("hello");
        assert_eq!(sequence, "\x1b]52;c;aGVsbG8=\x07");
    }
}
