use actions::codes::{two, Codes};
use actions::digits::Digits;
use actions::system::Trigger;
use actions::Action;
use memview::layout::Geometry;
use memview::settings::{Grouping, Refresh, RowBytes, Settings, View};
use memview::viewer::{Entry, Outcome, Setting, Stage, Viewer, SETTINGS};
use memview::{Config, Kind, Memory, Range, Space};

/// A program's view: code that can't be written, nothing, then memory.
struct Fake {
    bytes: Vec<u8>,
}

const CODE_END: u64 = 0x1000;
const MEMORY: u64 = 0x8000;
const END: u64 = 0xc000;
const SCREEN: Geometry = Geometry { columns: 110, rows: 32 };

impl Memory for Fake {
    fn kind(&self, address: u64) -> Kind {
        match address {
            ..CODE_END => Kind::ReadOnly,
            MEMORY.. => Kind::Ram,
            _ => Kind::Nothing,
        }
    }
    fn read(&self, address: u64) -> Option<u8> {
        (self.kind(address) != Kind::Nothing).then(|| self.bytes[address as usize])
    }
    fn write(&mut self, address: u64, value: u8) -> bool {
        let ok = self.kind(address) == Kind::Ram;
        if ok {
            self.bytes[address as usize] = value;
        }
        ok
    }
}

fn fake() -> Fake {
    Fake { bytes: vec![0; END as usize] }
}

/// Most of these were worked out at 8 bytes a row, the default until 2026-12-11.
fn eight() -> Settings {
    Settings { row: RowBytes::Power(3), ..Settings::default() }
}

fn viewer(start: u64) -> Viewer {
    Viewer::with_settings(Config { space: Space::Program, range: Range { first: 0, end: END }, start, edit: true }, eight(), SCREEN)
}

fn act(viewer: &mut Viewer, actions: &[Action]) -> Outcome {
    let mut memory = fake();
    actions.iter().fold(Outcome::Unchanged, |_, &action| viewer.act(action, &mut memory))
}

/// The row code for line `line`, from `editor::rows`: four to a first button.
fn line(line: usize) -> Action {
    Action::Trigger(two(line / 4, line % 4))
}

fn setting(setting: Setting) -> Action {
    Action::Command(SETTINGS.iter().position(|&each| each == setting).unwrap() as u8)
}

#[test]
fn it_opens_on_its_start_with_that_row_showing() {
    let opened = viewer(0x8000);
    assert_eq!(opened.cursor(), 0x8000);
    assert_eq!(opened.top(), 0x8000 / 8);
    let past = viewer(0xffff);
    assert_eq!(past.cursor(), END - 1, "kept within the range");
    assert_eq!(past.top(), (END / 8) as usize - 32, "the last screen");
}

#[test]
fn the_dpad_moves_a_byte_or_a_row_on_the_screen() {
    let mut moving = viewer(0x8000);
    act(&mut moving, &[Action::Down, Action::Right, Action::Right]);
    assert_eq!(moving.cursor(), 0x800a);
    act(&mut moving, &[Action::Up, Action::Left]);
    assert_eq!(moving.cursor(), 0x8001);
    act(&mut moving, &[Action::Left, Action::Left]);
    assert_eq!(moving.cursor(), 0x8000, "stopping at the row's start");
}

#[test]
fn turned_around_the_dpad_still_follows_the_screen() {
    let mut up = viewer(0x8000);
    up.settings.bottom_to_top = true;
    act(&mut up, &[Action::Down]);
    assert_eq!(up.cursor(), 0x7ff8, "down the screen is back in memory");
    let mut left = viewer(0x8000);
    left.settings.right_to_left = true;
    act(&mut left, &[Action::Left]);
    assert_eq!(left.cursor(), 0x8001, "the left of the screen is further on");
}

#[test]
fn the_sticks_page_and_go_to_a_group_then_a_row_edge() {
    let mut paging = viewer(0x8000);
    act(&mut paging, &[Action::PageDown]);
    assert_eq!((paging.cursor(), paging.top()), (0x8100, 0x8100 / 8 - 31));
    let mut edges = viewer(0x8006);
    act(&mut edges, &[Action::Home]);
    assert_eq!(edges.cursor(), 0x8004, "the group's start");
    act(&mut edges, &[Action::Home]);
    assert_eq!(edges.cursor(), 0x8000, "then the row's");
    act(&mut edges, &[Action::End]);
    assert_eq!(edges.cursor(), 0x8003);
    act(&mut edges, &[Action::End]);
    assert_eq!(edges.cursor(), 0x8007);
}

#[test]
fn a_row_code_keeps_the_place_and_follows_on_to_codes_for_its_bytes() {
    let mut picking = viewer(0x8003);
    let top = picking.top() as u64 * 8;
    assert_eq!(picking.offers().follow_on, None);
    act(&mut picking, &[line(5)]);
    assert_eq!(picking.cursor(), top + 5 * 8 + 3);
    assert_eq!(picking.stage(), Stage::Bytes);
    let offers = picking.offers();
    assert_eq!((offers.left, offers.follow_on), (Codes::One(8), Some(Trigger::Left)));
    act(&mut picking, &[Action::Trigger(6)]);
    assert_eq!((picking.cursor(), picking.stage()), (top + 5 * 8 + 6, Stage::None));
}

#[test]
fn narrow_bytes_have_codes_on_every_other_one_and_wide_rows_two_buttons() {
    let mut narrow = viewer(0x8000);
    narrow.settings.view = View::Kit64;
    narrow.settings.set_row(RowBytes::Power(5));
    act(&mut narrow, &[line(0)]);
    assert_eq!(narrow.offers().left, Codes::Two([0xff, 0xff, 0, 0, 0, 0, 0, 0]), "16 of 32");
    act(&mut narrow, &[Action::Trigger(two(1, 2))]);
    assert_eq!(narrow.cursor() % 32, 20, "the 11th code, every other byte");
}

#[test]
fn letting_go_ends_the_second_stage() {
    let mut picking = viewer(0x8000);
    act(&mut picking, &[line(1)]);
    assert!(!picking.triggers_held(true, false));
    assert!(picking.triggers_held(false, false));
    assert_eq!(picking.stage(), Stage::None);
}

#[test]
fn a_direction_twice_goes_to_the_start_the_end_or_an_address() {
    let mut going = viewer(0x8000);
    act(&mut going, &[Action::Trigger(two(5, 5))]);
    assert_eq!(going.cursor(), END - 1);
    act(&mut going, &[Action::Trigger(two(4, 4))]);
    assert_eq!((going.cursor(), going.top()), (0, 0));
    act(&mut going, &[Action::Trigger(two(7, 7))]);
    assert!(matches!(going.entry(), Entry::Address(_)));
    assert_eq!(going.offers().digits, Digits::Open);
    act(&mut going, &[Action::Char(b'9'), Action::Char(b'1'), Action::Char(b'2'), Action::Char(b'3')]);
    assert_eq!((going.cursor(), going.entry()), (0x9123, Entry::None));
}

#[test]
fn an_address_outside_the_range_is_not_gone_to() {
    let mut going = viewer(0x8000);
    act(&mut going, &[Action::Trigger(two(7, 7)), Action::Char(b'c'), Action::Char(b'0'), Action::Char(b'0'), Action::Char(b'0'), Action::Confirm]);
    assert_eq!(going.cursor(), 0x8000);
    assert!(matches!(going.entry(), Entry::Address(_)), "it can't be finished");
}

#[test]
fn settings_with_two_values_flip_and_others_offer_theirs() {
    let mut setting_up = viewer(0x8000);
    act(&mut setting_up, &[setting(Setting::Vertical), setting(Setting::Horizontal), setting(Setting::Refresh), setting(Setting::Numbers)]);
    let settings = setting_up.settings;
    assert_eq!((settings.bottom_to_top, settings.right_to_left, settings.refresh, settings.as_numbers), (true, true, Refresh::Once, true));
    assert_eq!(setting_up.stage(), Stage::Toggling, "the settings stay open for more");
    act(&mut setting_up, &[setting(Setting::Grouping)]);
    assert_eq!(setting_up.stage(), Stage::Values(Setting::Grouping));
    assert_eq!((setting_up.offers().right, setting_up.offers().follow_on), (Codes::One(5), Some(Trigger::Right)));
    act(&mut setting_up, &[Action::Command(0)]);
    assert_eq!(setting_up.settings.grouping, Grouping::None);
    assert!(!setting_up.settings.as_numbers, "with no grouping there's no number to show");
    setting_up.triggers_held(false, false);
    act(&mut setting_up, &[setting(Setting::Numbers)]);
    assert!(!setting_up.settings.as_numbers, "and it can't be turned on");
}

#[test]
fn choosing_a_row_size_or_a_view() {
    let mut setting_up = viewer(0x8000);
    act(&mut setting_up, &[setting(Setting::Row), Action::Command(4)]);
    assert_eq!(setting_up.settings.row, RowBytes::Power(4));
    setting_up.triggers_held(false, false);
    act(&mut setting_up, &[setting(Setting::View), Action::Command(1)]);
    assert_eq!(setting_up.settings.view, View::Kit64);
    setting_up.triggers_held(false, false);
    act(&mut setting_up, &[setting(Setting::Row), Action::Command(7)]);
    assert_eq!(setting_up.settings.row, RowBytes::Full, "Kit64 offers 1 to 64 and full");
}

#[test]
fn values_stay_up_while_rt_is_held_to_swap_between() {
    let mut swapping = viewer(0x8000);
    act(&mut swapping, &[setting(Setting::Row), Action::Command(4), Action::Command(2)]);
    assert_eq!((swapping.settings.row, swapping.stage()), (RowBytes::Power(2), Stage::Values(Setting::Row)));
    assert!(!swapping.triggers_held(false, true));
    assert!(swapping.triggers_held(false, false));
    act(&mut swapping, &[setting(Setting::Grouping), Action::Command(0), Action::Command(3)]);
    assert_eq!((swapping.settings.grouping, swapping.stage()), (Grouping::Every(2), Stage::Values(Setting::Grouping)));
}

#[test]
fn views_are_a_b_and_y_and_x_goes_to_the_next() {
    use memview::viewer::Choice;
    let mut viewing = viewer(0x8000);
    act(&mut viewing, &[setting(Setting::View)]);
    let (choices, count) = viewing.choices(Setting::View);
    assert_eq!(&choices[..count], [Some(Choice::View(View::Hex)), Some(Choice::View(View::Kit64)), Some(Choice::NextView), Some(Choice::View(View::Ascii)), Some(Choice::View(View::Instructions))]);
    act(&mut viewing, &[Action::Command(3)]);
    assert_eq!(viewing.settings.view, View::Ascii, "Y");
    act(&mut viewing, &[Action::Command(2)]);
    assert_eq!(viewing.settings.view, View::Instructions, "X, the next");
    assert_eq!(viewing.layout().bytes, 4, "which sets its row");
    act(&mut viewing, &[Action::Command(2)]);
    assert_eq!((viewing.settings.view, viewing.layout().bytes), (View::Hex, 8), "round to the first, the row put back");
    act(&mut viewing, &[Action::Command(2), Action::Command(2)]);
    assert_eq!((viewing.settings.view, viewing.stage()), (View::Ascii, Stage::Values(Setting::View)), "again and again");
    act(&mut viewing, &[Action::Command(4)]);
    assert_eq!((viewing.settings.view, viewing.layout().bytes), (View::Instructions, 4), "Up");
    viewing.triggers_held(false, false);
    act(&mut viewing, &[setting(Setting::Numbers)]);
    assert_eq!((viewing.settings.view, viewing.layout().bytes, viewing.settings.as_numbers), (View::Ascii, 8, false), "numbers ends it");
}

#[test]
fn a_or_typing_writes_a_byte_where_it_can_and_moves_on() {
    let mut memory = fake();
    let mut editing = viewer(0x8000);
    for action in [Action::Confirm, Action::Char(b'4'), Action::Char(b'2')] {
        editing.act(action, &mut memory);
    }
    assert_eq!((memory.bytes[0x8000], editing.cursor(), editing.entry()), (0x42, 0x8001, Entry::None));
    let mut code = viewer(0x10);
    assert_eq!(code.act(Action::Confirm, &mut memory), Outcome::Unchanged, "the program's code is the editor's");
    let mut looking = Viewer::with_settings(Config { edit: false, ..code.config }, eight(), SCREEN);
    looking.act(Action::Down, &mut memory);
    assert_eq!(looking.act(Action::Confirm, &mut memory), Outcome::Unchanged);
    let mut ram = Viewer::with_settings(Config { edit: false, start: 0x8000, ..code.config }, eight(), SCREEN);
    assert_eq!(ram.act(Action::Confirm, &mut memory), Outcome::Unchanged, "not even memory, unless editing's on");
}

#[test]
fn x_refreshes_b_leaves_and_once_reads_only_when_asked() {
    let mut viewing = viewer(0x8000);
    assert_eq!((act(&mut viewing, &[Action::Delete]), act(&mut viewing, &[Action::Back])), (Outcome::Refresh, Outcome::Leave));
    assert!(viewing.live(false));
    viewing.settings.refresh = Refresh::Once;
    assert!(!viewing.live(false));
    assert!(viewing.live(true), "holding X is live while it's held");
}

#[test]
fn a_new_row_size_keeps_the_same_memory_in_view() {
    let mut resizing = viewer(0x9000);
    act(&mut resizing, &[setting(Setting::Row), Action::Command(5)]);
    let layout = resizing.layout();
    assert_eq!(layout.bytes, 32);
    let first = layout.row_address(resizing.top());
    assert!(first <= 0x9000 && 0x9000 < first + 32 * 32, "{first:#x}");
    assert_eq!(resizing.showing(), 32);
}

#[test]
fn past_eight_choices_the_smallest_go() {
    let mut wide = Viewer::new(Config { space: Space::Program, range: Range { first: 0, end: END }, start: 0x8000, edit: true }, Geometry { columns: 300, rows: 32 });
    wide.settings.view = View::Kit64;
    act(&mut wide, &[setting(Setting::Row)]);
    let (choices, count) = wide.choices(Setting::Row);
    assert_eq!(count, 8);
    assert_eq!(choices[0], Some(memview::viewer::Choice::Row(RowBytes::Power(1))), "1 byte is dropped for 128");
    assert_eq!(choices[7], Some(memview::viewer::Choice::Row(RowBytes::Full)));
}

#[test]
fn typing_at_a_rows_end_carries_on_to_the_next_row() {
    let mut memory = fake();
    let mut typing = viewer(0x8007);
    for action in [Action::Confirm, Action::Char(b'8'), Action::Char(b'0'), Action::Confirm, Action::Char(b'f'), Action::Char(b'f')] {
        typing.act(action, &mut memory);
    }
    assert_eq!((memory.bytes[0x8007], memory.bytes[0x8008], typing.cursor()), (0x80, 0xff, 0x8009));
    let mut last = viewer(END - 1);
    for action in [Action::Confirm, Action::Char(b'1'), Action::Char(b'2')] {
        last.act(action, &mut memory);
    }
    assert_eq!((memory.bytes[(END - 1) as usize], last.cursor()), (0x12, END - 1), "nowhere to go past the end");
}

#[test]
fn a_second_stages_codes_show_before_the_controller_reopens_them() {
    use actions::codes::Open;
    let mut picking = viewer(0x8000);
    assert_eq!(picking.codes_shown(None, false, true), None, "nothing chosen yet");
    let reported = Some(Open { trigger: Trigger::Right, first: None });
    assert_eq!(picking.codes_shown(reported, false, true), reported, "reported as they are");
    act(&mut picking, &[setting(Setting::View)]);
    assert_eq!(picking.codes_shown(None, false, true), reported, "the values', at once");
    assert_eq!(picking.codes_shown(None, true, false), None, "only while its own trigger's held");
    let mut rows = viewer(0x8000);
    act(&mut rows, &[line(1)]);
    assert_eq!(rows.codes_shown(None, true, false), Some(Open { trigger: Trigger::Left, first: None }), "the bytes'");
    let half = Some(Open { trigger: Trigger::Left, first: Some(1) });
    assert_eq!(rows.codes_shown(half, true, false), half, "with a first button pressed");
}

#[test]
fn toggles_keep_the_settings_open_while_rt_is_held() {
    use actions::codes::Open;
    let mut toggling = viewer(0x8000);
    act(&mut toggling, &[setting(Setting::Vertical)]);
    assert!(toggling.settings.bottom_to_top);
    assert_eq!(toggling.stage(), Stage::Toggling);
    assert_eq!((toggling.offers().right, toggling.offers().follow_on), (Codes::One(SETTINGS.len()), Some(Trigger::Right)));
    assert_eq!(toggling.codes_shown(None, false, true), Some(Open { trigger: Trigger::Right, first: None }), "shown at once, too");
    act(&mut toggling, &[setting(Setting::Vertical), setting(Setting::Horizontal), setting(Setting::Refresh)]);
    assert_eq!((toggling.settings.bottom_to_top, toggling.settings.right_to_left, toggling.settings.refresh), (false, true, Refresh::Once), "again and again, and others");
    assert!(!toggling.triggers_held(false, true));
    act(&mut toggling, &[setting(Setting::View)]);
    assert_eq!(toggling.stage(), Stage::Values(Setting::View), "one with values still opens them");
    let mut letting_go = viewer(0x8000);
    act(&mut letting_go, &[setting(Setting::Vertical)]);
    assert!(letting_go.triggers_held(false, false));
    assert_eq!(letting_go.stage(), Stage::None);
    let mut values = viewer(0x8000);
    act(&mut values, &[setting(Setting::View), Action::Command(1)]);
    assert_eq!(values.stage(), Stage::Values(Setting::View), "a value keeps its setting's values up");
}

#[test]
fn refresh_is_shown_last_and_every_setting_once() {
    use memview::viewer::SHOWN;
    assert_eq!(SHOWN.last(), Some(&Setting::Refresh));
    assert!(SETTINGS.iter().all(|setting| SHOWN.iter().filter(|&shown| shown == setting).count() == 1));
}

mod places {
    use super::*;
    use actions::codes::Open;
    use memview::viewer::Landmark;

    const LEFT_LEFT: u8 = 6 * 8 + 6;
    const PLACES: [Landmark; 3] = [Landmark { name: "code", address: 0x40 }, Landmark { name: "memory", address: 0x8123 }, Landmark { name: "far", address: 0xffff_0000 }];

    fn with_places() -> Viewer {
        viewer(0x8000).with_landmarks(&PLACES)
    }

    #[test]
    fn left_left_opens_the_places_only_where_there_are_some() {
        let Codes::Two(firsts) = viewer(0x8000).offers().left else { panic!("rows' codes") };
        assert_eq!(firsts[6] & 1 << 6, 0, "none, so Left Left stays free");
        let mut going = with_places();
        assert_eq!(going.landmarks().len(), 2, "one outside the range is left out");
        let Codes::Two(firsts) = going.offers().left else { panic!("rows' codes") };
        assert_ne!(firsts[6] & 1 << 6, 0);
        act(&mut going, &[Action::Trigger(LEFT_LEFT)]);
        assert_eq!(going.stage(), Stage::Places);
        assert_eq!((going.offers().left, going.offers().follow_on), (Codes::One(2), Some(Trigger::Left)));
        assert_eq!(going.codes_shown(None, true, false), Some(Open { trigger: Trigger::Left, first: None }), "shown at once");
    }

    #[test]
    fn a_places_code_goes_there() {
        let mut going = with_places();
        act(&mut going, &[Action::Trigger(LEFT_LEFT), Action::Trigger(1)]);
        assert_eq!((going.cursor(), going.stage()), (0x8123, Stage::None));
        assert!((going.top()..going.top() + 32).contains(&(0x8123 / 8)), "brought into view");
        act(&mut going, &[Action::Trigger(LEFT_LEFT), Action::Trigger(0)]);
        assert_eq!(going.cursor(), 0x40);
    }

    #[test]
    fn letting_go_of_lt_leaves_them() {
        let mut going = with_places();
        act(&mut going, &[Action::Trigger(LEFT_LEFT)]);
        assert!(!going.triggers_held(true, false));
        assert!(going.triggers_held(false, false));
        assert_eq!((going.stage(), going.cursor()), (Stage::None, 0x8000));
    }
}
