//! The settings along the top, each a label and its value, with its code while the right
//! trigger's held, and a setting's values below them once it's chosen. Then the number being
//! entered, and the help line.

use core::fmt::Write;

use actions::codes::{Open, BUTTONS};
use actions::device::ByDevice;
use actions::system::Trigger;
use editor::Text;
use memview::settings::{Grouping, Refresh, RowBytes, Settings};
use memview::viewer::{Choice, Entry, Setting, Stage, Viewer, SETTINGS, SHOWN};

use super::{panel, put, ACCENT, BAD, CELL_WIDTH, DIM, ROW_HEIGHT, TEXT_COLOR};
use crate::input;
use crate::scene::button_pictures::{self, Shade};
use crate::scene::digits_chart;
use crate::video::{Color, Framebuffer};

const BAR_ROW: usize = 0;
const CHOICES_ROW: usize = 1;
const ENTRY_ROW: usize = 33;
const HELP_ROW: usize = 35;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const LEFT: usize = CELL_WIDTH;
/// Room before each setting for its code, kept so holding RT moves nothing.
const CODE_CELLS: usize = 2;
const GAP_CELLS: usize = 2;
/// Where the digits' chart goes while a number's entered, on a panel, as it can be over bytes.
const CHART_LEFT: usize = 1000;
const CHART_TOP: usize = 4 * ROW_HEIGHT;
/// A setting's label and its value now, and whether it can be changed.
fn describe(setting: Setting, settings: &Settings) -> (&'static str, Text<16>, bool) {
    let mut value = Text::new();
    let mut usable = true;
    let label = match setting {
        Setting::Row => {
            let _ = match settings.row {
                RowBytes::Power(power) => write!(value, "{}", 1 << power),
                RowBytes::Full => value.write_str("full"),
            };
            "row"
        }
        Setting::Grouping => {
            // The one in use, then the one chosen in brackets while the row's too small for it.
            let _ = match settings.grouping_in_use() {
                Grouping::None => value.write_str("none"),
                Grouping::Every(power) => write!(value, "{}", 1 << power),
            };
            if let (Grouping::Every(power), true) = (settings.grouping, settings.grouping_in_use() != settings.grouping) {
                let _ = write!(value, " ({})", 1 << power);
            }
            "groups"
        }
        Setting::View => {
            let _ = value.write_str(settings.view.name());
            "view"
        }
        Setting::Numbers => {
            usable = settings.numbers_allowed();
            let _ = value.write_str(if settings.as_numbers { "numbers" } else { "stored" });
            "groups as"
        }
        Setting::Vertical => {
            let _ = value.write_str(if settings.bottom_to_top { "up" } else { "down" });
            "rows"
        }
        Setting::Refresh => {
            let _ = value.write_str(if settings.refresh == Refresh::Live { "live" } else { "once" });
            "refresh"
        }
        Setting::Horizontal => {
            let _ = value.write_str(if settings.right_to_left { "right to left" } else { "left to right" });
            "bytes"
        }
    };
    (label, value, usable)
}

fn choice_text(choice: Choice) -> Text<16> {
    let mut text = Text::new();
    let _ = match choice {
        Choice::Row(RowBytes::Power(power)) | Choice::Grouping(Grouping::Every(power)) => write!(text, "{}", 1 << power),
        Choice::Row(RowBytes::Full) => text.write_str("full"),
        Choice::Grouping(Grouping::None) => text.write_str("none"),
        Choice::View(view) => text.write_str(view.name()),
        Choice::NextView => text.write_str("next"),
    };
    text
}

fn picture_top(row: usize) -> usize {
    row * ROW_HEIGHT + (ROW_HEIGHT - button_pictures::PIXELS) / 2
}

pub fn draw(framebuffer: &Framebuffer, viewer: &Viewer, codes: Option<Open>) {
    let open = codes.filter(|open| open.trigger == Trigger::Right);
    let mut left = LEFT;
    let settings_open = open.is_some() && matches!(viewer.stage(), Stage::None | Stage::Toggling);
    for &setting in &SHOWN {
        let (label, value, usable) = describe(setting, &viewer.settings);
        let button = SETTINGS.iter().position(|&each| each == setting).map(|place| BUTTONS[place]);
        if let Some(button) = button.filter(|_| settings_open) {
            button_pictures::draw(framebuffer, left, picture_top(BAR_ROW), button, if usable { Shade::Full } else { Shade::Faded });
        }
        left += CODE_CELLS * CELL_WIDTH;
        put(framebuffer, left, BAR_ROW, label.as_bytes(), DIM);
        left += (label.len() + 1) * CELL_WIDTH;
        let chosen = viewer.stage() == Stage::Values(setting);
        put(framebuffer, left, BAR_ROW, value.as_bytes(), if chosen { ACCENT } else if usable { TEXT_COLOR } else { DIM });
        left += (value.as_bytes().len() + GAP_CELLS) * CELL_WIDTH;
    }
    if let Stage::Values(setting) = viewer.stage() {
        let settings = &viewer.settings;
        let (choices, count) = viewer.choices(setting);
        let mut left = LEFT;
        let offered = choices[..count].iter().enumerate().filter_map(|(index, choice)| choice.map(|choice| (index, choice)));
        for (index, choice) in offered {
            if open.is_some() {
                button_pictures::draw(framebuffer, left, picture_top(CHOICES_ROW), BUTTONS[index], Shade::Full);
            }
            left += CODE_CELLS * CELL_WIDTH;
            let text = choice_text(choice);
            // The one chosen, which for grouping may not be the one in use.
            let current = match choice {
                Choice::Row(row) => row == settings.row,
                Choice::Grouping(grouping) => grouping == settings.grouping,
                Choice::View(view) => view == settings.view,
                Choice::NextView => false,
            };
            let color = if current { ACCENT } else { TEXT_COLOR };
            put(framebuffer, left, CHOICES_ROW, text.as_bytes(), color);
            left += (text.as_bytes().len() + GAP_CELLS) * CELL_WIDTH;
        }
    }
}

/// The number being entered, and the chart of which button is which digit.
pub fn draw_entry(framebuffer: &Framebuffer, viewer: &Viewer) {
    let mut text = Text::<48>::new();
    let number = match viewer.entry() {
        Entry::None => return,
        Entry::Byte(number) => {
            let _ = write!(text, "byte at {:#x}: ", viewer.cursor());
            number
        }
        Entry::Address(number) => {
            let _ = text.write_str("go to ");
            number
        }
    };
    let _ = number.write(&mut text);
    put(framebuffer, LEFT, ENTRY_ROW, text.as_bytes(), if number.fits() { ACCENT } else { BAD });
    panel(framebuffer, CHART_LEFT, CHART_TOP, digits_chart::WIDTH, digits_chart::HEIGHT);
    digits_chart::draw(framebuffer, CHART_LEFT, CHART_TOP, &number);
}

const LOOKING: ByDevice<&[u8]> = ByDevice {
    controller: b"{Pad} moves   {RS} pages   {A} edits   {X} refreshes   hold {LT} to go   hold {RT} for settings   {B} back",
    keyboard: b"arrows move   PgUp/PgDn page   Home/End go to ends   Enter edits   Del refreshes   Backspace back",
};
/// The same, for a viewer that can only be looked at.
const ONLY_LOOKING: ByDevice<&[u8]> = ByDevice {
    controller: b"{Pad} moves   {RS} pages   {X} refreshes   hold {LT} to go   hold {RT} for settings   {B} back",
    keyboard: b"arrows move   PgUp/PgDn page   Home/End go to ends   Del refreshes   Backspace back",
};
const ROWS_OPEN: &[u8] = b"two buttons for a row   {Up}{Up} start   {Down}{Down} end   {Right}{Right} an address   let go of {LT} to cancel";
/// The same, where there are places to go to.
const ROWS_OPEN_WITH_PLACES: &[u8] = b"two buttons for a row   {Up}{Up} start   {Down}{Down} end   {Right}{Right} an address   {Left}{Left} places";
const PLACES_OPEN: &[u8] = b"a place's button goes there   let go of {LT} to cancel";
const BYTES_OPEN: &[u8] = b"now a byte's code, or let go of {LT} to stay on the row";
const SETTINGS_OPEN: &[u8] = b"a setting's button changes it   let go of {RT} to cancel";
const VALUES_OPEN: &[u8] = b"a value's button chooses it, and they stay up to change again   let go of {RT} when done";
/// B is a digit meanwhile; erasing with nothing left to erase gives up, as `actions::number` has it.
const ENTERING: ByDevice<&[u8]> = ByDevice {
    controller: b"enter it in hex   {RB} done   {LB} erases, and with nothing left gives up",
    keyboard: b"type it in hex   Enter done   Backspace erases, and with nothing left gives up",
};

pub fn draw_help(framebuffer: &Framebuffer, viewer: &Viewer, codes: Option<Open>) {
    framebuffer.fill_rect(0, HELP_ROW * ROW_HEIGHT, framebuffer.width, ROW_HEIGHT, HELP_BACKGROUND);
    let device = input::device();
    let help = match (viewer.entry(), codes.map(|open| open.trigger), viewer.stage()) {
        (Entry::Byte(_) | Entry::Address(_), _, _) => ENTERING.get(device),
        (_, Some(Trigger::Left), Stage::Bytes) => BYTES_OPEN,
        (_, Some(Trigger::Left), Stage::Places) => PLACES_OPEN,
        (_, Some(Trigger::Left), _) if !viewer.landmarks().is_empty() => ROWS_OPEN_WITH_PLACES,
        (_, Some(Trigger::Left), _) => ROWS_OPEN,
        (_, Some(Trigger::Right), Stage::Values(_)) => VALUES_OPEN,
        (_, Some(Trigger::Right), _) => SETTINGS_OPEN,
        (_, None, _) if viewer.config.edit => LOOKING.get(device),
        (_, None, _) => ONLY_LOOKING.get(device),
    };
    crate::scene::hint::draw(framebuffer, LEFT, HELP_ROW * ROW_HEIGHT, help, TEXT_COLOR);
}
