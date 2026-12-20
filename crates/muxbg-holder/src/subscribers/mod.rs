use std::sync::mpsc::SyncSender;

use muxbg_proto::holder::HolderToServer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SubscriberId(u64);

#[derive(Debug)]
struct Entry {
    id: SubscriberId,
    sender: SyncSender<HolderToServer>,
}

#[derive(Debug, Default)]
pub struct Subscribers {
    next: u64,
    entries: Vec<Entry>,
}

impl Subscribers {
    pub fn add(&mut self, sender: SyncSender<HolderToServer>) -> SubscriberId {
        let id = SubscriberId(self.next);
        self.next += 1;
        self.entries.push(Entry { id, sender });
        id
    }

    pub fn remove(&mut self, id: SubscriberId) {
        self.entries.retain(|entry| entry.id != id);
    }

    pub fn broadcast(&mut self, seq: u64, data: &[u8]) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| {
            entry
                .sender
                .try_send(HolderToServer::Output {
                    seq,
                    data: data.to_vec(),
                })
                .is_ok()
        });
        before - self.entries.len()
    }

    pub fn notify_exited(&mut self, code: Option<i32>) {
        for entry in &self.entries {
            let _ = entry.sender.try_send(HolderToServer::Exited { code });
        }
        self.entries.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn broadcast_reaches_subscriber() {
        let mut subscribers = Subscribers::default();
        let (sender, receiver) = sync_channel(4);
        subscribers.add(sender);
        assert_eq!(subscribers.broadcast(10, b"hi"), 0);
        match receiver.try_recv().unwrap() {
            HolderToServer::Output { seq, data } => {
                assert_eq!(seq, 10);
                assert_eq!(data, b"hi");
            }
            other => panic!("unexpected message: {other:?}"),
        }
    }

    #[test]
    fn full_channel_drops_subscriber() {
        let mut subscribers = Subscribers::default();
        let (sender, _receiver) = sync_channel(1);
        subscribers.add(sender);
        subscribers.broadcast(0, b"a");
        assert_eq!(subscribers.broadcast(1, b"b"), 1);
        assert_eq!(subscribers.len(), 0);
    }

    #[test]
    fn remove_drops_subscriber() {
        let mut subscribers = Subscribers::default();
        let (sender, _receiver) = sync_channel(4);
        let id = subscribers.add(sender);
        subscribers.remove(id);
        assert_eq!(subscribers.len(), 0);
    }

    #[test]
    fn exited_notifies_and_clears() {
        let mut subscribers = Subscribers::default();
        let (sender, receiver) = sync_channel(4);
        subscribers.add(sender);
        subscribers.notify_exited(Some(3));
        assert_eq!(subscribers.len(), 0);
        match receiver.try_recv().unwrap() {
            HolderToServer::Exited { code } => assert_eq!(code, Some(3)),
            other => panic!("unexpected message: {other:?}"),
        }
    }
}
