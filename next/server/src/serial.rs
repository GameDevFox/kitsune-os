//! The serial output's viewers: a TCP connection on the viewer port, or a page reading
//! `GET /serial`. Both get the hub's header and history, then each new byte.
//!
//! A page's bytes go through a bounded channel to its own thread, rather than being
//! written from the hub, as an HTTP response can't be given a write timeout: a page that
//! stops reading fills its channel and is dropped, so it can't hold up the serial port.

use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::SharedHub;

/// Writes a page can fall behind by before it's dropped. The history is one of them.
const PAGE_BACKLOG_WRITES: usize = 1024;

pub enum Viewer {
    Socket(TcpStream),
    Page(SyncSender<Vec<u8>>),
}

impl Write for Viewer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Viewer::Socket(socket) => socket.write(bytes),
            Viewer::Page(page) => match page.try_send(bytes.to_vec()) {
                Ok(()) => Ok(bytes.len()),
                Err(TrySendError::Full(_)) => Err(io::Error::other("the page fell behind")),
                Err(TrySendError::Disconnected(_)) => Err(io::Error::other("the page went away")),
            },
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Viewer::Socket(socket) => socket.flush(),
            Viewer::Page(_) => Ok(()),
        }
    }
}

/// A page's viewer, and where its bytes come out.
pub fn page_viewer() -> (Viewer, Receiver<Vec<u8>>) {
    let (sender, receiver) = mpsc::sync_channel(PAGE_BACKLOG_WRITES);
    (Viewer::Page(sender), receiver)
}

pub fn stream_head() -> String {
    "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n".to_string()
}

/// Copies what the page's viewer receives to the page, until either goes away.
pub fn write_stream(receiver: &Receiver<Vec<u8>>, output: &mut impl Write) -> io::Result<()> {
    while let Ok(bytes) = receiver.recv() {
        output.write_all(&bytes)?;
        output.flush()?;
    }
    Ok(())
}

/// Runs on its own thread, as a stream lasts as long as the page keeps reading.
pub fn serve(request: tiny_http::Request, hub: &SharedHub) {
    let (viewer, receiver) = page_viewer();
    if hub.lock().unwrap().add_viewer(viewer).is_err() {
        return;
    }
    let mut socket = request.into_writer();
    // A page closing ends the stream with an error, which is normal.
    let _ = socket.write_all(stream_head().as_bytes()).and_then(|()| write_stream(&receiver, &mut socket));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Hub;

    const CAPACITY: usize = 64;

    fn received(receiver: &Receiver<Vec<u8>>) -> String {
        String::from_utf8(receiver.try_iter().flatten().collect()).unwrap()
    }

    #[test]
    fn a_page_gets_the_history_then_new_bytes() {
        let mut hub = Hub::new(CAPACITY);
        hub.broadcast(b"old");
        let (viewer, receiver) = page_viewer();
        hub.add_viewer(viewer).unwrap();
        hub.broadcast(b"new");
        assert_eq!(received(&receiver), "kitsune-uart history=3\noldnew");
    }

    #[test]
    fn a_page_that_went_away_is_dropped() {
        let mut hub = Hub::new(CAPACITY);
        let (viewer, receiver) = page_viewer();
        hub.add_viewer(viewer).unwrap();
        drop(receiver);
        hub.broadcast(b"x");
        assert_eq!(hub.viewer_count(), 0);
    }

    #[test]
    fn a_page_that_stops_reading_is_dropped_rather_than_waited_for() {
        let mut hub = Hub::new(CAPACITY);
        let (viewer, receiver) = page_viewer();
        hub.add_viewer(viewer).unwrap();
        for _ in 0..PAGE_BACKLOG_WRITES {
            hub.broadcast(b"x");
        }
        assert_eq!(hub.viewer_count(), 0);
        drop(receiver);
    }

    #[test]
    fn a_page_still_reading_is_kept() {
        let mut hub = Hub::new(CAPACITY);
        let (viewer, receiver) = page_viewer();
        hub.add_viewer(viewer).unwrap();
        for _ in 0..PAGE_BACKLOG_WRITES * 2 {
            hub.broadcast(b"x");
            received(&receiver);
        }
        assert_eq!(hub.viewer_count(), 1);
    }
}
