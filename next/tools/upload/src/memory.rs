//! What goes over the network into the Pi's RAM, and is then used or saved from there by a
//! message: images, and files for TaigaFS.

use std::fs;
use std::time::{Duration, Instant};

use protocol::{crc32, FileName, Message, NewFile, UploadStatus};
use upload::server::{encode, exchange, Viewer};

use crate::{network, COMMIT_TIMEOUT};

/// Checking and copying 6 MB, and redrawing, takes well under a second.
const IMAGES_TIMEOUT: Duration = Duration::from_secs(10);

/// Sends a file into the Pi's RAM over the network, returning its size and CRC-32.
fn send_to_memory(file: &str) -> Result<(u32, u32), String> {
    let contents = fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    let size = u32::try_from(contents.len()).map_err(|_| "that's too big")?;
    let checksum = crc32(&contents);
    let sent = match network::send(&contents, checksum) {
        Ok(sent) => sent,
        Err(network::Error::NoAnswer) => return Err("the Pi didn't answer on the network, which this needs".to_string()),
        Err(network::Error::Failed(message)) => return Err(message),
    };
    let rate = f64::from(size) / f64::from(sent.seconds) / f64::from(1 << 20);
    println!("upload: sent {size} bytes in {:.3} s to {}, {rate:.1} MiB/s, with {} resends", sent.seconds, sent.pi, sent.resends);
    Ok((size, checksum))
}

/// Sends a file into RAM, then has the kernel save it in TaigaFS, replacing one of that name
/// only if `replace`.
pub fn send_file(file: &str, name: FileName, replace: bool) -> Result<(), String> {
    let mut viewer = Viewer::connect()?;
    let (size, crc32) = send_to_memory(file)?;
    let shown = String::from_utf8_lossy(name.as_bytes()).into_owned();
    match exchange(&mut viewer, &encode(Message::SaveFile(NewFile { name, size, crc32, replace })), COMMIT_TIMEOUT)? {
        (_, UploadStatus::Done) => {
            println!("upload: {shown} is in TaigaFS and read back correctly");
            Ok(())
        }
        (_, UploadStatus::Refused) => Err(format!("the Pi refused it: there's already a {shown}, or it's too big")),
        (_, other) => Err(format!("saving it failed: {other:?}")),
    }
}

/// Sends a region of images into RAM over the network, then has the kernel use them, and
/// if `keep`, write them to the card too.
pub fn send_images(file: &str, keep: bool) -> Result<(), String> {
    let mut viewer = Viewer::connect()?;
    let (size, checksum) = send_to_memory(file)?;
    let (_, status) = exchange(&mut viewer, &encode(Message::UseImages { size, crc32: checksum }), IMAGES_TIMEOUT)?;
    match status {
        UploadStatus::Done if keep => println!("upload: the Pi is using them"),
        UploadStatus::Done => {
            println!("upload: the Pi is using them, until it next boots");
            return Ok(());
        }
        UploadStatus::Refused => return Err("the Pi refused them: not a table of images, or there's no screen".to_string()),
        other => return Err(format!("failed: {other:?}")),
    }
    let started = Instant::now();
    match exchange(&mut viewer, &encode(Message::SaveImages { size, crc32: checksum }), COMMIT_TIMEOUT)? {
        (_, UploadStatus::Done) => {
            println!("upload: and they're on the card and read back correctly, in {:.1} s", started.elapsed().as_secs_f32());
            Ok(())
        }
        (_, other) => Err(format!("writing them to the card failed: {other:?}")),
    }
}
