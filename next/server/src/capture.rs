//! Runs `ffmpeg` on the HDMI capture card for as long as the server runs, and starts it again
//! whenever it exits or stops giving frames. Opened while the card has no picture, it waits
//! forever without exiting: on 2026-12-08, after the Pi and its cables were unplugged
//! overnight, video only came back once it was killed by hand.

use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::video::{FrameSplitter, LatestFrame};

const READ_BUFFER_SIZE: usize = 64 * 1024;
const VIDEO_SIZE: &str = "1920x1080";
const FRAME_RATE: &str = "30";
const RESTART_DELAY: Duration = Duration::from_secs(2);
/// With no frame for this long, `ffmpeg` is stopped and started again. Opening the card and
/// its first frame take about a second.
const STALL_LIMIT: Duration = Duration::from_secs(5);

/// How one run of the capture went.
#[derive(Debug, PartialEq, Eq)]
struct Run {
    got_frames: bool,
    /// Whether it was stopped for going too long without a frame, rather than exiting.
    stalled: bool,
}

fn ffmpeg(device: &str) -> Command {
    let mut command = Command::new("ffmpeg");
    command
        .args(["-hide_banner", "-loglevel", "error", "-f", "v4l2", "-input_format", "mjpeg"])
        .args(["-video_size", VIDEO_SIZE, "-framerate", FRAME_RATE, "-i", device])
        .args(["-c", "copy", "-f", "mjpeg", "-"]);
    command
}

/// Kills `child` if `last_frame` gets older than `stall_limit`, until `done` says the run is
/// over. Returns whether it killed it.
fn watch_for_stall(child: &Mutex<Child>, last_frame: &Mutex<Instant>, stall_limit: Duration, done: &mpsc::Receiver<()>) -> bool {
    loop {
        let waited = last_frame.lock().unwrap().elapsed();
        if waited >= stall_limit {
            // It may have exited already, which is no matter.
            let _ = child.lock().unwrap().kill();
            return true;
        }
        match done.recv_timeout(stall_limit - waited) {
            Err(RecvTimeoutError::Timeout) => {}
            _ => return false,
        }
    }
}

/// Runs `command` once, publishing each JPEG frame it writes to its output, until it exits,
/// or goes `stall_limit` without a frame, when it's killed. Calls `first_frame` when the
/// first arrives.
fn capture_once(mut command: Command, frames: &LatestFrame, stall_limit: Duration, first_frame: impl FnOnce()) -> io::Result<Run> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut output = child.stdout.take().expect("its output was piped");
    let child = Arc::new(Mutex::new(child));
    let last_frame = Arc::new(Mutex::new(Instant::now()));
    let (finished, done) = mpsc::channel();
    let watcher = {
        let (child, last_frame) = (Arc::clone(&child), Arc::clone(&last_frame));
        std::thread::spawn(move || watch_for_stall(&child, &last_frame, stall_limit, &done))
    };

    let mut got_frames = false;
    let mut first_frame = Some(first_frame);
    let mut splitter = FrameSplitter::default();
    let mut buffer = vec![0; READ_BUFFER_SIZE];
    // Killing it closes its output, which ends this.
    while let Ok(count @ 1..) = output.read(&mut buffer) {
        for frame in splitter.push(&buffer[..count]) {
            *last_frame.lock().unwrap() = Instant::now();
            got_frames = true;
            frames.publish(frame);
            if let Some(first_frame) = first_frame.take() {
                first_frame();
            }
        }
    }
    let _ = finished.send(());
    let stalled = watcher.join().expect("the stall watch doesn't panic");
    let _ = child.lock().unwrap().wait();
    Ok(Run { got_frames, stalled })
}

/// Runs forever, restarting `ffmpeg` whenever it stops or stalls. Only logs a repeating
/// failure once, since retrying while the card is unplugged or has no picture is expected.
pub fn run_capture(device: &str, frames: &LatestFrame) {
    let mut announced_failure = false;
    loop {
        let first_frame = || println!("server: receiving video from {device}");
        match capture_once(ffmpeg(device), frames, STALL_LIMIT, first_frame) {
            Ok(Run { got_frames, stalled }) => {
                if got_frames {
                    announced_failure = false;
                }
                if !announced_failure {
                    let why = if stalled { format!("no frames for {} s", STALL_LIMIT.as_secs()) } else { "ffmpeg stopped".to_string() };
                    println!("server: no video from {device} ({why}); retrying");
                    announced_failure = true;
                }
            }
            Err(error) => {
                if !announced_failure {
                    println!("server: could not run ffmpeg: {error}");
                    announced_failure = true;
                }
            }
        }
        std::thread::sleep(RESTART_DELAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STALL: Duration = Duration::from_millis(300);
    /// Far longer than any test should take, so a capture that's never stopped shows as
    /// a slow test rather than a hung one.
    const HANG_SECONDS: &str = "30";
    const FRAME_GAP: Duration = Duration::from_millis(100);
    const MAX_AGE: Duration = Duration::from_secs(60);

    /// A capture standing in for `ffmpeg`. Each script ends by `exec`ing anything it waits
    /// on, as a killed shell would leave a child holding the output open.
    fn script(text: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", text]);
        command
    }

    /// A tiny JPEG-shaped frame, numbered by its one byte of content, in `printf`'s octal.
    fn frame(number: u8) -> String {
        format!("printf '\\377\\330\\{number:03o}\\377\\331'")
    }

    #[test]
    fn a_capture_that_never_gives_a_frame_is_stopped() {
        let frames = LatestFrame::default();
        let started = Instant::now();
        let run = capture_once(script(&format!("exec sleep {HANG_SECONDS}")), &frames, STALL, || {}).unwrap();
        assert_eq!(run, Run { got_frames: false, stalled: true });
        assert!(started.elapsed() < STALL * 10, "stopped after {:?}", started.elapsed());
    }

    #[test]
    fn frames_keep_it_running_until_they_stop() {
        let frames = LatestFrame::default();
        // Longer in all than the limit, so it lasts only if each frame resets it.
        let gap = FRAME_GAP.as_secs_f32();
        let text = format!("{}; sleep {gap}; {}; sleep {gap}; {}; sleep {gap}; {}; sleep {gap}; {}; exec sleep {HANG_SECONDS}", frame(1), frame(2), frame(3), frame(4), frame(5));
        let first_frame_seen = std::cell::Cell::new(false);
        let run = capture_once(script(&text), &frames, STALL, || first_frame_seen.set(true)).unwrap();
        assert_eq!(run, Run { got_frames: true, stalled: true });
        assert!(first_frame_seen.get());
        assert_eq!(*frames.current(MAX_AGE).unwrap(), [0xFF, 0xD8, 5, 0xFF, 0xD9]);
    }

    #[test]
    fn a_capture_that_exits_has_not_stalled() {
        let frames = LatestFrame::default();
        let run = capture_once(script(&frame(1)), &frames, STALL, || {}).unwrap();
        assert_eq!(run, Run { got_frames: true, stalled: false });
    }

    #[test]
    fn a_program_that_isnt_there_is_an_error() {
        let frames = LatestFrame::default();
        assert!(capture_once(Command::new("/nonexistent/ffmpeg"), &frames, STALL, || {}).is_err());
    }
}
