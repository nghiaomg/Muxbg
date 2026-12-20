#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs {
    stops: Vec<bool>,
}

impl Tabs {
    pub fn new(cols: u16) -> Self {
        let mut stops = vec![false; cols as usize];
        for index in (0..stops.len()).step_by(8) {
            stops[index] = true;
        }
        Self { stops }
    }

    pub fn resize(&mut self, cols: u16) {
        let old = self.stops.len();
        self.stops.resize(cols as usize, false);
        for index in old..self.stops.len() {
            if index % 8 == 0 {
                self.stops[index] = true;
            }
        }
    }

    pub fn next(&self, col: u16) -> u16 {
        let limit = self.stops.len().saturating_sub(1);
        ((col as usize + 1)..self.stops.len())
            .find(|index| self.stops[*index])
            .map(|index| index as u16)
            .unwrap_or(limit as u16)
    }

    pub fn prev(&self, col: u16) -> u16 {
        (0..col as usize)
            .rev()
            .find(|index| self.stops[*index])
            .map(|index| index as u16)
            .unwrap_or(0)
    }

    pub fn set(&mut self, col: u16) {
        if let Some(stop) = self.stops.get_mut(col as usize) {
            *stop = true;
        }
    }

    pub fn clear(&mut self, col: u16) {
        if let Some(stop) = self.stops.get_mut(col as usize) {
            *stop = false;
        }
    }

    pub fn clear_all(&mut self) {
        self.stops.iter_mut().for_each(|stop| *stop = false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_stops_every_eight() {
        let tabs = Tabs::new(80);
        assert_eq!(tabs.next(0), 8);
        assert_eq!(tabs.next(7), 8);
        assert_eq!(tabs.next(8), 16);
        assert_eq!(tabs.prev(17), 16);
    }

    #[test]
    fn custom_stops_override() {
        let mut tabs = Tabs::new(20);
        tabs.clear_all();
        tabs.set(3);
        tabs.set(11);
        assert_eq!(tabs.next(0), 3);
        assert_eq!(tabs.next(3), 11);
        assert_eq!(tabs.prev(11), 3);
    }

    #[test]
    fn next_past_last_stop_clamps_to_last_column() {
        let tabs = Tabs::new(10);
        assert_eq!(tabs.next(8), 9);
    }
}
