use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct ServerOptions {
    pub config_path: Option<PathBuf>,
    pub socket: Option<PathBuf>,
    pub foreground: bool,
}
