use std::io::Write;
use std::path::Path;

pub const DOCS_URL: &str = "https://github.com/nghiaomg/Muxbg";

pub fn welcome_text(config_path: &Path) -> String {
    let mut text = String::new();
    text.push('\n');
    text.push_str("  ╭──────────────────────────────────────────╮\n");
    text.push_str("  │  ▐█▛  muxbg                              │\n");
    text.push_str("  │       resilient terminal multiplexer     │\n");
    text.push_str("  ╰──────────────────────────────────────────╯\n\n");
    text.push_str("  No sessions yet.\n\n");
    let entries = [
        ("muxbg new", "create a session"),
        ("muxbg new -s work", "create a session named \"work\""),
        ("muxbg a", "attach to the default session"),
        ("muxbg ls", "list sessions"),
        ("muxbg k 0", "kill session 0"),
        ("muxbg help", "all commands"),
    ];
    for (command, description) in entries {
        text.push_str(&format!("  {command:<21}{description}\n"));
    }
    text.push_str(&format!("\n  Config  {}\n", config_path.display()));
    text.push_str(&format!("  Docs    {DOCS_URL}\n\n"));
    text
}

pub fn print_welcome() {
    let text = welcome_text(&muxbg_config::default_path());
    let mut out = std::io::stdout();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_lists_the_first_steps() {
        let text = welcome_text(Path::new("/home/user/.config/muxbg/config.toml"));
        assert!(text.contains("No sessions yet."));
        assert!(text.contains("muxbg new"));
        assert!(text.contains("muxbg a"));
        assert!(text.contains("muxbg ls"));
        assert!(text.contains("muxbg help"));
        assert!(text.contains("/home/user/.config/muxbg/config.toml"));
        assert!(text.contains(DOCS_URL));
    }

    #[test]
    fn guide_commands_are_aligned() {
        let text = welcome_text(Path::new("/tmp/config.toml"));
        for line in text.lines() {
            if line.trim_start().starts_with("muxbg ") {
                assert!(line.len() > 21);
            }
        }
    }
}
