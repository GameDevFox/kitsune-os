use network::http::{content_type, header, path_of, percent_decode, request, response_header, Request, Status};

#[test]
fn a_browsers_get_is_read_once_its_headers_are_in() {
    let whole = b"GET /page?x=1 HTTP/1.1\r\nHost: 192.168.50.41\r\nAccept: */*\r\n\r\n";
    assert_eq!(request(whole), Request::Get { path: "/page?x=1" });
}

#[test]
fn a_request_still_arriving_is_incomplete() {
    let whole = b"GET / HTTP/1.1\r\nHost: 192.168.50.41\r\n\r\n";
    for cut in 0..whole.len() {
        assert_eq!(request(&whole[..cut]), Request::Incomplete, "cut at {cut}");
    }
}

#[test]
fn other_methods_are_told_apart_from_gets() {
    assert_eq!(request(b"POST /command HTTP/1.1\r\n\r\n"), Request::OtherMethod);
}

#[test]
fn what_isnt_a_request_line_is_bad() {
    for bad in [&b"GET /\r\n\r\n"[..], b"GET / HTTP/1.1 extra\r\n\r\n", b"GET page HTTP/1.1\r\n\r\n", b"GET / SPDY/3\r\n\r\n", b" / HTTP/1.1\r\n\r\n", b"\xff / HTTP/1.1\r\n\r\n"] {
        assert_eq!(request(bad), Request::Bad, "{:?}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn a_response_header_says_what_follows_and_that_the_connection_closes() {
    let mut out = [0; 256];
    let length = response_header(Status::NotFound, "text/plain", 12, &mut out).unwrap();
    assert_eq!(
        std::str::from_utf8(&out[..length]).unwrap(),
        "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 12\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
}

#[test]
fn a_response_header_too_big_for_its_buffer_is_refused() {
    let mut out = [0; 40];
    assert_eq!(response_header(Status::Ok, "text/html", 1, &mut out), None);
}

#[test]
fn a_targets_query_and_fragment_are_not_part_of_its_path() {
    assert_eq!(path_of("/index.html"), "/index.html");
    assert_eq!(path_of("/app.js?v=3"), "/app.js");
    assert_eq!(path_of("/page#top"), "/page");
    assert_eq!(path_of("/?x"), "/");
}

#[test]
fn a_files_type_comes_from_its_extension() {
    assert_eq!(content_type("/index.html"), "text/html; charset=utf-8");
    assert_eq!(content_type("/assets/index.js"), "text/javascript; charset=utf-8");
    assert_eq!(content_type("/assets/style.css"), "text/css; charset=utf-8");
    assert_eq!(content_type("/fonts/geist.woff2"), "font/woff2");
    assert_eq!(content_type("/notes"), "application/octet-stream");
    assert_eq!(content_type("/archive.tar.gz"), "application/octet-stream");
    assert_eq!(content_type("/assets/index.min.js"), "text/javascript; charset=utf-8");
}

#[test]
fn a_header_is_found_by_its_name_in_any_case() {
    let whole = b"GET /console HTTP/1.1\r\nHost: pi\r\nUpgrade: websocket\r\nsec-websocket-key:  dGhlIHNhbXBsZSBub25jZQ== \r\n\r\nbody: no";
    assert_eq!(header(whole, "upgrade"), Some("websocket"));
    assert_eq!(header(whole, "Sec-WebSocket-Key"), Some("dGhlIHNhbXBsZSBub25jZQ=="));
    assert_eq!(header(whole, "Connection"), None);
    // Only headers count, not the request line or anything after them.
    assert_eq!(header(whole, "GET /console HTTP/1.1"), None);
    assert_eq!(header(whole, "body"), None);
}

fn decoded(path: &str, room: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; room];
    percent_decode(path, &mut out).map(|length| out[..length].to_vec())
}

#[test]
fn percent_encoded_bytes_are_decoded_and_the_rest_kept() {
    assert_eq!(decoded("images", 16).unwrap(), b"images");
    assert_eq!(decoded("my%20program", 16).unwrap(), b"my program");
    assert_eq!(decoded("%2f%2F%41", 16).unwrap(), b"//A");
    assert_eq!(decoded("", 16).unwrap(), b"");
}

#[test]
fn a_broken_escape_or_too_little_room_gives_nothing() {
    for broken in ["50%", "%2", "%zz", "%+1", "a%-1"] {
        assert_eq!(decoded(broken, 16), None, "{broken}");
    }
    assert_eq!(decoded("abc", 2), None);
    assert_eq!(decoded("a%20", 2).unwrap(), b"a ");
}
