//! The registers every Ethernet PHY has, from IEEE 802.3 clause 22, read over MDIO.

/// Basic status: whether the link is up and autonegotiation has finished.
pub const STATUS: u8 = 1;
/// The PHY's identifier, in two halves.
pub const ID_HIGH: u8 = 2;
pub const ID_LOW: u8 = 3;
/// What this end offers at 10 and 100 Mbit/s, and what the other end offered.
pub const ADVERTISED: u8 = 4;
pub const PARTNER: u8 = 5;
/// The same for 1000 Mbit/s.
pub const GIGABIT_CONTROL: u8 = 9;
pub const GIGABIT_STATUS: u8 = 10;

/// The link has been up since the register was last read: a drop latches it clear.
pub const STATUS_LINK_UP: u16 = 1 << 2;
pub const STATUS_AUTONEGOTIATION_DONE: u16 = 1 << 5;

// The abilities in `ADVERTISED` and `PARTNER`.
const HALF_10: u16 = 1 << 5;
const FULL_10: u16 = 1 << 6;
const HALF_100: u16 = 1 << 7;
const FULL_100: u16 = 1 << 8;
// In `GIGABIT_CONTROL`, and where the other end's appear in `GIGABIT_STATUS`.
const HALF_1000: u16 = 1 << 8;
const FULL_1000: u16 = 1 << 9;
const PARTNER_HALF_1000: u16 = 1 << 10;
const PARTNER_FULL_1000: u16 = 1 << 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Mbps10,
    Mbps100,
    Mbps1000,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub speed: Speed,
    pub full_duplex: bool,
}

/// What autonegotiation settled on: the best mode both ends offered, in the standard's
/// order of priority. `None` if they share none.
pub fn resolve(advertised: u16, partner: u16, gigabit_control: u16, gigabit_status: u16) -> Option<Link> {
    let both = advertised & partner;
    let both_1000 = |ours: u16, theirs: u16| gigabit_control & ours != 0 && gigabit_status & theirs != 0;
    let link = |speed, full_duplex| Some(Link { speed, full_duplex });
    if both_1000(FULL_1000, PARTNER_FULL_1000) {
        link(Speed::Mbps1000, true)
    } else if both_1000(HALF_1000, PARTNER_HALF_1000) {
        link(Speed::Mbps1000, false)
    } else if both & FULL_100 != 0 {
        link(Speed::Mbps100, true)
    } else if both & HALF_100 != 0 {
        link(Speed::Mbps100, false)
    } else if both & FULL_10 != 0 {
        link(Speed::Mbps10, true)
    } else if both & HALF_10 != 0 {
        link(Speed::Mbps10, false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_UP_TO_100: u16 = HALF_10 | FULL_10 | HALF_100 | FULL_100;

    #[test]
    fn gigabit_full_duplex_wins_when_both_offer_it() {
        let link = resolve(ALL_UP_TO_100, ALL_UP_TO_100, FULL_1000 | HALF_1000, PARTNER_FULL_1000 | PARTNER_HALF_1000);
        assert_eq!(link, Some(Link { speed: Speed::Mbps1000, full_duplex: true }));
    }

    #[test]
    fn gigabit_half_duplex_beats_100_full() {
        let link = resolve(ALL_UP_TO_100, ALL_UP_TO_100, FULL_1000 | HALF_1000, PARTNER_HALF_1000);
        assert_eq!(link, Some(Link { speed: Speed::Mbps1000, full_duplex: false }));
    }

    #[test]
    fn gigabit_needs_both_ends() {
        // The partner offers it, but this end doesn't.
        let link = resolve(ALL_UP_TO_100, ALL_UP_TO_100, 0, PARTNER_FULL_1000 | PARTNER_HALF_1000);
        assert_eq!(link, Some(Link { speed: Speed::Mbps100, full_duplex: true }));
        // This end offers it, but the partner doesn't.
        let link = resolve(ALL_UP_TO_100, ALL_UP_TO_100, FULL_1000 | HALF_1000, 0);
        assert_eq!(link, Some(Link { speed: Speed::Mbps100, full_duplex: true }));
    }

    #[test]
    fn the_slower_modes_follow_in_order() {
        let cases = [
            (HALF_100 | FULL_10 | HALF_10, Speed::Mbps100, false),
            (FULL_10 | HALF_10, Speed::Mbps10, true),
            (HALF_10, Speed::Mbps10, false),
        ];
        for (partner, speed, full_duplex) in cases {
            assert_eq!(resolve(ALL_UP_TO_100, partner, 0, 0), Some(Link { speed, full_duplex }), "partner {partner:#x}");
        }
    }

    #[test]
    fn nothing_in_common_is_no_link() {
        assert_eq!(resolve(FULL_100, HALF_10, 0, 0), None);
    }
}
