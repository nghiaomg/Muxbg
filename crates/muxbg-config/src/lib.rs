pub mod config;
pub mod keybind;
pub mod loader;

pub use config::{Config, General, Holder, Keybinds, Status};
pub use keybind::{KeyAction, KeyTable};
pub use loader::{default_path, load, load_or_default, parse, resolve, ConfigError};
