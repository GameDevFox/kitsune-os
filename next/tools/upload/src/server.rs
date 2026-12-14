//! Talking to the kernel through `cargo server`: messages go in by posting them to `/send`,
//! and replies come back in its output, read as a viewer does.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use protocol::{decode_packet, Message, UploadStatus, MAX_PACKET_BYTES};

const VIEWER_ADDRESS: &str = "127.0.0.1:8765";
const SEND_ADDRESS: &str = "127.0.0.1:8766";
pub const MAX_RETRIES: u32 = 8;
const READ_POLL: Duration = Duration::from_millis(20);
const BOUNDARY: u8 = 0;

/// Pulls packets out of the kernel's output, which is mostly console text. What's between
/// two zeros is a packet if its CRC is right, and text otherwise.
#[derive(Default)]
struct Packets {
    pending: Vec<u8>,
}

impl Packets {
    fn push(&mut self, byte: u8) -> Option<Message> {
        if byte != BOUNDARY {
            self.pending.push(byte);
            return None;
        }
        let message = decode_packet(&self.pending);
        self.pending.clear();
        message
    }
}

pub struct Viewer {
    stream: TcpStream,
    packets: Packets,
}

impl Viewer {
    /// Connects, and skips the history that the server starts with.
    pub fn connect() -> Result<Self, String> {
        let mut stream = TcpStream::connect(VIEWER_ADDRESS).map_err(|error| format!("can't reach cargo server: {error}"))?;
        let mut header = Vec::new();
        let mut byte = [0; 1];
        while byte != [b'\n'] {
            stream.read_exact(&mut byte).map_err(|error| error.to_string())?;
            header.push(byte[0]);
        }
        let text = String::from_utf8_lossy(&header);
        let mut left: usize = text.trim().rsplit('=').next().and_then(|value| value.parse().ok()).ok_or("the server's header is unexpected")?;
        let mut discard = [0; 4096];
        while left > 0 {
            let count = stream.read(&mut discard[..left.min(4096)]).map_err(|error| error.to_string())?;
            left -= count;
        }
        stream.set_read_timeout(Some(READ_POLL)).map_err(|error| error.to_string())?;
        Ok(Self { stream, packets: Packets::default() })
    }

    /// Reads whatever output has come, or none after a short wait.
    pub fn read(&mut self, bytes: &mut [u8]) -> Result<usize, String> {
        match self.stream.read(bytes) {
            Ok(0) => Err("the server closed the connection".to_string()),
            Ok(count) => Ok(count),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(0),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Waits for the kernel's next upload reply.
    pub fn wait_for_reply(&mut self, timeout: Duration) -> Result<Option<(u32, UploadStatus)>, String> {
        let deadline = Instant::now() + timeout;
        let mut bytes = [0; 4096];
        while Instant::now() < deadline {
            let count = match self.stream.read(&mut bytes) {
                Ok(0) => return Err("the server closed the connection".to_string()),
                Ok(count) => count,
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                Err(error) => return Err(error.to_string()),
            };
            for byte in &bytes[..count] {
                if let Some(Message::UploadReply { next_offset, status }) = self.packets.push(*byte) {
                    return Ok(Some((next_offset, status)));
                }
            }
        }
        Ok(None)
    }
}

pub fn post(body: &[u8]) -> Result<(), String> {
    let mut stream = TcpStream::connect(SEND_ADDRESS).map_err(|error| format!("can't reach cargo server: {error}"))?;
    let header = format!(
        "POST /send HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).and_then(|()| stream.write_all(body)).map_err(|error| error.to_string())?;
    let mut response = String::new();
    stream.read_to_string(&mut response).map_err(|error| error.to_string())?;
    if response.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err(format!("the server refused: {}", response.lines().next().unwrap_or("no reply")))
    }
}

pub fn encode(message: Message) -> Vec<u8> {
    let mut packet = [0; MAX_PACKET_BYTES];
    let length = message.encode(&mut packet);
    packet[..length].to_vec()
}

/// Sends a message until something answers it.
pub fn exchange(viewer: &mut Viewer, packet: &[u8], timeout: Duration) -> Result<(u32, UploadStatus), String> {
    for _ in 0..MAX_RETRIES {
        post(packet)?;
        if let Some(reply) = viewer.wait_for_reply(timeout)? {
            return Ok(reply);
        }
    }
    Err("no reply from the kernel. Is it running one that takes uploads?".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_are_picked_out_of_console_text() {
        let reply = Message::UploadReply { next_offset: 480, status: UploadStatus::Receiving };
        let mut bytes = b"Upload: some text\r\n".to_vec();
        bytes.extend(encode(reply));
        bytes.extend(b"more text");
        bytes.extend(encode(reply));
        let mut packets = Packets::default();
        let found: Vec<Message> = bytes.iter().filter_map(|byte| packets.push(*byte)).collect();
        assert_eq!(found, [reply, reply]);
    }
}
