//! `GET /events`: tells open pages when something happens on the Pi, as server-sent events,
//! which a browser's `EventSource` reads. So far there's one: `booted`, when the kernel has
//! started afresh, which `Watcher` spots in its output, so the page's panel can go back to
//! its defaults.

use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use protocol::{Message, Received};

pub const BOOTED: &str = "booted";
/// A comment this often keeps the connection busy, so one whose page has gone is noticed.
const KEEPALIVE: Duration = Duration::from_secs(15);

/// Whoever's listening for events.
#[derive(Default)]
pub struct Events {
    subscribers: Mutex<Vec<Sender<&'static str>>>,
}

impl Events {
    pub fn subscribe(&self) -> Receiver<&'static str> {
        let (sender, receiver) = mpsc::channel();
        self.subscribers.lock().unwrap().push(sender);
        receiver
    }

    /// Tells every subscriber, and forgets those that have gone.
    pub fn publish(&self, event: &'static str) {
        self.subscribers.lock().unwrap().retain(|subscriber| subscriber.send(event).is_ok());
    }
}

/// Spots the kernel's packets in its output, which is mostly console text, and publishes
/// the ones pages care about.
pub struct Watcher {
    packets: protocol::Receiver,
    events: Arc<Events>,
}

impl Watcher {
    pub fn new(events: Arc<Events>) -> Self {
        Self { packets: protocol::Receiver::new(), events }
    }

    pub fn watch(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if self.packets.push(byte) == Received::Message(Message::Booted) {
                self.events.publish(BOOTED);
            }
        }
    }
}

pub fn stream_head() -> &'static str {
    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
}

/// Writes each event from now on, until the page goes away.
pub fn write_stream(events: &Events, output: &mut impl Write) -> io::Result<()> {
    write_stream_with_keepalive(events, output, KEEPALIVE)
}

fn write_stream_with_keepalive(events: &Events, output: &mut impl Write, keepalive: Duration) -> io::Result<()> {
    let receiver = events.subscribe();
    loop {
        match receiver.recv_timeout(keepalive) {
            Ok(event) => write!(output, "event: {event}\ndata:\n\n")?,
            Err(RecvTimeoutError::Timeout) => output.write_all(b": still here\n\n")?,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        output.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::MAX_PACKET_BYTES;

    fn booted_packet() -> Vec<u8> {
        let mut packet = [0; MAX_PACKET_BYTES];
        let length = Message::Booted.encode(&mut packet);
        packet[..length].to_vec()
    }

    #[test]
    fn a_booted_packet_amid_text_is_published() {
        let events = Arc::new(Events::default());
        let heard = events.subscribe();
        let mut watcher = Watcher::new(events.clone());
        let mut output = b"Ready 245 ms after the kernel started.\r\n".to_vec();
        output.extend(booted_packet());
        output.extend(b"more text");
        // Split anywhere, as the port's reads are.
        let (first, second) = output.split_at(output.len() - 12);
        watcher.watch(first);
        watcher.watch(second);
        assert_eq!(heard.try_recv(), Ok(BOOTED));
        assert!(heard.try_recv().is_err(), "once");
    }

    #[test]
    fn the_word_alone_is_only_text() {
        let events = Arc::new(Events::default());
        let heard = events.subscribe();
        Watcher::new(events.clone()).watch(b"booted\r\nKitsune OS\r\n");
        assert!(heard.try_recv().is_err());
    }

    #[test]
    fn a_subscriber_that_went_away_is_forgotten() {
        let events = Events::default();
        drop(events.subscribe());
        let kept = events.subscribe();
        events.publish(BOOTED);
        assert_eq!(events.subscribers.lock().unwrap().len(), 1);
        assert_eq!(kept.try_recv(), Ok(BOOTED));
    }

    /// Collects what the stream writes, from another thread.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_stream_writes_events_and_keeps_the_connection_busy() {
        let events = Arc::new(Events::default());
        let written = Shared::default();
        let (stream_events, mut output) = (events.clone(), written.clone());
        std::thread::spawn(move || write_stream_with_keepalive(&stream_events, &mut output, Duration::from_millis(50)));
        while events.subscribers.lock().unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        events.publish(BOOTED);
        std::thread::sleep(Duration::from_millis(120));
        let text = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
        assert!(text.starts_with("event: booted\ndata:\n\n"), "{text:?}");
        assert!(text.contains(": still here\n\n"), "{text:?}");
    }
}
