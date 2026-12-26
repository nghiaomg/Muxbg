#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseModes {
    pub x10: bool,
    pub normal: bool,
    pub button: bool,
    pub any: bool,
    pub utf8: bool,
    pub sgr: bool,
    pub urxvt: bool,
}

impl MouseModes {
    pub fn enabled(&self) -> bool {
        self.x10 || self.normal || self.button || self.any
    }

    pub fn set(&mut self, mode: u16, on: bool) {
        let slot = match mode {
            9 => &mut self.x10,
            1000 => &mut self.normal,
            1002 => &mut self.button,
            1003 => &mut self.any,
            1005 => &mut self.utf8,
            1006 => &mut self.sgr,
            1015 => &mut self.urxvt,
            _ => return,
        };
        *slot = on;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub autowrap: bool,
    pub origin: bool,
    pub insert: bool,
    pub cursor_keys: bool,
    pub keypad: bool,
    pub cursor_visible: bool,
    pub bracketed_paste: bool,
    pub reverse_video: bool,
    /// The program is in the middle of an update and asked not to be drawn yet.
    pub synchronized: bool,
    pub mouse: MouseModes,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            autowrap: true,
            origin: false,
            insert: false,
            cursor_keys: false,
            keypad: false,
            cursor_visible: true,
            bracketed_paste: false,
            reverse_video: false,
            synchronized: false,
            mouse: MouseModes::default(),
        }
    }
}

impl Modes {
    pub fn set_private(&mut self, mode: u16, on: bool) {
        match mode {
            1 => self.cursor_keys = on,
            5 => self.reverse_video = on,
            6 => self.origin = on,
            7 => self.autowrap = on,
            25 => self.cursor_visible = on,
            66 => self.keypad = on,
            2004 => self.bracketed_paste = on,
            2026 => self.synchronized = on,
            9 | 1000 | 1002 | 1003 | 1005 | 1006 | 1015 => self.mouse.set(mode, on),
            _ => {}
        }
    }

    pub fn set_ansi(&mut self, mode: u16, on: bool) {
        if mode == 4 {
            self.insert = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_xterm() {
        let modes = Modes::default();
        assert!(modes.autowrap);
        assert!(modes.cursor_visible);
        assert!(!modes.origin);
        assert!(!modes.mouse.enabled());
    }

    #[test]
    fn mouse_modes_track_separately() {
        let mut modes = Modes::default();
        modes.set_private(1000, true);
        modes.set_private(1006, true);
        assert!(modes.mouse.enabled());
        assert!(modes.mouse.sgr);
        modes.set_private(1000, false);
        assert!(!modes.mouse.enabled());
        assert!(modes.mouse.sgr);
    }
}
