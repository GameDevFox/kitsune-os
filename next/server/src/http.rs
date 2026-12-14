//! The HTTP server: the page, its video, sound and events, and the paths that send things to
//! the kernel, each handled by its own module.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use crate::audio::{self, RecentAudio};
use crate::video::{self, LatestFrame};
use crate::{command, events, input, page, send, serial, SharedHub, SharedWriter};

/// `/frame.jpg` refuses anything older, so a stopped capture can't pass for the
/// screen as it is now.
const FRAME_MAX_AGE: Duration = Duration::from_secs(2);

const STATUS_NOT_FOUND: u16 = 404;
const STATUS_UNAVAILABLE: u16 = 503;

fn header(field: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(field, value).expect("these headers are valid")
}

/// Runs on its own thread, as a stream lasts as long as the viewer keeps watching.
fn serve_video_stream(request: tiny_http::Request, frames: Arc<LatestFrame>) {
    let mut socket = request.into_writer();
    // A viewer closing its browser ends the stream with an error, which is normal.
    let _ = socket.write_all(video::stream_head().as_bytes()).and_then(|()| video::write_stream(&frames, &mut socket, FRAME_MAX_AGE));
}

/// Runs on its own thread, as a stream lasts as long as the listener keeps listening.
fn serve_audio_stream(request: tiny_http::Request, audio: Arc<RecentAudio>) {
    let mut socket = request.into_writer();
    // A listener going away ends the stream with an error, which is normal.
    let _ = socket.write_all(audio::stream_head().as_bytes()).and_then(|()| audio::write_stream(&audio, &mut socket));
}

fn serve_frame(request: tiny_http::Request, frames: &LatestFrame) -> std::io::Result<()> {
    match frames.current(FRAME_MAX_AGE) {
        Some(frame) => request.respond(
            tiny_http::Response::from_data(frame.as_slice())
                .with_header(header("Content-Type", "image/jpeg"))
                .with_header(header("Cache-Control", "no-store")),
        ),
        None => request.respond(
            tiny_http::Response::from_string("no current video frame\n").with_status_code(STATUS_UNAVAILABLE),
        ),
    }
}

pub fn serve_http(server: tiny_http::Server, writer: SharedWriter, hub: SharedHub, frames: Arc<LatestFrame>, audio: Arc<RecentAudio>, events: Arc<events::Events>) {
    for mut request in server.incoming_requests() {
        let method = request.method().to_string();
        let path = request.url().to_string();

        if method == "GET" {
            match path.as_str() {
                "/version" => {
                    let version = tiny_http::Response::from_string(page::version()).with_header(header("Cache-Control", "no-store"));
                    let _ = request.respond(version);
                    continue;
                }
                "/video" => {
                    let frames = Arc::clone(&frames);
                    std::thread::spawn(move || serve_video_stream(request, frames));
                    continue;
                }
                "/audio" => {
                    let audio = Arc::clone(&audio);
                    std::thread::spawn(move || serve_audio_stream(request, audio));
                    continue;
                }
                "/serial" => {
                    let hub = Arc::clone(&hub);
                    std::thread::spawn(move || serial::serve(request, &hub));
                    continue;
                }
                "/events" => {
                    let events = Arc::clone(&events);
                    std::thread::spawn(move || {
                        let mut socket = request.into_writer();
                        // A page going away ends the stream with an error, which is normal.
                        let _ = socket.write_all(events::stream_head().as_bytes()).and_then(|()| events::write_stream(&events, &mut socket));
                    });
                    continue;
                }
                "/frame.jpg" => {
                    let _ = serve_frame(request, &frames);
                    continue;
                }
                _ => {
                    if let Some((file, kind)) = page::file_for(&path) {
                        // The names stay the same from build to build, so nothing may be kept.
                        let response = match std::fs::read(&file) {
                            Ok(contents) => tiny_http::Response::from_data(contents)
                                .with_header(header("Content-Type", kind))
                                .with_header(header("Cache-Control", "no-store")),
                            Err(_) => tiny_http::Response::from_string(format!("not built: {}\n", file.display())).with_status_code(STATUS_NOT_FOUND),
                        };
                        let _ = request.respond(response);
                        continue;
                    }
                }
            }
        }

        if let Some(status) = input::handle(&method, &path, request.as_reader(), &writer) {
            let _ = request.respond(tiny_http::Response::empty(status));
            continue;
        }
        if let Some(reply) = command::handle(&method, &path, request.as_reader(), &writer) {
            let _ = request.respond(tiny_http::Response::from_string(reply.body).with_status_code(reply.status));
            continue;
        }

        let client = request.remote_addr().map_or("unknown".to_string(), |address| address.to_string());
        let content_type = request
            .headers()
            .iter()
            .find(|header| header.field.equiv("Content-Type"))
            .map(|header| header.value.as_str().to_string());

        let reply = send::handle(&method, &path, content_type.as_deref(), request.as_reader(), &writer);
        println!("server: {client} {method} {path} -> {} {}", reply.status, reply.body.trim_end());

        let response = tiny_http::Response::from_string(reply.body).with_status_code(reply.status);
        if let Err(error) = request.respond(response) {
            println!("server: could not reply to {client}: {error}");
        }
    }
}
