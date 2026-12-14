//! The remembered network's file, written and read back, and the passphrase not in it.

use wifi::saved::{Saved, MOST_FILE_BYTES};

fn written(saved: &Saved) -> Vec<u8> {
    let mut out = [0; MOST_FILE_BYTES];
    let length = saved.write(&mut out);
    out[..length].to_vec()
}

#[test]
fn the_passphrase_is_hex_and_not_itself() {
    let text = written(&Saved::new(b"Den", b"password").unwrap());
    // "password" XOR "kitsune-": p ^ k is 0x1b, a ^ i is 0x08, and so on.
    assert_eq!(text, b"network=Den\npassphrase=1b08070002011749\n");
}

#[test]
fn reads_back_what_it_wrote() {
    let longest = Saved::new(&[b'n'; 32], &[b'~'; 64]).unwrap();
    for saved in [Saved::new(b"Den", b"password").unwrap(), Saved::new(b"a b=c", b"Kitsune 0S! \\").unwrap(), longest] {
        assert_eq!(Saved::read(&written(&saved)), Some(saved));
    }
    assert_eq!(written(&longest).len(), 8 + 32 + 1 + 11 + 128 + 1, "the longest fits");
    // No newline at the end is fine too.
    assert_eq!(Saved::read(b"network=Den\npassphrase=1b08070002011749").map(|saved| saved.passphrase().to_vec()), Some(b"password".to_vec()));
}

#[test]
fn what_cant_be_saved_or_read() {
    assert_eq!(Saved::new(b"", b"password"), None);
    assert_eq!(Saved::new(&[b'n'; 33], b"password"), None);
    assert_eq!(Saved::new(b"two\nlines", b"password"), None);
    assert_eq!(Saved::new(b"Den", &[b'p'; 65]), None);
    assert_eq!(Saved::read(b"passphrase=00\nnetwork=Den\n"), None, "out of order");
    assert_eq!(Saved::read(b"network=Den\npassphrase=1b0\n"), None, "half a byte");
    assert_eq!(Saved::read(b"network=Den\npassphrase=1B08\n"), None, "upper case isn't written");
    assert_eq!(Saved::read(b"network=Den\npassphrase=zz\n"), None);
    assert_eq!(Saved::read(b"network=Den\n"), None);
    assert_eq!(Saved::read(&[b"network=Den\npassphrase=".as_slice(), &[b'0'; 130]].concat()), None, "too long");
}
