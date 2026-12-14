//! Events unwrapped, the event mask, the escan parameters, and networks read from results.

use broadcom::events::{mask, Event, SCAN_RESULT};
use broadcom::scan::{elements, escan_parameters, result, Found, Network, Security};

#[test]
fn the_escan_parameters_are_plan_9s_but_for_every_channel() {
    #[rustfmt::skip]
    let plan_9: Vec<u8> = [
        &[1, 0, 0, 0, 1, 0, 0x34, 0x12, 0, 0, 0, 0][..],
        &[0; 32],
        &[0xff; 6],
        &[2, 0],
        &[0xff; 16],
        // Plan 9 lists channels 1 to 14 here, 14 then their chanspecs; 0 is all of them.
        &[0, 0, 1, 0],
        &[0; 36],
    ].concat();
    assert_eq!(escan_parameters().to_vec(), plan_9);
}

#[test]
fn the_mask_drops_only_the_unwanted_events() {
    let mask = mask();
    let on = |event: usize| mask[event / 8] & 1 << (event % 8) != 0;
    for event in [20, 40, 44, 54, 71, 124] {
        assert!(!on(event), "{event} off");
    }
    assert_eq!((0..128).filter(|&event| on(event)).count(), 122);
    assert!(on(SCAN_RESULT as usize) && on(0) && on(127));
}

/// An event frame's payload: a BDC header with `extra` words after it, the Ethernet and
/// Broadcom headers, the event, then `data`.
fn event_payload(extra: u8, kind: u32, status: u32, data: &[u8]) -> Vec<u8> {
    let mut payload = vec![0x20, 0, 0, extra];
    payload.extend(vec![0xaa; usize::from(extra) * 4 + 14 + 10]);
    let mut event = [0; 48];
    event[2..4].copy_from_slice(&1u16.to_be_bytes());
    event[4..8].copy_from_slice(&kind.to_be_bytes());
    event[8..12].copy_from_slice(&status.to_be_bytes());
    event[12..16].copy_from_slice(&7u32.to_be_bytes());
    payload.extend(event);
    payload.extend(data);
    payload
}

#[test]
fn events_are_unwrapped_past_their_headers() {
    let payload = event_payload(1, SCAN_RESULT, 8, b"data");
    assert_eq!(Event::parse(&payload), Some(Event { kind: 69, status: 8, reason: 7, flags: 1, data: b"data" }), "past a BDC header of 2 words");
    let payload = event_payload(0, 16, 0, b"");
    assert_eq!(Event::parse(&payload).map(|event| (event.kind, event.data.len())), Some((16, 0)));
    assert_eq!(Event::parse(&payload[..payload.len() - 1]), None, "an event cut short");
    assert_eq!(Event::parse(&[0, 0]), None);
}

/// A scan result holding one network, as the BSS information lays it out.
fn one_network(ssid: &[u8], capability: u16, chanspec: u16, signal: i16, ies: &[u8]) -> Vec<u8> {
    let mut bss = vec![0; 0x80];
    bss[8..14].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
    bss[16..18].copy_from_slice(&capability.to_le_bytes());
    bss[18] = ssid.len() as u8;
    bss[19..19 + ssid.len()].copy_from_slice(ssid);
    bss[72..74].copy_from_slice(&chanspec.to_le_bytes());
    bss[78..80].copy_from_slice(&signal.to_le_bytes());
    bss[0x74..0x78].copy_from_slice(&0x80u32.to_le_bytes());
    bss[0x78..0x7c].copy_from_slice(&(ies.len() as u32).to_le_bytes());
    bss.extend(ies);
    let mut data = vec![0; 12];
    data[0..4].copy_from_slice(&((12 + bss.len()) as u32).to_le_bytes());
    data[10..12].copy_from_slice(&1u16.to_le_bytes());
    data.extend(bss);
    data
}

fn network(data: &[u8]) -> Network {
    match result(data) {
        Some(Found::Network(network)) => network,
        other => panic!("not a network: {other:?}"),
    }
}

#[test]
fn reads_a_network() {
    let found = network(&one_network(b"Den", 0x0411, 0xd024, -61, &[0x30, 2, 1, 0]));
    assert_eq!(found.ssid(), b"Den");
    assert_eq!(found.bssid, [1, 2, 3, 4, 5, 6]);
    assert_eq!(found.channel, 36, "a 5 GHz channel, past 15");
    assert_eq!(found.signal, -61);
    assert_eq!(found.security, Security::Wpa2);
}

#[test]
fn security_is_read_from_the_elements() {
    let wpa = [0xdd, 6, 0x00, 0x50, 0xf2, 0x01, 1, 0];
    assert_eq!(network(&one_network(b"a", 0x10, 1, 0, &wpa)).security, Security::Wpa);
    let both = [&wpa[..], &[0x30, 2, 1, 0]].concat();
    assert_eq!(network(&one_network(b"a", 0x10, 1, 0, &both)).security, Security::Wpa2, "RSN wins");
    let other_vendor = [0xdd, 6, 0x00, 0x50, 0xf2, 0x02, 1, 0];
    assert_eq!(network(&one_network(b"a", 0x10, 1, 0, &other_vendor)).security, Security::Wep, "privacy alone");
    assert_eq!(network(&one_network(b"a", 0x01, 1, 0, &[])).security, Security::Open);
    let not_vendor = [0xde, 6, 0x00, 0x50, 0xf2, 0x01, 1, 0];
    assert_eq!(network(&one_network(b"a", 0, 1, 0, &not_vendor)).security, Security::Open, "only a vendor element says WPA");
    let just_the_oui = [0xdd, 4, 0x00, 0x50, 0xf2, 0x01];
    assert_eq!(network(&one_network(b"a", 0, 1, 0, &just_the_oui)).security, Security::Open, "WPA's needs more than its OUI");
}

#[test]
fn the_end_and_nonsense() {
    let mut done = vec![0; 12];
    done[0] = 12;
    assert_eq!(result(&done), Some(Found::Done));
    let mut long = one_network(b"a", 0, 1, 0, &[]);
    long[0] = 0xff;
    long[1] = 0xff;
    assert_eq!(result(&long), None, "says it's longer than it is");
    let mut cut = one_network(b"a", 0, 1, 0, &[0x30, 2, 1, 0]);
    cut.truncate(cut.len() - 1);
    cut[0] -= 1;
    assert_eq!(result(&cut), None, "its elements run past the end");
    assert_eq!(result(&[0; 4]), None);
    let mut long_name = one_network(b"a", 0, 1, 0, &[]);
    long_name[12 + 18] = 40;
    assert_eq!(network(&long_name).ssid_length, 32, "no more than 32");
}

#[test]
fn elements_stop_at_one_cut_short() {
    let found: Vec<_> = elements(&[1, 1, 9, 2, 3, 8]).collect();
    assert_eq!(found, [(1, &[9][..])]);
}

fn heard(last: u8, signal: i16) -> Network {
    Network { ssid: [0; 32], ssid_length: 0, bssid: [0, 0, 0, 0, 0, last], channel: 1, signal, security: Security::Open }
}

#[test]
fn networks_are_kept_once_strongest_first() {
    use broadcom::scan::keep;
    let mut found = [None; 3];
    keep(&mut found, heard(1, -70));
    keep(&mut found, heard(2, -50));
    let order = |found: &[Option<Network>]| found.iter().map(|slot| slot.map(|network| (network.bssid[5], network.signal))).collect::<Vec<_>>();
    assert_eq!(order(&found), [Some((2, -50)), Some((1, -70)), None]);
    keep(&mut found, heard(1, -80));
    assert_eq!(order(&found), [Some((2, -50)), Some((1, -70)), None], "a weaker hearing of one already found");
    keep(&mut found, heard(1, -40));
    assert_eq!(order(&found), [Some((1, -40)), Some((2, -50)), None], "a stronger one moves it up, still once");
    keep(&mut found, heard(3, -90));
    keep(&mut found, heard(4, -95));
    assert_eq!(order(&found), [Some((1, -40)), Some((2, -50)), Some((3, -90))], "full: one weaker than all is dropped");
    keep(&mut found, heard(5, -60));
    assert_eq!(order(&found), [Some((1, -40)), Some((2, -50)), Some((5, -60))], "full: the weakest makes way");
}
