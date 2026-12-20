use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Saver {
    delay: Duration,
    dirty: bool,
    last_change: Instant,
}

impl Saver {
    pub fn new(delay: Duration) -> Self {
        Self {
            delay,
            dirty: false,
            last_change: Instant::now(),
        }
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.last_change = Instant::now();
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn due(&self) -> bool {
        self.dirty && self.last_change.elapsed() >= self.delay
    }

    pub fn take_due(&mut self) -> bool {
        if self.due() {
            self.dirty = false;
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.dirty = false;
    }

    pub fn delay(&self) -> Duration {
        self.delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_clean() {
        let saver = Saver::new(Duration::from_millis(10));
        assert!(!saver.is_dirty());
        assert!(!saver.due());
    }

    #[test]
    fn becomes_due_after_delay() {
        let mut saver = Saver::new(Duration::from_millis(5));
        saver.touch();
        assert!(saver.is_dirty());
        std::thread::sleep(Duration::from_millis(10));
        assert!(saver.due());
        assert!(saver.take_due());
        assert!(!saver.is_dirty());
        assert!(!saver.take_due());
    }

    #[test]
    fn touch_resets_timer() {
        let mut saver = Saver::new(Duration::from_millis(50));
        saver.touch();
        std::thread::sleep(Duration::from_millis(30));
        saver.touch();
        assert!(!saver.due());
    }
}
