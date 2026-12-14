use integrity::{sum, Change, Watch};

const PAGES: usize = 3;
const BUILT: u64 = 7;
const CHANGED: u64 = 8;

fn words(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    bytes.chunks_exact(8).map(|word| u64::from_le_bytes(word.try_into().unwrap()))
}

/// Worked out by `scripts/page-sums.py`'s way of summing, which the kernel must match, or
/// every page would look changed.
#[test]
fn sums_match_the_build_script() {
    assert_eq!(sum(words(b"")), 0xcbf2_9ce4_8422_2325);
    assert_eq!(sum(words(b"Kitsune!")), 0xf67b_9c07_47a0_78ea);
    assert_eq!(sum(words(b"Kitsune!kitsune!")), 0x5da7_790f_c459_be33);
}

#[test]
fn an_unchanged_page_reports_nothing() {
    let (mut cpu, mut ram) = ([BUILT; PAGES], [BUILT; PAGES]);
    let mut watch = Watch::new(&mut cpu, &mut ram);
    for page in 0..PAGES {
        assert_eq!(watch.check(page, BUILT, BUILT), None);
    }
}

#[test]
fn a_change_in_both_views_is_reported_once() {
    let (mut cpu, mut ram) = ([BUILT; PAGES], [BUILT; PAGES]);
    let mut watch = Watch::new(&mut cpu, &mut ram);
    assert_eq!(watch.check(1, CHANGED, CHANGED), Some(Change { page: 1, seen_by_cpu: true, in_ram: true }));
    assert_eq!(watch.check(1, CHANGED, CHANGED), None);
}

#[test]
fn a_store_reaching_ram_later_is_reported_again() {
    let (mut cpu, mut ram) = ([BUILT; PAGES], [BUILT; PAGES]);
    let mut watch = Watch::new(&mut cpu, &mut ram);
    assert_eq!(watch.check(2, CHANGED, BUILT), Some(Change { page: 2, seen_by_cpu: true, in_ram: false }));
    assert_eq!(watch.check(2, CHANGED, CHANGED), Some(Change { page: 2, seen_by_cpu: false, in_ram: true }));
}

#[test]
fn a_change_only_in_ram_is_reported() {
    let (mut cpu, mut ram) = ([BUILT; PAGES], [BUILT; PAGES]);
    let mut watch = Watch::new(&mut cpu, &mut ram);
    assert_eq!(watch.check(0, BUILT, CHANGED), Some(Change { page: 0, seen_by_cpu: false, in_ram: true }));
}

#[test]
fn pages_are_checked_in_turn_then_from_the_start() {
    let (mut cpu, mut ram) = ([BUILT; PAGES], [BUILT; PAGES]);
    let mut watch = Watch::new(&mut cpu, &mut ram);
    let order: Vec<usize> = (0..PAGES + 1).map(|_| watch.next_page()).collect();
    assert_eq!(order, [0, 1, 2, 0]);
}
