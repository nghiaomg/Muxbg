#![no_main]

use libfuzzer_sys::fuzz_target;
use muxbg_proto::geometry::Size;
use muxbg_term::Terminal;

fuzz_target!(|data: &[u8]| {
    let mut term = Terminal::new(Size::new(80, 24), 1000);
    term.advance(data);
    let _ = term.take_events();
    let _ = term.view();
    term.scroll(10);
    let _ = term.view();
    term.resize(Size::new(20, 5));
    term.advance(data);
    let _ = term.take_events();
});
