use memview::layout::{Geometry, Layout};
use memview::settings::{Grouping, RowBytes, Settings, View};
use memview::Range;

const PROGRAM: Range = Range { first: 0, end: 0xc000 };
const SCREEN: Geometry = Geometry { columns: 110, rows: 32 };

/// Most of these were worked out at 8 bytes a row, the default until 2026-12-11.
fn eight() -> Settings {
    Settings { row: RowBytes::Power(3), ..Settings::default() }
}

fn layout(settings: Settings) -> Layout {
    Layout::new(settings, PROGRAM, SCREEN)
}

fn order(layout: &Layout) -> Vec<usize> {
    (0..layout.bytes).map(|slot| layout.byte_at(slot)).collect()
}

#[test]
fn bytes_go_in_address_order_unless_turned_around() {
    let plain = eight();
    assert_eq!(order(&layout(plain)), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(order(&layout(Settings { right_to_left: true, ..plain })), [7, 6, 5, 4, 3, 2, 1, 0]);
    assert_eq!(order(&layout(Settings { as_numbers: true, ..plain })), [3, 2, 1, 0, 7, 6, 5, 4], "each group as the number it holds");
    assert_eq!(order(&layout(Settings { as_numbers: true, right_to_left: true, ..plain })), [4, 5, 6, 7, 0, 1, 2, 3]);
}

#[test]
fn a_place_and_the_byte_it_shows_are_each_others() {
    for right_to_left in [false, true] {
        for as_numbers in [false, true] {
            for power in 0..=3 {
                let settings = Settings { right_to_left, as_numbers, grouping: Grouping::Every(power), row: RowBytes::Power(4), ..eight() };
                let layout = layout(settings);
                assert!((0..layout.bytes).all(|slot| layout.byte_at(layout.byte_at(slot)) == slot), "{settings:?}");
            }
        }
    }
}

#[test]
fn groups_have_a_gap_between_them() {
    let hex = layout(eight());
    assert_eq!((0..8).map(|slot| hex.column(slot)).collect::<Vec<_>>(), [0, 2, 4, 6, 9, 11, 13, 15]);
    let kit64 = layout(Settings { view: View::Kit64, grouping: Grouping::None, ..eight() });
    assert_eq!((0..8).map(|slot| kit64.column(slot)).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn labels_count_one_screen_of_bytes_so_it_rolls_over_once_at_most() {
    let eights = layout(eight());
    assert_eq!((eights.label_digits, eights.address_digits), (2, 4), "256 bytes on a screen, and bfff at the most");
    let sixteens = layout(Settings { row: RowBytes::Power(4), ..eight() });
    assert_eq!(sixteens.label_digits, 3);
    let top = eights.row_of(0x0f80);
    assert_eq!((eights.high(0x0f80), eights.low(0x0f80)), (0x0f, 0x80));
    assert!(!eights.rolled_over(top + 15, top), "0ff8 is still 0f");
    assert!(eights.rolled_over(top + 16, top), "1000 is past it");
}

#[test]
fn bottom_to_top_puts_the_first_row_at_the_bottom() {
    let down = layout(eight());
    assert_eq!((down.line(10, 10), down.line(41, 10), down.line(42, 10), down.row_on(0, 10)), (Some(0), Some(31), None, 10));
    let up = layout(Settings { bottom_to_top: true, ..eight() });
    assert_eq!((up.line(10, 10), up.line(41, 10), up.row_on(31, 10), up.row_on(0, 10)), (Some(31), Some(0), 10, 41));
}

#[test]
fn the_last_row_is_short_when_the_range_is() {
    let odd = Layout::new(Settings { row: RowBytes::Full, grouping: Grouping::None, view: View::Kit64, ..eight() }, Range { first: 0x8000, end: 0x8000 + 100 }, Geometry { columns: 37, rows: 4 });
    assert_eq!((odd.bytes, odd.total_rows(), odd.row_address(2)), (37, 3, 0x8000 + 74));
}

#[test]
fn the_header_always_has_a_digit_before_the_label_part() {
    let small = Layout::new(eight(), Range { first: 0, end: 0x100 }, SCREEN);
    assert_eq!((small.label_digits, small.address_digits), (2, 3));
}
