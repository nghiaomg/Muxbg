use muxbg_proto::command::Command;
use muxbg_proto::key::{Key, KeyCode, Modifiers};

const MAX_NAME: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    RenameWindow,
    RenameSession,
}

pub enum PromptOutcome {
    Continue,
    Cancel,
    Submit(Command),
}

/// A one-line question shown over the status bar.
pub struct Prompt {
    kind: PromptKind,
    text: String,
}

impl Prompt {
    pub fn new(kind: PromptKind) -> Self {
        Self {
            kind,
            text: String::new(),
        }
    }

    pub fn line(&self) -> String {
        let label = match self.kind {
            PromptKind::RenameWindow => "window",
            PromptKind::RenameSession => "session",
        };
        format!("rename {label}: {}", self.text)
    }

    pub fn insert(&mut self, text: &str) {
        let room = MAX_NAME.saturating_sub(self.text.chars().count());
        self.text
            .extend(text.chars().filter(|c| !c.is_control()).take(room));
    }

    pub fn handle_key(&mut self, key: Key) -> PromptOutcome {
        let ctrl = key.modifiers.contains(Modifiers::CTRL);
        match key.code {
            KeyCode::Esc => return PromptOutcome::Cancel,
            KeyCode::Char('c') if ctrl => return PromptOutcome::Cancel,
            KeyCode::Char('u') if ctrl => self.text.clear(),
            KeyCode::Char(c) if !ctrl => self.insert(&c.to_string()),
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Enter => {
                let name = self.text.trim().to_string();
                if name.is_empty() {
                    return PromptOutcome::Cancel;
                }
                return PromptOutcome::Submit(match self.kind {
                    PromptKind::RenameWindow => Command::RenameWindow { name },
                    PromptKind::RenameSession => Command::RenameSession { name },
                });
            }
            _ => {}
        }
        PromptOutcome::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_name(prompt: &mut Prompt, name: &str) {
        for c in name.chars() {
            prompt.handle_key(Key::char(c));
        }
    }

    #[test]
    fn submits_the_typed_name() {
        let mut prompt = Prompt::new(PromptKind::RenameWindow);
        type_name(&mut prompt, " việc x");
        prompt.handle_key(Key::plain(KeyCode::Backspace));
        assert_eq!(prompt.line(), "rename window:  việc ");
        match prompt.handle_key(Key::plain(KeyCode::Enter)) {
            PromptOutcome::Submit(command) => assert_eq!(
                command,
                Command::RenameWindow {
                    name: "việc".to_string()
                }
            ),
            _ => panic!("expected submit"),
        }
    }

    #[test]
    fn empty_name_and_escape_cancel() {
        let mut prompt = Prompt::new(PromptKind::RenameSession);
        assert!(matches!(
            prompt.handle_key(Key::plain(KeyCode::Enter)),
            PromptOutcome::Cancel
        ));
        assert!(matches!(
            prompt.handle_key(Key::plain(KeyCode::Esc)),
            PromptOutcome::Cancel
        ));
    }

    #[test]
    fn pasted_text_loses_control_characters() {
        let mut prompt = Prompt::new(PromptKind::RenameSession);
        prompt.insert("a\x1b\nb");
        assert_eq!(prompt.line(), "rename session: ab");
    }
}
