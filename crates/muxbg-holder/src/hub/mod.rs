use std::sync::mpsc::SyncSender;
use std::sync::{Mutex, MutexGuard};

use muxbg_proto::holder::HolderToServer;

use crate::ring::Ring;
pub use crate::subscribers::SubscriberId;
use crate::subscribers::Subscribers;

pub struct Hub {
    ring: Mutex<Ring>,
    subscribers: Mutex<Subscribers>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Hub {
    pub fn new(capacity: usize) -> Self {
        Self {
            ring: Mutex::new(Ring::new(capacity)),
            subscribers: Mutex::new(Subscribers::default()),
        }
    }

    pub fn publish(&self, data: &[u8]) {
        let mut ring = locked(&self.ring);
        let seq = ring.total();
        ring.push(data);
        let mut subscribers = locked(&self.subscribers);
        let dropped = subscribers.broadcast(seq, data);
        if dropped > 0 {
            tracing::warn!(dropped, "dropped slow subscribers");
        }
    }

    pub fn subscribe(&self, from: Option<u64>, sender: SyncSender<HolderToServer>) -> SubscriberId {
        let ring = locked(&self.ring);
        let replay = ring.replay(from.unwrap_or(0));
        if !replay.is_empty() {
            let seq = replay[0].0;
            let mut data = Vec::new();
            for (_, chunk) in replay {
                data.extend(chunk);
            }
            let _ = sender.try_send(HolderToServer::Output { seq, data });
        }
        let _ = sender.try_send(HolderToServer::Replay {
            next_seq: ring.total(),
        });
        let mut subscribers = locked(&self.subscribers);
        subscribers.add(sender)
    }

    pub fn unsubscribe(&self, id: SubscriberId) {
        locked(&self.subscribers).remove(id);
    }

    pub fn notify_exited(&self, code: Option<i32>) {
        locked(&self.subscribers).notify_exited(code);
    }

    #[cfg(test)]
    pub fn subscriber_count(&self) -> usize {
        locked(&self.subscribers).len()
    }

    #[cfg(test)]
    pub fn total(&self) -> u64 {
        locked(&self.ring).total()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn replays_history_then_streams_live() {
        let hub = Hub::new(1024);
        hub.publish(b"hello");
        let (sender, receiver) = sync_channel(16);
        hub.subscribe(None, sender);
        match receiver.try_recv().unwrap() {
            HolderToServer::Output { seq, data } => {
                assert_eq!(seq, 0);
                assert_eq!(data, b"hello");
            }
            other => panic!("unexpected message: {other:?}"),
        }
        assert_eq!(
            receiver.try_recv().unwrap(),
            HolderToServer::Replay { next_seq: 5 }
        );
        hub.publish(b" world");
        match receiver.try_recv().unwrap() {
            HolderToServer::Output { seq, data } => {
                assert_eq!(seq, 5);
                assert_eq!(data, b" world");
            }
            other => panic!("unexpected message: {other:?}"),
        }
    }

    #[test]
    fn subscribe_from_offset_replays_partial() {
        let hub = Hub::new(1024);
        hub.publish(b"abcdef");
        let (sender, receiver) = sync_channel(16);
        hub.subscribe(Some(4), sender);
        match receiver.try_recv().unwrap() {
            HolderToServer::Output { seq, data } => {
                assert_eq!(seq, 4);
                assert_eq!(data, b"ef");
            }
            other => panic!("unexpected message: {other:?}"),
        }
    }

    #[test]
    fn unsubscribe_removes_subscriber() {
        let hub = Hub::new(1024);
        let (sender, _receiver) = sync_channel(16);
        let id = hub.subscribe(None, sender);
        assert_eq!(hub.subscriber_count(), 1);
        hub.unsubscribe(id);
        assert_eq!(hub.subscriber_count(), 0);
    }

    #[test]
    fn exited_is_broadcast() {
        let hub = Hub::new(1024);
        let (sender, receiver) = sync_channel(16);
        hub.subscribe(None, sender);
        assert_eq!(
            receiver.try_recv().unwrap(),
            HolderToServer::Replay { next_seq: 0 }
        );
        hub.notify_exited(Some(1));
        match receiver.try_recv().unwrap() {
            HolderToServer::Exited { code } => assert_eq!(code, Some(1)),
            other => panic!("unexpected message: {other:?}"),
        }
        assert_eq!(hub.subscriber_count(), 0);
    }

    #[test]
    fn total_tracks_bytes() {
        let hub = Hub::new(2);
        hub.publish(b"abcd");
        assert_eq!(hub.total(), 4);
    }
}
