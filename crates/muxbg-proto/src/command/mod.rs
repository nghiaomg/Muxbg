use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplitAxis {
    Columns,
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FocusDir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    SplitPane { axis: SplitAxis },
    ClosePane,
    Focus { dir: FocusDir },
    ResizePane { dir: FocusDir, amount: i32 },
    Zoom,
    NewWindow,
    NextWindow { forward: bool },
    SelectWindow { index: u32 },
    RenameSession { name: String },
    RenameWindow { name: String },
    Scroll { delta: i32 },
    Refresh,
    Detach,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_equality() {
        assert_eq!(
            Command::SplitPane {
                axis: SplitAxis::Columns
            },
            Command::SplitPane {
                axis: SplitAxis::Columns
            }
        );
        assert_ne!(Command::Zoom, Command::ClosePane);
    }
}
