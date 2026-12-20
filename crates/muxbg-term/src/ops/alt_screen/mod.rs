use crate::terminal::Terminal;

impl Terminal {
    pub(crate) fn set_alt_mode(&mut self, mode: u16, on: bool) {
        match mode {
            47 => {
                if on {
                    self.enter_alt_screen(false, false);
                } else {
                    self.leave_alt_screen(false, false);
                }
            }
            1047 => {
                if on {
                    self.enter_alt_screen(true, false);
                } else {
                    self.leave_alt_screen(true, false);
                }
            }
            1048 => {
                if on {
                    self.save_cursor();
                } else {
                    self.restore_cursor();
                }
            }
            1049 => {
                if on {
                    self.enter_alt_screen(true, true);
                } else {
                    self.leave_alt_screen(true, true);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn enter_alt_screen(&mut self, clear: bool, save: bool) {
        if self.alt_active {
            return;
        }
        if save {
            self.alt_return = Some(self.snapshot_cursor());
        }
        self.alt_active = true;
        if clear {
            self.alternate.clear();
        }
    }

    pub(crate) fn leave_alt_screen(&mut self, clear: bool, restore: bool) {
        if !self.alt_active {
            return;
        }
        self.alt_active = false;
        if clear {
            self.alternate.clear();
        }
        if restore {
            if let Some(saved) = self.alt_return.take() {
                self.apply_snapshot(saved);
            }
        }
    }
}
