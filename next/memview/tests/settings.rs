use memview::settings::{Grouping, RowBytes, Settings, View};

const WIDE: usize = 110;

#[test]
fn the_default_is_32_bytes_in_groups_of_4_as_stored_in_hex() {
    let settings = Settings::default();
    assert_eq!((settings.row_bytes(WIDE), settings.group_bytes(), settings.as_numbers, settings.view), (32, Some(4), false, View::Hex));
    assert_eq!(settings.row_width(8), 8 * 2 + 1, "two groups, one gap");
    assert_eq!(settings.row_width(32), 32 * 2 + 7, "eight groups, seven gaps");
}

#[test]
fn a_group_bigger_than_the_row_grows_it_and_a_smaller_row_only_groups_smaller_meanwhile() {
    let mut settings = Settings { row: RowBytes::Power(2), ..Settings::default() };
    settings.set_grouping(Grouping::Every(3));
    assert_eq!((settings.row, settings.grouping), (RowBytes::Power(3), Grouping::Every(3)));
    settings.set_grouping(Grouping::Every(1));
    assert_eq!(settings.row, RowBytes::Power(3), "the row doesn't spring back");
    settings.set_grouping(Grouping::Every(3));
    settings.set_row(RowBytes::Power(1));
    assert_eq!((settings.row, settings.grouping, settings.grouping_in_use()), (RowBytes::Power(1), Grouping::Every(3), Grouping::Every(1)));
    assert_eq!((settings.group_bytes(), settings.row_width(2)), (Some(2), 4), "one group of the row's size");
    settings.set_row(RowBytes::Power(4));
    assert_eq!((settings.grouping_in_use(), settings.group_bytes()), (Grouping::Every(3), Some(8)), "the chosen grouping comes back");
    let full = Settings { row: RowBytes::Full, ..settings };
    assert_eq!(full.grouping_in_use(), Grouping::Every(3), "full width is grouped as chosen");
    let loose = Settings { grouping: Grouping::None, row: RowBytes::Power(0), ..settings };
    assert_eq!(loose.grouping_in_use(), Grouping::None);
}

#[test]
fn full_width_holds_whole_groups() {
    let grouped = Settings { row: RowBytes::Full, ..Settings::default() };
    // Groups of 4 in hex are 8 cells and a gap: four fit in 40, a fifth needs 44.
    assert_eq!(grouped.row_bytes(40), 16);
    let loose = Settings { grouping: Grouping::None, ..grouped };
    assert_eq!(loose.row_bytes(40), 20);
    assert_eq!(Settings { view: View::Kit64, ..loose }.row_bytes(37), 37, "any count without a grouping");
}

#[test]
fn only_rows_that_fit_are_offered_then_full_width() {
    let hex: Vec<_> = Settings::default().row_choices(WIDE).collect();
    assert_eq!(hex, [0, 1, 2, 3, 4, 5].map(RowBytes::Power).into_iter().chain([RowBytes::Full]).collect::<Vec<_>>(), "64 bytes of hex don't fit");
    let kit64: Vec<_> = Settings { view: View::Kit64, ..Settings::default() }.row_choices(WIDE).collect();
    assert_eq!(kit64.len(), 8, "1 to 64, then full");
    let groupings: Vec<_> = Settings::default().grouping_choices(WIDE).collect();
    assert_eq!(groupings, [Grouping::None, Grouping::Every(0), Grouping::Every(1), Grouping::Every(2), Grouping::Every(3)]);
    let narrow: Vec<_> = Settings::default().grouping_choices(6).collect();
    assert_eq!(narrow, [Grouping::None, Grouping::Every(0), Grouping::Every(1)], "a group can't pull a row past the screen");
}

mod instructions {
    use super::*;

    fn in_instructions() -> Settings {
        let mut settings = Settings { row: RowBytes::Power(4), grouping: Grouping::Every(1), ..Settings::default() };
        settings.set_view(View::Instructions);
        settings
    }

    #[test]
    fn the_view_is_a_row_of_4_in_one_group_as_a_number() {
        let settings = in_instructions();
        assert_eq!((settings.view, settings.row, settings.grouping, settings.as_numbers), (View::Instructions, RowBytes::Power(2), Grouping::Every(2), true));
        assert_eq!(settings.row_width(4), 8, "hex, with no gap");
    }

    #[test]
    fn another_view_puts_back_what_was_there() {
        let mut settings = in_instructions();
        settings.set_view(View::Kit64);
        assert_eq!((settings.view, settings.row, settings.grouping, settings.as_numbers), (View::Kit64, RowBytes::Power(4), Grouping::Every(1), false));
        settings.set_row(RowBytes::Power(3));
        settings.set_grouping(Grouping::Every(0));
        assert_eq!((settings.view, settings.row), (View::Kit64, RowBytes::Power(3)), "and only once");
    }

    #[test]
    fn a_row_a_grouping_or_numbers_ends_it_keeping_the_rest_from_before() {
        let mut settings = in_instructions();
        settings.set_row(RowBytes::Power(3));
        assert_eq!((settings.view, settings.row, settings.grouping, settings.as_numbers), (View::Hex, RowBytes::Power(3), Grouping::Every(1), false));
        let mut settings = in_instructions();
        settings.set_grouping(Grouping::Every(3));
        assert_eq!((settings.view, settings.row, settings.grouping, settings.as_numbers), (View::Hex, RowBytes::Power(4), Grouping::Every(3), false));
        let mut settings = in_instructions();
        settings.set_numbers(false);
        assert_eq!((settings.view, settings.row, settings.grouping, settings.as_numbers), (View::Hex, RowBytes::Power(4), Grouping::Every(1), false));
    }

    #[test]
    fn it_is_last_round_the_views() {
        assert_eq!(View::Ascii.next(), View::Instructions);
        assert_eq!(View::Instructions.next(), View::Hex);
        let mut settings = in_instructions();
        settings.set_view(View::Instructions);
        settings.set_view(View::Hex);
        assert_eq!(settings.row, RowBytes::Power(4), "choosing it again forgets nothing");
    }
}
