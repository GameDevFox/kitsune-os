use super::*;

const MAC: MacAddress = [0xDC, 0xA6, 0x32, 0x8C, 0x10, 0x67];
const TRANSACTION_ID: u32 = 0x1234_5678;
const OFFERED: Ipv4Address = [192, 168, 50, 73];
const SERVER: Ipv4Address = [192, 168, 50, 1];
const SECOND: u64 = 1_000_000;

fn built(build: impl FnOnce(&mut [u8]) -> usize) -> Vec<u8> {
    let mut out = [0xAA; MESSAGE_BYTES];
    let length = build(&mut out);
    out[..length].to_vec()
}

/// The options of a message, as (code, value) pairs, up to the end.
fn options_of(message: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut options = Vec::new();
    let mut at = OPTIONS;
    while message[at] != OPTION_END {
        let length = usize::from(message[at + 1]);
        options.push((message[at], message[at + 2..at + 2 + length].to_vec()));
        at += 2 + length;
    }
    options
}

#[test]
fn a_discover_has_the_fixed_fields_in_place() {
    let message = built(|out| discover(MAC, TRANSACTION_ID, out));
    assert_eq!(message.len(), 300, "padded to BOOTP's size");
    #[rustfmt::skip]
    let expected_start = [
        1, 1, 6, 0,              // a request, on Ethernet, 6-byte addresses, no hops
        0x12, 0x34, 0x56, 0x78,  // the transaction
        0, 0, 0x80, 0,           // no seconds, and the broadcast flag
    ];
    assert_eq!(message[..12], expected_start);
    assert!(message[12..28].iter().all(|&byte| byte == 0), "no addresses yet");
    assert_eq!(message[28..34], MAC);
    assert!(message[34..236].iter().all(|&byte| byte == 0), "the rest of the hardware address, and BOOTP's names");
    assert_eq!(message[236..240], [99, 130, 83, 99], "the magic cookie");
}

#[test]
fn a_discover_names_itself_and_asks_for_the_mask_router_and_lease() {
    let message = built(|out| discover(MAC, TRANSACTION_ID, out));
    let expected = [(53, vec![1]), (12, b"kitsune".to_vec()), (55, vec![1, 3, 51])];
    assert_eq!(options_of(&message), expected);
}

#[test]
fn the_end_of_the_options_is_followed_by_padding_of_zeros() {
    let message = built(|out| discover(MAC, TRANSACTION_ID, out));
    let end = message[OPTIONS..].iter().position(|&byte| byte == OPTION_END).unwrap() + OPTIONS;
    assert!(message[end + 1..].iter().all(|&byte| byte == 0));
}

#[test]
fn a_request_names_the_address_and_the_server() {
    let message = built(|out| request(MAC, TRANSACTION_ID, OFFERED, SERVER, out));
    let expected = [(53, vec![3]), (50, OFFERED.to_vec()), (54, SERVER.to_vec()), (12, b"kitsune".to_vec()), (55, vec![1, 3, 51])];
    assert_eq!(options_of(&message), expected);
    assert_eq!(message[..12], [1, 1, 6, 0, 0x12, 0x34, 0x56, 0x78, 0, 0, 0x80, 0]);
}

/// A server's reply, as a router would send one, with these options after the cookie.
fn reply_with(transaction: u32, address: Ipv4Address, options: &[u8]) -> Vec<u8> {
    let mut message = vec![0; OPTIONS];
    message[..4].copy_from_slice(&[2, 1, 6, 0]);
    message[4..8].copy_from_slice(&transaction.to_be_bytes());
    message[16..20].copy_from_slice(&address);
    message[20..24].copy_from_slice(&SERVER);
    message[28..34].copy_from_slice(&MAC);
    message[236..240].copy_from_slice(&COOKIE);
    message.extend(options);
    message.push(OPTION_END);
    message
}

fn offer() -> Vec<u8> {
    #[rustfmt::skip]
    let options = [
        53, 1, 2,
        54, 4, 192, 168, 50, 1,
        51, 4, 0, 1, 0x51, 0x80, // 86,400 s, a day
        1, 4, 255, 255, 255, 0,
        3, 8, 192, 168, 50, 1, 192, 168, 50, 2, // two routers
    ];
    reply_with(TRANSACTION_ID, OFFERED, &options)
}

fn acknowledge(transaction: u32, address: Ipv4Address) -> Vec<u8> {
    reply_with(transaction, address, &[53, 1, 5, 54, 4, 192, 168, 50, 1, 51, 4, 0, 0, 0x1C, 0x20]) // 7,200 s
}

fn refuse(transaction: u32) -> Vec<u8> {
    reply_with(transaction, [0; 4], &[53, 1, 6, 54, 4, 192, 168, 50, 1])
}

#[test]
fn an_offer_reads_back_whole() {
    let expected = Reply {
        kind: Kind::Offer,
        address: OFFERED,
        server: Some(SERVER),
        lease_seconds: Some(86_400),
        subnet_mask: Some([255, 255, 255, 0]),
        router: Some(SERVER),
    };
    assert_eq!(parse(&offer(), MAC, TRANSACTION_ID), Some(expected));
}

#[test]
fn padding_between_options_is_skipped() {
    let message = reply_with(TRANSACTION_ID, OFFERED, &[0, 0, 53, 1, 5, 0, 51, 4, 0, 0, 0, 60]);
    let reply = parse(&message, MAC, TRANSACTION_ID).unwrap();
    assert_eq!((reply.kind, reply.lease_seconds), (Kind::Acknowledge, Some(60)));
}

#[test]
fn options_running_off_the_end_with_no_end_marker_still_parse() {
    let mut message = reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 2]);
    message.pop();
    assert_eq!(parse(&message, MAC, TRANSACTION_ID).map(|reply| reply.kind), Some(Kind::Offer));
}

#[test]
fn what_isnt_a_reply_to_us_is_ignored() {
    let altered = |at: usize, value: u8| {
        let mut message = offer();
        message[at] = value;
        message
    };
    let cases = [
        ("a request, not a reply", altered(0, 1)),
        ("not Ethernet", altered(1, 6)),
        ("not 6-byte addresses", altered(2, 8)),
        ("another transaction", altered(7, 0x79)),
        ("another client", altered(33, 0x68)),
        ("not DHCP", altered(239, 0)),
    ];
    for (what, message) in cases {
        assert_eq!(parse(&message, MAC, TRANSACTION_ID), None, "{what}");
    }
}

#[test]
fn a_reply_that_doesnt_say_what_it_is_is_ignored() {
    assert_eq!(parse(&reply_with(TRANSACTION_ID, OFFERED, &[51, 4, 0, 0, 0, 60]), MAC, TRANSACTION_ID), None);
    assert_eq!(parse(&reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 4]), MAC, TRANSACTION_ID), None, "a decline is the client's");
}

#[test]
fn an_option_longer_than_what_is_left_is_refused() {
    let mut message = reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 2, 1, 4, 255, 255]);
    message.pop();
    assert_eq!(parse(&message, MAC, TRANSACTION_ID), None);
    let mut message = reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 2, 1]);
    message.pop();
    assert_eq!(parse(&message, MAC, TRANSACTION_ID), None, "a code with no length");
}

#[test]
fn a_message_too_short_for_its_fixed_part_is_refused() {
    assert_eq!(parse(&offer()[..OPTIONS - 1], MAC, TRANSACTION_ID), None);
}

/// What the client sends at `now`, as its message type and the transaction it's in.
fn sent(client: &mut Client, now: u64) -> Option<(u8, u32)> {
    let mut out = [0; MESSAGE_BYTES];
    let length = client.poll(now, &mut out)?;
    assert_eq!(length, MESSAGE_BYTES);
    let transaction = u32::from_be_bytes(out[4..8].try_into().unwrap());
    Some((options_of(&out)[0].1[0], transaction))
}

const SENT_DISCOVER: Option<(u8, u32)> = Some((DISCOVER, TRANSACTION_ID));
const SENT_REQUEST: Option<(u8, u32)> = Some((DHCP_REQUEST, TRANSACTION_ID));

/// A client that has been offered an address and is asking for it.
fn requesting() -> Client {
    let mut client = Client::new(MAC, TRANSACTION_ID);
    sent(&mut client, 0);
    client.receive(&offer(), SECOND);
    assert_eq!(sent(&mut client, SECOND), SENT_REQUEST);
    client
}

#[test]
fn a_client_discovers_at_once_and_again_after_waiting() {
    let mut client = Client::new(MAC, TRANSACTION_ID);
    assert_eq!(sent(&mut client, 0), SENT_DISCOVER);
    assert_eq!(sent(&mut client, RETRY_MICROSECONDS - 1), None);
    assert_eq!(sent(&mut client, RETRY_MICROSECONDS), SENT_DISCOVER);
}

#[test]
fn an_offer_is_requested_at_once_and_an_acknowledgement_gives_the_lease() {
    let mut client = requesting();
    assert_eq!(client.lease(), None);
    let lease = client.receive(&acknowledge(TRANSACTION_ID, OFFERED), 2 * SECOND);
    let expected = Lease { address: OFFERED, server: SERVER, lease_seconds: 7200, subnet_mask: None, router: None, acquired: 2 * SECOND };
    assert_eq!(lease, Some(expected));
    assert_eq!(client.lease(), Some(expected));
    assert_eq!(sent(&mut client, 3 * SECOND), None, "nothing more to send");
}

#[test]
fn a_request_is_resent_then_given_up_on_for_a_new_discover() {
    let mut client = requesting();
    assert_eq!(sent(&mut client, SECOND + RETRY_MICROSECONDS), SENT_REQUEST);
    assert_eq!(sent(&mut client, SECOND + 2 * RETRY_MICROSECONDS), SENT_REQUEST);
    assert_eq!(sent(&mut client, SECOND + 3 * RETRY_MICROSECONDS), Some((DISCOVER, TRANSACTION_ID + 1)));
}

#[test]
fn a_refusal_starts_over_in_a_new_exchange() {
    let mut client = requesting();
    assert_eq!(client.receive(&refuse(TRANSACTION_ID), 2 * SECOND), None);
    assert_eq!(sent(&mut client, 2 * SECOND), Some((DISCOVER, TRANSACTION_ID + 1)));
    assert_eq!(client.receive(&offer(), 3 * SECOND), None);
    assert_eq!(sent(&mut client, 3 * SECOND), None, "an offer for the old exchange is ignored");
}

#[test]
fn an_acknowledgement_for_another_address_is_ignored() {
    let mut client = requesting();
    assert_eq!(client.receive(&acknowledge(TRANSACTION_ID, [192, 168, 50, 99]), 2 * SECOND), None);
    assert_eq!(client.lease(), None);
}

#[test]
fn an_offer_that_doesnt_name_its_server_is_ignored() {
    let mut client = Client::new(MAC, TRANSACTION_ID);
    sent(&mut client, 0);
    client.receive(&reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 2]), SECOND);
    assert_eq!(sent(&mut client, SECOND), None, "still waiting to discover again");
}

#[test]
fn a_second_offer_doesnt_change_what_is_requested() {
    let mut client = requesting();
    client.receive(&reply_with(TRANSACTION_ID, [192, 168, 50, 99], &[53, 1, 2, 54, 4, 192, 168, 50, 2]), 2 * SECOND);
    assert!(client.receive(&acknowledge(TRANSACTION_ID, OFFERED), 2 * SECOND).is_some());
}

#[test]
fn halfway_through_the_lease_the_same_address_is_asked_for_again() {
    let mut client = requesting();
    client.receive(&acknowledge(TRANSACTION_ID, OFFERED), 0);
    let halfway = 3600 * SECOND;
    assert_eq!(sent(&mut client, halfway - 1), None);
    let mut out = [0; MESSAGE_BYTES];
    assert!(client.poll(halfway, &mut out).is_some());
    assert_eq!(options_of(&out)[..3], [(53, vec![3]), (50, OFFERED.to_vec()), (54, SERVER.to_vec())]);
    assert_eq!(out[4..8], (TRANSACTION_ID + 1).to_be_bytes(), "a new exchange");
    assert_eq!(client.lease().map(|lease| lease.address), Some(OFFERED), "kept while asking");
    let renewed = client.receive(&acknowledge(TRANSACTION_ID + 1, OFFERED), halfway + SECOND);
    assert_eq!(renewed.map(|lease| lease.acquired), Some(halfway + SECOND));
}

#[test]
fn a_lease_with_no_time_given_lasts_an_hour() {
    let mut client = requesting();
    let lease = client.receive(&reply_with(TRANSACTION_ID, OFFERED, &[53, 1, 5]), 0);
    assert_eq!(lease.map(|lease| lease.lease_seconds), Some(3600));
}

#[test]
fn a_renewal_nobody_answers_is_given_up_on_with_the_address() {
    let mut client = requesting();
    client.receive(&acknowledge(TRANSACTION_ID, OFFERED), 0);
    let halfway = 3600 * SECOND;
    let renewing = Some((DHCP_REQUEST, TRANSACTION_ID + 1));
    assert_eq!(sent(&mut client, halfway), renewing);
    assert_eq!(sent(&mut client, halfway + RETRY_MICROSECONDS), renewing);
    assert_eq!(sent(&mut client, halfway + 2 * RETRY_MICROSECONDS), renewing);
    assert!(client.lease().is_some(), "kept while still asking");
    assert_eq!(sent(&mut client, halfway + 3 * RETRY_MICROSECONDS), Some((DISCOVER, TRANSACTION_ID + 2)));
    assert_eq!(client.lease(), None);
}
