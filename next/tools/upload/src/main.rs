//! Sends a file to the card in the Pi, in two steps: into its RAM, then, once its CRC-32
//! checks out there, from RAM to the card.
//!
//! The first step goes straight over the network if the Pi answers there, as `network.rs`
//! describes, and otherwise over serial, through `cargo server`, where each chunk waits for
//! the kernel's reply and gets resent if none comes. The second is always a message
//! through the server.
mod memory;
mod network;

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use protocol::{crc32, FileName, Message, Target, UploadStatus, CHUNK_BYTES, FILE_NAME_BYTES};
use upload::boot;
use upload::server::{encode, exchange, post, Viewer, MAX_RETRIES};

const DEFAULT_FILE: &str = "target/kernel-only.img";
/// The image region `scripts/build-image` writes.
const DEFAULT_IMAGES: &str = "target/assets.bin";
const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
/// Writing and reading back 512 KB takes about 4 seconds.
const COMMIT_TIMEOUT: Duration = Duration::from_secs(30);

const USAGE: &str = "\
Usage: cargo upload scratch [FILE] [--corrupt-every N] [--drop-every N] [--wrong-crc]
       cargo upload trial [FILE]
       cargo upload kernel [FILE] --really-replace-the-boot-kernel
       cargo upload reboot [--trial] [--wait]
       cargo upload images [FILE] [--keep]
       cargo upload file FILE [NAME] [--replace]
       Add --from-memory to say the file is already in the Pi's upload memory, so that only
       its checks are sent. `cargo pi --install` does this. Add --serial to send it over
       serial even if the Pi answers on the network.

Sends FILE, by default target/kernel-only.img, to the card in the Pi: update-test.bin for
`scratch`, kitsune-try.img for `trial`, or kitsune-next.img, which the Pi boots from, for
`kernel`. A kernel that passes its checksum might still not boot, and then recovering needs
the card in a PC, so try it first: `reboot --trial` boots kitsune-try.img once, and any later
reboot goes back to kitsune-next.img. With --wait, `reboot` returns once the new kernel is up
and has an address, as its serial output shows, or fails after 30 seconds saying what it saw.

`images` sends FILE, by default target/assets.bin from `scripts/build-image`, over the
network into the Pi's RAM, which then uses it in place of the card's images, until the next
boot, and redraws. It needs the Pi to answer on the network. With --keep, the Pi then also
writes them to the card's image area, so later boots use them too.

`file` saves FILE in TaigaFS on the card, over the network, as NAME, by default its own. It
never replaces one that's there, unless given --replace; the new one is written in full
before the old one goes. A file the kernel reads once, such as `words`, then needs a reboot.

The other options are for testing: damage or leave out every Nth chunk, or send the wrong CRC.";

#[derive(Debug, Default, PartialEq, Eq)]
struct Faults {
    corrupt_every: Option<usize>,
    drop_every: Option<usize>,
    wrong_crc: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    target: Target,
    file: String,
    faults: Faults,
    from_memory: bool,
    serial: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Upload(Options),
    Reboot { trial: bool, wait: bool },
    Images { file: String, keep: bool },
    File { file: String, name: FileName, replace: bool },
}

fn parse_options(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter();
    let target = match arguments.next().as_deref() {
        Some("scratch") => Target::Scratch,
        Some("kernel") => Target::Kernel,
        Some("trial") => Target::Trial,
        Some("images") => {
            let (mut file, mut keep) = (None, false);
            for argument in arguments {
                match argument.as_str() {
                    "--keep" => keep = true,
                    option if option.starts_with('-') => return Err(format!("unknown option {option}")),
                    _ if file.is_none() => file = Some(argument),
                    _ => return Err(format!("unexpected {argument}")),
                }
            }
            return Ok(Command::Images { file: file.unwrap_or_else(|| DEFAULT_IMAGES.to_string()), keep });
        }
        Some("file") => {
            let (mut given, mut replace) = (Vec::new(), false);
            for argument in arguments {
                match argument.as_str() {
                    "--replace" => replace = true,
                    option if option.starts_with('-') => return Err(format!("unknown option {option}")),
                    _ => given.push(argument),
                }
            }
            let mut given = given.into_iter();
            let file = given.next().ok_or("file needs a file to send")?;
            let own_name = || Path::new(&file).file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
            let name = given.next().unwrap_or_else(own_name);
            if let Some(other) = given.next() {
                return Err(format!("unexpected {other}"));
            }
            let name = FileName::new(name.as_bytes()).ok_or(format!("a file can't be called {name:?}: that takes 1 to {FILE_NAME_BYTES} ASCII characters, with no spaces"))?;
            return Ok(Command::File { file, name, replace });
        }
        Some("reboot") => {
            let (mut trial, mut wait) = (false, false);
            for argument in arguments {
                match argument.as_str() {
                    "--trial" if !trial => trial = true,
                    "--wait" if !wait => wait = true,
                    other => return Err(format!("unexpected {other}")),
                }
            }
            return Ok(Command::Reboot { trial, wait });
        }
        Some(other) => return Err(format!("unknown target {other}")),
        None => return Err("no target given".to_string()),
    };
    let mut file = None;
    let mut faults = Faults::default();
    let mut confirmed = false;
    let mut from_memory = false;
    let mut serial = false;
    while let Some(argument) = arguments.next() {
        let mut every = || arguments.next().and_then(|value| value.parse().ok()).filter(|every| *every > 0).ok_or(format!("{argument} needs a number"));
        match argument.as_str() {
            "--corrupt-every" => faults.corrupt_every = Some(every()?),
            "--drop-every" => faults.drop_every = Some(every()?),
            "--wrong-crc" => faults.wrong_crc = true,
            "--from-memory" => from_memory = true,
            "--serial" => serial = true,
            "--really-replace-the-boot-kernel" => confirmed = true,
            option if option.starts_with('-') => return Err(format!("unknown option {option}")),
            _ if file.is_none() => file = Some(argument),
            _ => return Err(format!("unexpected {argument}")),
        }
    }
    if target == Target::Kernel && !confirmed {
        return Err("replacing the boot kernel needs --really-replace-the-boot-kernel".to_string());
    }
    if target != Target::Scratch && faults != Faults::default() {
        return Err("test faults are only for the scratch file".to_string());
    }
    if from_memory && (faults.corrupt_every.is_some() || faults.drop_every.is_some()) {
        return Err("nothing's sent to damage with --from-memory".to_string());
    }
    let file = file.unwrap_or_else(|| DEFAULT_FILE.to_string());
    Ok(Command::Upload(Options { target, file, faults, from_memory, serial }))
}

fn chunk_at(contents: &[u8], offset: u32) -> Message {
    let start = offset as usize;
    let end = (start + CHUNK_BYTES).min(contents.len());
    let mut data = [0; CHUNK_BYTES];
    data[..end - start].copy_from_slice(&contents[start..end]);
    Message::UploadChunk { offset, length: (end - start) as u8, data }
}

fn upload(options: &Options) -> Result<(), String> {
    let contents = fs::read(&options.file).map_err(|error| format!("{}: {error}", options.file))?;
    let mut viewer = Viewer::connect()?;
    let started = Instant::now();
    let checksum = crc32(&contents) ^ u32::from(options.faults.wrong_crc);

    let size = u32::try_from(contents.len()).map_err(|_| "that's too big")?;
    let install = encode(Message::InstallFromMemory { target: options.target, size, crc32: checksum });
    // The faults test the serial path, so they keep to it.
    if !options.from_memory && !options.serial && options.faults == Faults::default() {
        match network::send(&contents, checksum) {
            Ok(sent) => {
                let rate = f64::from(size) / f64::from(sent.seconds) / f64::from(1 << 20);
                println!("upload: sent {size} bytes in {:.3} s over the network to {}, {rate:.1} MiB/s, with {} resends", sent.seconds, sent.pi, sent.resends);
                let (_, status) = exchange(&mut viewer, &install, COMMIT_TIMEOUT)?;
                return report_finish(status, started);
            }
            Err(network::Error::NoAnswer) => println!("upload: the Pi didn't answer on the network, so sending over serial"),
            Err(network::Error::Failed(message)) => return Err(message),
        }
    }
    if options.from_memory {
        let (_, status) = exchange(&mut viewer, &install, COMMIT_TIMEOUT)?;
        return report_finish(status, started);
    }
    let start = encode(Message::UploadStart { target: options.target, size, crc32: checksum });
    let (_, status) = exchange(&mut viewer, &start, REPLY_TIMEOUT)?;
    if status != UploadStatus::Receiving {
        return Err(format!("the kernel refused it: {status:?}"));
    }

    let mut offset = 0;
    let mut chunks_sent = 0;
    let mut resends = 0;
    while offset < size {
        let mut misses = 0;
        loop {
            chunks_sent += 1;
            let mut packet = encode(chunk_at(&contents, offset));
            let dropped = options.faults.drop_every.is_some_and(|every| chunks_sent % every == 0);
            if options.faults.corrupt_every.is_some_and(|every| chunks_sent % every == 0) {
                // A byte in the middle, as if damaged on the wire, keeping it free of zeros.
                let middle = packet.len() / 2;
                packet[middle] = packet[middle].wrapping_add(1).max(1);
            }
            if !dropped {
                post(&packet)?;
            }
            match viewer.wait_for_reply(REPLY_TIMEOUT)? {
                Some((_, UploadStatus::Refused)) => return Err("the kernel stopped the upload".to_string()),
                Some((next, _)) if next != offset => {
                    offset = next;
                    break;
                }
                _ => {
                    resends += 1;
                    misses += 1;
                    if misses == MAX_RETRIES {
                        return Err(format!("stuck at byte {offset}"));
                    }
                }
            }
        }
    }
    println!("upload: sent {size} bytes in {:.3} s, with {resends} resends", started.elapsed().as_secs_f32());

    let (_, status) = exchange(&mut viewer, &encode(Message::UploadCommit), COMMIT_TIMEOUT)?;
    report_finish(status, started)
}

fn report_finish(status: UploadStatus, started: Instant) -> Result<(), String> {
    match status {
        UploadStatus::Done => {
            println!("upload: on the card and read back correctly, {:.1} s in all", started.elapsed().as_secs_f32());
            Ok(())
        }
        UploadStatus::BadChecksum => Err("the checksum didn't match, so the card wasn't touched".to_string()),
        other => Err(format!("failed: {other:?}")),
    }
}

fn main() -> ExitCode {
    let command = match parse_options(env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("upload: {message}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let result = match command {
        Command::Upload(options) => upload(&options),
        Command::Reboot { trial, wait: false } => post(&encode(Message::Reboot { trial })),
        Command::Reboot { trial, wait: true } => boot::reboot_and_wait(trial),
        Command::Images { file, keep } => memory::send_images(&file, keep),
        Command::File { file, name, replace } => memory::send_file(&file, name, replace),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("upload: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Options, String> {
        match parse_command(arguments)? {
            Command::Upload(options) => Ok(options),
            other => panic!("expected an upload, got {other:?}"),
        }
    }

    fn parse_command(arguments: &[&str]) -> Result<Command, String> {
        parse_options(arguments.iter().map(ToString::to_string))
    }

    #[test]
    fn images_default_to_the_built_region_and_take_nothing_else() {
        assert_eq!(parse_command(&["images"]), Ok(Command::Images { file: DEFAULT_IMAGES.to_string(), keep: false }));
        assert_eq!(parse_command(&["images", "x.bin"]), Ok(Command::Images { file: "x.bin".to_string(), keep: false }));
        assert_eq!(parse_command(&["images", "--keep", "x.bin"]), Ok(Command::Images { file: "x.bin".to_string(), keep: true }));
        assert!(parse_command(&["images", "--serial"]).is_err());
        assert!(parse_command(&["images", "x.bin", "y.bin"]).is_err());
    }

    #[test]
    fn a_file_keeps_its_own_name_unless_given_another() {
        let file = |name: &[u8], replace| Ok(Command::File { file: "some/a.prg".to_string(), name: FileName::new(name).unwrap(), replace });
        assert_eq!(parse_command(&["file", "some/a.prg"]), file(b"a.prg", false));
        assert_eq!(parse_command(&["file", "some/a.prg", "b.prg"]), file(b"b.prg", false));
        assert_eq!(parse_command(&["file", "some/a.prg", "--replace"]), file(b"a.prg", true));
        assert_eq!(parse_command(&["file", "some/a.prg", "b.prg", "--replace"]), file(b"b.prg", true));
        for arguments in [&["file"][..], &["file", "a", "b", "c"], &["file", "a", "has spaces"], &["file", "some/.."], &["file", "a", "--keep"]] {
            assert!(parse_command(arguments).is_err(), "{arguments:?}");
        }
    }

    #[test]
    fn serial_can_be_chosen_and_the_network_is_tried_by_default() {
        assert!(!parse(&["scratch"]).unwrap().serial);
        assert!(parse(&["scratch", "--serial"]).unwrap().serial);
    }

    #[test]
    fn a_trial_needs_no_long_flag_but_takes_no_faults() {
        assert_eq!(parse(&["trial"]).unwrap().target, Target::Trial);
        assert!(parse(&["trial", "--wrong-crc"]).is_err());
    }

    #[test]
    fn from_memory_can_check_the_crc_but_has_no_chunks_to_damage() {
        assert!(parse(&["scratch", "--from-memory", "--wrong-crc"]).unwrap().from_memory);
        assert!(parse(&["scratch", "--from-memory", "--drop-every", "3"]).is_err());
        assert!(parse(&["kernel", "--from-memory"]).is_err());
        assert!(parse(&["kernel", "--from-memory", "--really-replace-the-boot-kernel"]).unwrap().from_memory);
    }

    #[test]
    fn reboots_are_understood() {
        assert_eq!(parse_command(&["reboot"]), Ok(Command::Reboot { trial: false, wait: false }));
        assert_eq!(parse_command(&["reboot", "--trial"]), Ok(Command::Reboot { trial: true, wait: false }));
        assert_eq!(parse_command(&["reboot", "--wait"]), Ok(Command::Reboot { trial: false, wait: true }));
        assert_eq!(parse_command(&["reboot", "--wait", "--trial"]), Ok(Command::Reboot { trial: true, wait: true }));
        assert!(parse_command(&["reboot", "--wait", "--wait"]).is_err());
        assert!(parse_command(&["reboot", "--nope"]).is_err());
        assert!(parse_command(&["reboot", "--trial", "x"]).is_err());
    }

    #[test]
    fn the_boot_kernel_needs_the_long_flag() {
        assert!(parse(&["kernel"]).is_err());
        assert!(parse(&["kernel", "file"]).is_err());
        let options = parse(&["kernel", "--really-replace-the-boot-kernel"]).unwrap();
        assert_eq!(options.target, Target::Kernel);
    }

    #[test]
    fn test_faults_are_refused_on_the_boot_kernel() {
        assert!(parse(&["kernel", "--really-replace-the-boot-kernel", "--wrong-crc"]).is_err());
        assert!(parse(&["kernel", "--really-replace-the-boot-kernel", "--drop-every", "3"]).is_err());
    }

    #[test]
    fn scratch_takes_a_file_and_faults() {
        let options = parse(&["scratch", "a.bin", "--drop-every", "3", "--wrong-crc"]).unwrap();
        assert_eq!(options.file, "a.bin");
        assert_eq!(options.faults, Faults { corrupt_every: None, drop_every: Some(3), wrong_crc: true });
        assert_eq!(parse(&["scratch"]).unwrap().file, DEFAULT_FILE);
    }

    #[test]
    fn bad_arguments_are_refused() {
        for arguments in [&[][..], &["other"], &["scratch", "--nope"], &["scratch", "a", "b"], &["scratch", "--drop-every"], &["scratch", "--drop-every", "0"]] {
            assert!(parse(arguments).is_err(), "{arguments:?}");
        }
    }

    #[test]
    fn chunks_cover_the_file_exactly() {
        let contents = vec![9; CHUNK_BYTES + 5];
        let Message::UploadChunk { length, .. } = chunk_at(&contents, 0) else { panic!() };
        assert_eq!(usize::from(length), CHUNK_BYTES);
        let Message::UploadChunk { offset, length, .. } = chunk_at(&contents, CHUNK_BYTES as u32) else { panic!() };
        assert_eq!((offset as usize, length), (CHUNK_BYTES, 5));
    }
}
