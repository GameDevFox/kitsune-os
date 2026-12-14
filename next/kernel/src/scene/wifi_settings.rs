//! The Wi-Fi settings, the user's design ("Wi-Fi settings" in `docs/vision.md`), opened from
//! the system menu's settings page: View, LT, A. It scans at once and lists the networks
//! found, the one saved on the card first, each picked by moving or by its code with LT held.
//! The saved one joins at once; any other asks for its passphrase, typed on the wild menu's
//! codes alone, and is saved once it's joined. The chip is slow, a scan about 3 seconds and a
//! join up to 10, and nothing else runs meanwhile, so what's happening is shown first, and
//! done the frame after.

use core::fmt::Write;

use actions::codes::{Codes, Offers, Open, BUTTONS};
use actions::device::{ByDevice, Device};
use actions::system::Trigger;
use broadcom::join::Failure;
use broadcom::scan::{Network, Security};
use editor::Text;
use gip::Button;
use ::wifi::entry::{Entry, LEAST_BYTES};
use ::wifi::list::{self, List};
use ::wifi::saved::Saved;

use super::about::same;
use super::button_pictures::{self, Shade};
use super::{hint, wild_menu, Next};
use crate::input::{self, Action};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use crate::wifi::{self, MOST_NETWORKS};

/// What this scene is for, in the system button's panel.
pub const ABOUT: ByDevice<&[u8]> = same(b"Wi-Fi: the networks around, and joining one.");

const LEFT: usize = 90;
const TITLE_TOP: usize = 60;
const TITLE_SCALE: usize = 3;
const MESSAGE_TOP: usize = 170;
const FIRST_ROW_TOP: usize = 230;
const ROW: usize = 34;
const CODE_LEFT: usize = 20;
const CODE_STEP: usize = button_pictures::PIXELS + 2;
const POINTER_LEFT: usize = 50;
const GLYPH_WIDTH: usize = 16;
const GLYPH_HEIGHT: usize = 30;
/// After the longest name, 32 characters.
const MARK_LEFT: usize = LEFT + 34 * GLYPH_WIDTH;
/// Under the chart, the network's name, then the passphrase, bigger.
const BELOW_CHART: usize = 20;
const PASSPHRASE_SCALE: usize = 2;
const HELP_LEFT: usize = 16;
const HELP_TOP: usize = 1050;
const HELP_HEIGHT: usize = 30;
const MESSAGE_BYTES: usize = 96;

const ACCENT: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF9A_9A9A;
const HELP_BACKGROUND: Color = 0xFF20_2020;

const LIST_HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} choose   hold {LT} to jump   {A} joins it   {X} scans again   tap {View} to leave",
    keyboard: b"Up/Down choose   Enter joins it   Delete scans again   Esc to leave",
};
const TYPING_HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"two buttons a character   {RB} capitals   {LB} erases   {Menu} joins   tap {View}: back to the list",
    keyboard: b"type it   F3 capitals   Backspace erases   Enter joins   Esc: back to the list",
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Scan,
    /// The network listed there, with the passphrase typed, or if not, the one saved.
    Join { index: usize, typed: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Showing what's about to happen, which is done once it's on the screen.
    Busy { task: Task, shown: bool },
    List,
    /// Typing the passphrase for the network listed there.
    Typing(usize),
}

pub struct WifiSettings {
    stage: Stage,
    found: [Option<Network>; MOST_NETWORKS],
    list: List,
    chosen: usize,
    entry: Entry,
    message: Text<MESSAGE_BYTES>,
    /// The codes as last drawn, if they were.
    codes_shown: Option<Open>,
    /// The bumpers, as of the last frame, so holding one acts once.
    bumpers: [bool; 2],
    /// Whether the chip just kept everything waiting, so what was pressed meanwhile, which
    /// comes next, is dropped rather than done late.
    just_busy: bool,
}

/// A controller's action, back to the button that gave it, for the codes.
fn button(action: Action) -> Option<Button> {
    Some(match action {
        Action::Confirm => Button::A,
        Action::Back => Button::B,
        Action::Delete => Button::X,
        Action::LookUp => Button::Y,
        Action::Up => Button::Up,
        Action::Down => Button::Down,
        Action::Left => Button::Left,
        Action::Right => Button::Right,
        _ => return None,
    })
}

fn name_text(name: &[u8]) -> &str {
    core::str::from_utf8(name).unwrap_or("(not text)")
}

impl WifiSettings {
    pub fn show(framebuffer: &Framebuffer) -> Self {
        let mut scene = Self {
            stage: Stage::Busy { task: Task::Scan, shown: false },
            found: [None; MOST_NETWORKS],
            list: List::new(None, [].into_iter()),
            chosen: 0,
            entry: Entry::new(),
            message: Text::new(),
            codes_shown: None,
            bumpers: [true; 2],
            just_busy: false,
        };
        scene.say(format_args!("Starting the Wi-Fi chip, and scanning..."));
        scene.draw(framebuffer);
        scene
    }

    pub fn offers(&self) -> Offers {
        match self.stage {
            Stage::List => Offers { left: self.list.codes(), ..Offers::NONE },
            _ => Offers { left: Codes::None, ..Offers::NONE },
        }
    }

    /// Whether Leave is its own: while typing, back to the list.
    pub fn keeps_leave(&self) -> bool {
        matches!(self.stage, Stage::Typing(_))
    }

    fn say(&mut self, message: core::fmt::Arguments) {
        self.message = Text::new();
        let _ = self.message.write_fmt(message);
    }

    fn busy(&mut self, framebuffer: &Framebuffer, task: Task) {
        self.stage = Stage::Busy { task, shown: false };
        self.draw(framebuffer);
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        if core::mem::take(&mut self.just_busy) {
            self.bumpers = [true; 2];
            return Next::Stay;
        }
        match self.stage {
            Stage::Busy { task, shown: false } => self.stage = Stage::Busy { task, shown: true },
            Stage::Busy { task, shown: true } => {
                self.run(task);
                self.just_busy = true;
                self.draw(framebuffer);
            }
            Stage::List => self.list_frame(framebuffer, actions),
            Stage::Typing(index) => self.typing_frame(framebuffer, actions, index),
        }
        Next::Stay
    }

    fn list_frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) {
        let before = self.chosen;
        let count = self.list.len();
        for &action in actions {
            match action {
                Action::Up if count > 0 => self.chosen = (self.chosen + count - 1) % count,
                Action::Down if count > 0 => self.chosen = (self.chosen + 1) % count,
                Action::Confirm if count > 0 => return self.choose(framebuffer, self.chosen),
                Action::Trigger(code) if usize::from(code) < count => return self.choose(framebuffer, usize::from(code)),
                Action::Delete => {
                    self.say(format_args!("Scanning..."));
                    return self.busy(framebuffer, Task::Scan);
                }
                _ => {}
            }
        }
        if self.chosen != before || input::codes() != self.codes_shown {
            self.draw(framebuffer);
        }
    }

    /// Joins the network listed at `index` if it's saved, or asks for its passphrase.
    fn choose(&mut self, framebuffer: &Framebuffer, index: usize) {
        self.chosen = index;
        let Some(listed) = self.list.get(index) else { return };
        let name = *listed;
        if listed.saved {
            self.say(format_args!("Joining {}...", name_text(name.name())));
            return self.busy(framebuffer, Task::Join { index, typed: false });
        }
        self.entry = Entry::new();
        self.message = Text::new();
        self.bumpers = [true; 2];
        self.stage = Stage::Typing(index);
        self.draw(framebuffer);
    }

    fn typing_frame(&mut self, framebuffer: &Framebuffer, actions: &[Action], index: usize) {
        let before = (self.entry.passphrase().len(), self.entry.capitals(), self.entry.shown());
        let keyboard = input::device() == Device::Keyboard;
        let pad = input::pad();
        let held = |bumper| pad.is_some_and(|pad| pad.buttons.held(bumper));
        let [lb, rb] = [held(Button::LeftBumper), held(Button::RightBumper)];
        if lb && !self.bumpers[0] {
            self.entry.erase();
        }
        if rb && !self.bumpers[1] {
            self.entry.toggle_capitals();
        }
        self.bumpers = [lb, rb];
        for &action in actions {
            match action {
                Action::Leave => {
                    self.stage = Stage::List;
                    self.message = Text::new();
                    return self.draw(framebuffer);
                }
                Action::Run | Action::Confirm if keyboard || action == Action::Run => return self.join_typed(framebuffer, index),
                Action::ChangeCase => self.entry.toggle_capitals(),
                Action::Back if keyboard => self.entry.erase(),
                _ if keyboard => {
                    if let Some(character) = action.typed() {
                        self.entry.typed(character);
                    }
                }
                _ => {
                    if let Some(button) = button(action) {
                        self.entry.press(button);
                    }
                }
            }
        }
        if (self.entry.passphrase().len(), self.entry.capitals(), self.entry.shown()) != before {
            self.draw(framebuffer);
        }
    }

    fn join_typed(&mut self, framebuffer: &Framebuffer, index: usize) {
        if !self.entry.complete() {
            self.say(format_args!("A WPA2 passphrase is at least {} characters.", LEAST_BYTES));
            return self.draw(framebuffer);
        }
        let Some(listed) = self.list.get(index).copied() else { return };
        self.say(format_args!("Joining {}...", name_text(listed.name())));
        self.busy(framebuffer, Task::Join { index, typed: true });
    }

    /// Does what was shown as about to happen, which takes seconds.
    fn run(&mut self, task: Task) {
        self.stage = Stage::List;
        let Some(radio) = wifi::radio() else {
            return self.say(format_args!("The Wi-Fi chip didn't start: the checks say why. {{X}} tries again."));
        };
        match task {
            Task::Scan => match radio.scan() {
                Ok(networks) => {
                    // Only WPA2 can be joined so far.
                    self.found = networks.found.map(|found| found.filter(|network| network.security == Security::Wpa2));
                    self.message = Text::new();
                }
                Err(failure) => self.say(format_args!("The scan failed: {failure}.")),
            },
            Task::Join { index, typed } => {
                let Some(listed) = self.list.get(index).copied() else { return };
                let name = listed.name();
                let saved = if typed { Saved::new(name, self.entry.passphrase()) } else { wifi::saved().ok().flatten() };
                let Some(network) = saved else {
                    return self.say(format_args!("The saved network's file isn't one."));
                };
                match radio.join(name, network.passphrase()) {
                    Ok(()) if typed => match wifi::save(&network) {
                        Ok(()) => self.say(format_args!("Joined {}, and saved it.", name_text(name))),
                        Err(error) => self.say(format_args!("Joined {}, but saving it failed: {error:?}.", name_text(name))),
                    },
                    Ok(()) => self.say(format_args!("Joined {}.", name_text(name))),
                    Err(Failure::WrongPassphrase) => {
                        self.say(format_args!("{} said the passphrase was wrong.", name_text(name)));
                        self.stage = Stage::Typing(index);
                        if !typed {
                            self.entry = Entry::new();
                        }
                    }
                    Err(Failure::NotFound) => self.say(format_args!("{} wasn't found.", name_text(name))),
                    Err(failure) => self.say(format_args!("Joining failed: {failure:?}.")),
                }
            }
        }
        self.relist();
    }

    /// Lists the saved network first, then those found.
    fn relist(&mut self) {
        let saved = wifi::saved().ok().flatten();
        let chosen = self.list.get(self.chosen).copied();
        self.list = List::new(saved.as_ref().map(|saved| saved.ssid()), self.found.iter().flatten().map(|network| network.ssid()));
        // Stay on the same network, if it's still there.
        self.chosen = chosen.and_then(|chosen| self.list.names().position(|listed| listed.name() == chosen.name())).unwrap_or(0);
        if let Stage::Typing(_) = self.stage {
            self.stage = Stage::Typing(self.chosen);
        }
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        self.codes_shown = input::codes();
        let codes = self.codes_shown.filter(|open| open.trigger == Trigger::Left);
        framebuffer.fill(BLACK);
        let device = input::device();
        match self.stage {
            Stage::Typing(index) => self.draw_typing(framebuffer, index),
            _ => {
                text::draw_scaled(framebuffer, LEFT, TITLE_TOP, TITLE_SCALE, b"Wi-Fi", ACCENT);
                hint::draw(framebuffer, LEFT, MESSAGE_TOP, self.message.as_bytes(), TEXT_COLOR);
                if self.stage == Stage::List {
                    self.draw_list(framebuffer, codes.map(|open| open.first));
                }
            }
        }
        let help = if matches!(self.stage, Stage::Typing(_)) { TYPING_HELP } else { LIST_HELP };
        framebuffer.fill_rect(0, HELP_TOP, framebuffer.width, HELP_HEIGHT, HELP_BACKGROUND);
        hint::draw(framebuffer, HELP_LEFT, HELP_TOP, help.get(device), TEXT_COLOR);
    }

    /// The list, each with its code while LT's held, `first` its first button once pressed.
    fn draw_list(&self, framebuffer: &Framebuffer, codes: Option<Option<usize>>) {
        let joined = wifi::running().and_then(|radio| radio.joined());
        if self.list.is_empty() {
            text::draw_scaled(framebuffer, LEFT, FIRST_ROW_TOP, 1, b"No WPA2 networks found.", DIM);
        }
        for (index, listed) in self.list.names().enumerate() {
            let top = FIRST_ROW_TOP + index * ROW;
            let chosen = index == self.chosen;
            let mut color = if chosen { ACCENT } else { TEXT_COLOR };
            match codes {
                Some(first) => {
                    let buttons = list::code(index);
                    let faded = first.is_some_and(|first| first != buttons[0]);
                    let shade = if faded { Shade::Faded } else { Shade::Full };
                    if faded {
                        color = DIM;
                    }
                    let picture_top = top + (GLYPH_HEIGHT - button_pictures::PIXELS) / 2;
                    for (step, &place) in buttons.iter().enumerate() {
                        button_pictures::draw(framebuffer, CODE_LEFT + step * CODE_STEP, picture_top, BUTTONS[place], shade);
                    }
                }
                None if chosen => text::draw_scaled(framebuffer, POINTER_LEFT, top, 1, b">", ACCENT),
                None => {}
            }
            text::draw_scaled(framebuffer, LEFT, top, 1, listed.name(), color);
            let mark: &[u8] = match (joined == Some(listed.name()), listed.saved) {
                (true, _) => b"joined",
                (false, true) => b"saved",
                (false, false) => b"",
            };
            text::draw_scaled(framebuffer, MARK_LEFT, top, 1, mark, DIM);
        }
    }

    fn draw_typing(&self, framebuffer: &Framebuffer, index: usize) {
        wild_menu::draw(framebuffer, self.entry.shown(), wild_menu::WIDE, framebuffer.width, self.entry.capitals());
        let name = self.list.get(index).map_or(&b""[..], |listed| listed.name());
        let mut top = wild_menu::bottom(wild_menu::WIDE) + BELOW_CHART;
        let mut heading = Text::<MESSAGE_BYTES>::new();
        let _ = write!(heading, "The passphrase for {}, capitals {}:", name_text(name), if self.entry.capitals() { "on" } else { "off" });
        text::draw_scaled(framebuffer, LEFT, top, 1, heading.as_bytes(), DIM);
        top += ROW;
        text::draw_scaled(framebuffer, LEFT, top, PASSPHRASE_SCALE, self.entry.passphrase(), ACCENT);
        top += PASSPHRASE_SCALE * ROW;
        hint::draw(framebuffer, LEFT, top, self.message.as_bytes(), TEXT_COLOR);
    }
}
