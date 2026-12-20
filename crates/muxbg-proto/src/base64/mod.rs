const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        output.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        output.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(triple >> 6) as usize & 63] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[triple as usize & 63] as char);
        } else {
            output.push('=');
        }
    }
    output
}

pub fn decode(input: &[u8]) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(input.len() / 4 * 3);
    let mut quartet = [0u8; 4];
    let mut filled = 0;
    let mut padded = 0;
    for &byte in input {
        if byte == b'=' {
            if filled < 2 {
                return None;
            }
            quartet[filled] = 0;
            filled += 1;
            padded += 1;
        } else {
            if padded > 0 {
                return None;
            }
            quartet[filled] = value(byte)?;
            filled += 1;
        }
        if filled == 4 {
            let triple = ((quartet[0] as u32) << 18)
                | ((quartet[1] as u32) << 12)
                | ((quartet[2] as u32) << 6)
                | (quartet[3] as u32);
            output.push((triple >> 16) as u8);
            if padded < 2 {
                output.push((triple >> 8) as u8);
            }
            if padded < 1 {
                output.push(triple as u8);
            }
            filled = 0;
            padded = 0;
        }
    }
    if filled == 0 {
        Some(output)
    } else {
        None
    }
}

fn value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn roundtrip_all_lengths() {
        let data: Vec<u8> = (0..=255).collect();
        for len in 0..data.len() {
            let encoded = encode(&data[..len]);
            assert_eq!(decode(encoded.as_bytes()).as_deref(), Some(&data[..len]));
        }
    }

    #[test]
    fn rejects_invalid_input() {
        assert_eq!(decode(b"!!!!"), None);
        assert_eq!(decode(b"Zg="), None);
    }
}
