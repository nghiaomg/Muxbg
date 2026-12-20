use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
struct Chunk {
    seq: u64,
    data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Ring {
    capacity: usize,
    total: u64,
    size: usize,
    chunks: VecDeque<Chunk>,
}

impl Ring {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            total: 0,
            size: 0,
            chunks: VecDeque::new(),
        }
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.size
    }

    #[cfg(test)]
    pub fn oldest(&self) -> u64 {
        self.chunks.front().map_or(self.total, |chunk| chunk.seq)
    }

    pub fn push(&mut self, data: &[u8]) {
        let start = self.total;
        self.total += data.len() as u64;
        if self.capacity == 0 || data.is_empty() {
            return;
        }
        let skip = data.len().saturating_sub(self.capacity);
        let kept = &data[skip..];
        let seq = start + skip as u64;
        while self.size + kept.len() > self.capacity {
            match self.chunks.pop_front() {
                Some(front) => self.size -= front.data.len(),
                None => break,
            }
        }
        self.size += kept.len();
        self.chunks.push_back(Chunk {
            seq,
            data: kept.to_vec(),
        });
    }

    pub fn replay(&self, from: u64) -> Vec<(u64, Vec<u8>)> {
        let mut out = Vec::new();
        for chunk in &self.chunks {
            let end = chunk.seq + chunk.data.len() as u64;
            if end <= from {
                continue;
            }
            let skip = from.saturating_sub(chunk.seq) as usize;
            out.push((chunk.seq + skip as u64, chunk.data[skip..].to_vec()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_total_even_when_empty() {
        let mut ring = Ring::new(4);
        ring.push(b"abc");
        assert_eq!(ring.total(), 3);
        assert_eq!(ring.size(), 3);
    }

    #[test]
    fn drops_oldest_when_over_capacity() {
        let mut ring = Ring::new(4);
        ring.push(b"abc");
        ring.push(b"def");
        assert_eq!(ring.size(), 3);
        assert_eq!(ring.oldest(), 3);
        assert_eq!(ring.total(), 6);
        assert_eq!(ring.replay(0), vec![(3, b"def".to_vec())]);
    }

    #[test]
    fn replay_from_middle_of_chunk() {
        let mut ring = Ring::new(100);
        ring.push(b"hello");
        ring.push(b"world");
        let replay = ring.replay(3);
        assert_eq!(replay.len(), 2);
        assert_eq!(replay[0], (3, b"lo".to_vec()));
        assert_eq!(replay[1], (5, b"world".to_vec()));
    }

    #[test]
    fn replay_after_eviction_starts_at_oldest() {
        let mut ring = Ring::new(4);
        ring.push(b"abcdef");
        let replay = ring.replay(0);
        assert_eq!(replay, vec![(2, b"cdef".to_vec())]);
    }

    #[test]
    fn replay_at_tail_is_empty() {
        let mut ring = Ring::new(10);
        ring.push(b"abc");
        assert!(ring.replay(3).is_empty());
        assert!(ring.replay(99).is_empty());
    }

    #[test]
    fn oversized_write_keeps_tail() {
        let mut ring = Ring::new(3);
        ring.push(b"abcdef");
        assert_eq!(ring.size(), 3);
        assert_eq!(ring.oldest(), 3);
        assert_eq!(ring.replay(0), vec![(3, b"def".to_vec())]);
    }

    #[test]
    fn zero_capacity_stores_nothing() {
        let mut ring = Ring::new(0);
        ring.push(b"abc");
        assert_eq!(ring.size(), 0);
        assert_eq!(ring.total(), 3);
        assert!(ring.replay(0).is_empty());
    }
}
