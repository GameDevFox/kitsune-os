//! A join's payloads, and what its events say.

use broadcom::events::Event;
use broadcom::join::{outcome, passphrase_info, ssid_info, Failure};

#[test]
fn passphrases_are_8_to_64_bytes_with_their_length_and_flag() {
    let info = passphrase_info(b"eightchr").unwrap();
    assert_eq!(&info[..4], &[8, 0, 1, 0]);
    assert_eq!(&info[4..12], b"eightchr");
    assert!(info[12..].iter().all(|&byte| byte == 0));
    assert_eq!(info.len(), 68);
    assert_eq!(passphrase_info(b"sevench"), None);
    assert!(passphrase_info(&[b'a'; 64]).is_some());
    assert_eq!(passphrase_info(&[b'a'; 65]), None);
}

#[test]
fn ssids_are_1_to_32_bytes_with_their_length() {
    let info = ssid_info(b"Den").unwrap();
    assert_eq!(&info[..7], &[3, 0, 0, 0, b'D', b'e', b'n']);
    assert_eq!(info.len(), 36);
    assert_eq!(ssid_info(b""), None);
    assert!(ssid_info(&[b'a'; 32]).is_some());
    assert_eq!(ssid_info(&[b'a'; 33]), None);
}

fn event(kind: u32, status: u32, reason: u32) -> Event<'static> {
    Event { kind, status, reason, flags: 0, data: &[] }
}

#[test]
fn events_say_when_a_join_is_over() {
    assert_eq!(outcome(&event(46, 6, 0)), Some(Ok(())), "keyed: joined");
    assert_eq!(outcome(&event(0, 0, 0)), None, "associated, but the handshake's still to come");
    assert_eq!(outcome(&event(0, 3, 0)), Some(Err(Failure::NotFound)));
    assert_eq!(outcome(&event(0, 1, 0)), Some(Err(Failure::Failed(1))));
    assert_eq!(outcome(&event(46, 4, 0)), None, "waiting for the network's first message");
    assert_eq!(outcome(&event(46, 4, 15)), Some(Err(Failure::WrongPassphrase)), "not waiting, with a reason");
    assert_eq!(outcome(&event(46, 8, 0)), Some(Err(Failure::WrongPassphrase)));
    assert_eq!(outcome(&event(3, 1, 0)), Some(Err(Failure::WrongPassphrase)), "authentication failed");
    assert_eq!(outcome(&event(3, 0, 0)), None, "authenticated");
    assert_eq!(outcome(&event(16, 0, 0)), None, "others don't end it");
}
