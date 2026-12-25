use std::path::PathBuf;

/// The directory of the program in the foreground of the shell that `holder` runs.
#[cfg(target_os = "linux")]
pub fn current(holder: u32) -> Option<PathBuf> {
    let (shell, stat) = std::fs::read_dir("/proc")
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter_map(|pid| {
            let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            Some((pid, parse_stat(&text)?))
        })
        .find(|(_, stat)| stat.parent == holder)?;
    // The foreground group belongs to the pane only when the shell leads its own terminal session.
    let foreground = stat.foreground.filter(|_| stat.session == shell);
    foreground.and_then(dir_of).or_else(|| dir_of(shell))
}

#[cfg(not(target_os = "linux"))]
pub fn current(_holder: u32) -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
fn dir_of(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd"))
        .ok()
        .filter(|path| path.is_dir())
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq, Eq)]
struct Stat {
    parent: u32,
    session: u32,
    foreground: Option<u32>,
}

#[cfg(any(target_os = "linux", test))]
fn parse_stat(text: &str) -> Option<Stat> {
    // The command name may hold spaces and parentheses, so split after the last one.
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    Some(Stat {
        parent: fields.get(1)?.parse().ok()?,
        session: fields.get(3)?.parse().ok()?,
        foreground: fields.get(5)?.parse().ok().filter(|pid| *pid > 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stat_with_awkward_command_name() {
        assert_eq!(
            parse_stat("42 (a) b (c) S 7 42 42 34816 99 0 0"),
            Some(Stat {
                parent: 7,
                session: 42,
                foreground: Some(99),
            })
        );
    }

    #[test]
    fn missing_terminal_has_no_foreground() {
        let stat = parse_stat("42 (sh) S 7 42 42 0 -1 0").unwrap();
        assert_eq!(stat.foreground, None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn finds_child_working_directory() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .current_dir(&dir)
            .spawn()
            .unwrap();
        let found = current(std::process::id());
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(found, Some(dir));
    }
}
