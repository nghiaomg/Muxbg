use crate::terminal::{Event, Terminal};

impl Terminal {
    pub(crate) fn osc(&mut self, params: &[&[u8]]) {
        let Some(first) = params.first() else {
            return;
        };
        let code = std::str::from_utf8(first)
            .ok()
            .and_then(|text| text.parse::<u16>().ok());
        match code {
            Some(0) | Some(2) => {
                if let Some(value) = params.get(1) {
                    let title = String::from_utf8_lossy(value).into_owned();
                    self.title = title.clone();
                    self.events.push(Event::Title(title));
                }
            }
            Some(52) => {
                if let Some(data) = params.get(2) {
                    if let Some(decoded) = muxbg_proto::base64::decode(data) {
                        if let Ok(text) = String::from_utf8(decoded) {
                            self.events.push(Event::Clipboard(text));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::test_support::terminal;
    use crate::terminal::Event;

    #[test]
    fn title_is_emitted() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b]2;my title\x07");
        assert_eq!(term.title(), "my title");
        match term.take_events().as_slice() {
            [Event::Title(title)] => assert_eq!(title, "my title"),
            other => panic!("unexpected events: {other:?}"),
        }
    }

    #[test]
    fn clipboard_osc52_is_decoded() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b]52;c;aGVsbG8=\x07");
        match term.take_events().as_slice() {
            [Event::Clipboard(text)] => assert_eq!(text, "hello"),
            other => panic!("unexpected events: {other:?}"),
        }
    }

    #[test]
    fn invalid_osc_is_ignored() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b]999;whatever\x07");
        assert!(term.take_events().is_empty());
    }

    #[test]
    fn osc52_with_bad_base64_is_ignored() {
        let mut term = terminal(10, 2);
        term.advance(b"\x1b]52;c;!!!!\x07");
        assert!(term.take_events().is_empty());
    }
}
