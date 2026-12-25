use std::path::PathBuf;

pub const STATE_ENV: &str = "MUXBG_STATE_DIR";
pub const RUNTIME_ENV: &str = "MUXBG_RUNTIME_DIR";

pub fn state_dir() -> PathBuf {
    if let Some(value) = std::env::var_os(STATE_ENV) {
        return PathBuf::from(value);
    }
    base_state_dir().join("muxbg")
}

fn base_state_dir() -> PathBuf {
    if let Some(dir) = dirs::state_dir() {
        return dir;
    }
    if let Some(home) = dirs::home_dir() {
        return home.join(".local").join("state");
    }
    PathBuf::from(".")
}

pub fn runtime_dir() -> PathBuf {
    if let Some(value) = std::env::var_os(RUNTIME_ENV) {
        return PathBuf::from(value);
    }
    #[cfg(unix)]
    {
        if let Some(dir) = dirs::runtime_dir() {
            return dir.join("muxbg");
        }
        let uid = unsafe { libc::getuid() };
        PathBuf::from(format!("/tmp/muxbg-{uid}"))
    }
    #[cfg(not(unix))]
    {
        state_dir().join("runtime")
    }
}

pub fn state_file() -> PathBuf {
    state_dir().join("state.toml")
}

pub fn control_socket() -> PathBuf {
    runtime_dir().join("muxbg.sock")
}

pub fn holder_dir() -> PathBuf {
    runtime_dir().join("panes")
}

pub fn holder_socket(pane: u64) -> PathBuf {
    holder_dir().join(format!("{pane}.sock"))
}

pub fn log_dir() -> PathBuf {
    state_dir().join("logs")
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("muxbg")
        .join("config.toml")
}

#[derive(Debug, thiserror::Error)]
pub enum DirError {
    #[error("failed to create {path}: {source}")]
    Create {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("refusing to use {path}: it must be a directory that only you can write to")]
    Unsafe { path: PathBuf },
}

pub fn ensure_dirs() -> Result<(), DirError> {
    create_private(&state_dir())?;
    create_private(&runtime_dir())?;
    verify_private(&runtime_dir())?;
    create_private(&holder_dir())?;
    verify_private(&holder_dir())?;
    create_private(&log_dir())?;
    Ok(())
}

/// The effective user id, which owns the files and sockets this process creates.
#[cfg(unix)]
pub fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

/// Sockets may live under `/tmp`, where another user could have made the directory first.
#[cfg(unix)]
fn verify_private(path: &std::path::Path) -> Result<(), DirError> {
    use std::os::unix::fs::MetadataExt;
    let uid = current_uid();
    let own = std::fs::symlink_metadata(path).is_ok_and(|link| link.uid() == uid);
    let private = std::fs::metadata(path)
        .is_ok_and(|target| target.is_dir() && target.uid() == uid && target.mode() & 0o022 == 0);
    if own && private {
        Ok(())
    } else {
        Err(DirError::Unsafe {
            path: path.to_path_buf(),
        })
    }
}

#[cfg(not(unix))]
fn verify_private(_path: &std::path::Path) -> Result<(), DirError> {
    Ok(())
}

fn create_private(path: &std::path::Path) -> Result<(), DirError> {
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(path).map_err(|source| DirError::Create {
        path: path.to_path_buf(),
        source,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_file_lives_under_state_dir() {
        assert!(state_file().ends_with("state.toml"));
        assert!(control_socket().ends_with("muxbg.sock"));
        assert!(holder_socket(7).ends_with("7.sock"));
    }

    #[cfg(unix)]
    #[test]
    fn shared_or_foreign_directories_are_refused() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("run");
        std::fs::create_dir(&dir).unwrap();
        let chmod = |mode| {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        chmod(0o700);
        assert!(verify_private(&dir).is_ok());
        chmod(0o777);
        assert!(verify_private(&dir).is_err());

        let file = root.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(verify_private(&file).is_err());
        assert!(verify_private(&root.path().join("missing")).is_err());
    }

    #[test]
    fn env_override_is_respected() {
        let previous = std::env::var_os(STATE_ENV);
        std::env::set_var(STATE_ENV, "target/test-state");
        assert_eq!(state_dir(), PathBuf::from("target/test-state"));
        match previous {
            Some(value) => std::env::set_var(STATE_ENV, value),
            None => std::env::remove_var(STATE_ENV),
        }
    }
}
