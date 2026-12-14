//! What's on the screen: one scene at a time, as "The screen: scenes" in `docs/vision.md`
//! describes. The main loop here gives the active scene each frame's keys and lets it draw
//! on the hidden buffer, then flips, as `display` explains, so no scene tears. A scene asks
//! to switch by returning which scene comes next, and the switch happens between frames.
//!
//! Waiting out uploads and transfers, the network's news, the integrity checks, and two
//! developer's commands, running the checks and printing the device tree, are the loop's,
//! whichever scene is showing. So is the system button, whose panel covers part of the scene
//! while it waits: see "View: the system button" in `docs/vision.md`. The page's other commands, and new images, go to the scene.

mod about;
mod active;
mod assembly;
mod bubble;
mod button_pictures;
mod console_scene;
mod digits_chart;
mod explain;
mod headless;
mod hint;
mod hold_bar;
mod level;
mod level_icons;
mod levels_legend;
mod levels_list;
mod memory;
mod menu;
mod playground;
mod programs;
mod reference_page;
mod system_panel;
pub mod title;
mod wild_menu;
mod word_editor;
mod word_view;
mod explorer_view;
mod wifi_settings;
mod worlds_menu;

use actions::codes::Offers;
use protocol::Command;

use crate::assets::Assets;
use crate::input::{self, Action, Event};
use crate::video::Framebuffer;
use crate::{board, checks, console, den, devices, display, net, integrity, upload, usb, watchdog, wifi};
use active::Scene;
use assembly::Assembly;
use editor::programs::Kind;
use editor::source::Source;
use console_scene::Console;
use explain::Explanation;
use memory::MemoryViewer;
use level::LevelScene;
use levels_list::LevelsList;
use menu::Menu;
use playground::Playground;
use programs::Programs;
use reference_page::ReferencePage;
pub use headless::run_without_screen;
pub use scenes::{Next, Which};
use scenes::Stack;
use system_panel::{Shown, SystemPanel};
use title::Title;
use word_editor::WordEditor;

pub const FRAMES_PER_SECOND: u32 = 60;
const MICROSECONDS_PER_SECOND: u32 = 1_000_000;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;
const KILOBYTE: u32 = 1024;
/// Rounded to the nearest microsecond.
const FRAME_MICROSECONDS: u32 = (MICROSECONDS_PER_SECOND + FRAMES_PER_SECOND / 2) / FRAMES_PER_SECOND;
/// Actions handed to a scene in one frame: more than anyone types in one.
const ACTIONS_PER_FRAME: usize = 32;

/// What came in since the last frame.
struct Taken {
    /// How many actions there are for the scene, as many as fit.
    count: usize,
    /// The newest for the system, if any.
    system: Option<Action>,
    /// The scene a message asked for, after all of those.
    replace: Option<Which>,
}

fn take_events(actions: &mut [Action; ACTIONS_PER_FRAME]) -> Taken {
    let mut taken = Taken { count: 0, system: None, replace: None };
    while taken.count < ACTIONS_PER_FRAME {
        match input::take() {
            None => break,
            // What follows is for the new scene, from its first frame.
            Some(Event::Replace(which)) => {
                taken.replace = Some(which);
                break;
            }
            Some(Event::Action(action)) if action.is_system() => taken.system = Some(action),
            Some(Event::Action(action)) => {
                actions[taken.count] = action;
                taken.count += 1;
            }
        }
    }
    taken
}

/// Shows the system button's panel over the scene, or takes it away. Returns whether it's
/// showing, and so the scene should wait.
fn cover_scene(panel: &mut SystemPanel, scene: &Scene, framebuffer: &Framebuffer, can_leave: bool) -> bool {
    match input::system_panel() {
        Some((wanted, device)) => {
            if !panel.is_shown() {
                scene.cover(framebuffer);
            }
            panel.show(framebuffer, wanted, device, Shown { about: scene.about().get(device), explains: scene.explained().is_some(), can_leave });
            true
        }
        None => {
            uncover_scene(panel, scene, framebuffer);
            false
        }
    }
}

/// Takes the system button's panel away, if it's showing, as before anything else draws.
/// If it's still wanted, the next frame shows it again.
fn uncover_scene(panel: &mut SystemPanel, scene: &Scene, framebuffer: &Framebuffer) {
    if panel.is_shown() {
        panel.hide(framebuffer);
        scene.uncover(framebuffer);
    }
}

/// Runs scenes forever, starting with `first`, handling input between frames. The pictures
/// scenes draw, and the voice, come from `assets`.
pub fn run(framebuffer: &Framebuffer, assets: &mut Option<Assets>, first: Which) -> ! {
    display::match_hidden();
    let mut scene = Scene::show(first, &display::back(framebuffer), assets);
    let mut frame_start = board::microseconds();
    let mut actions = [Action::Confirm; ACTIONS_PER_FRAME];
    let mut stack = Stack::new(first);
    let mut panel = SystemPanel::new();

    loop {
        // Nothing but input gets attention during an upload or a transfer, so that no bytes
        // get lost and the host hears back quickly.
        while upload::is_active() || net::transfer_active() {
            console::echo_pending_input();
            upload::give_up_if_stalled();
            frame_start = board::microseconds();
        }
        let back = display::back(framebuffer);
        input::set_offers(scene.offers());
        let Taken { count, system, replace } = take_events(&mut actions);
        let mut next = if cover_scene(&mut panel, &scene, &back, stack.can_leave()) {
            // The scene waits, and gets none of the input meanwhile.
            let _ = console::take_mouse();
            Next::Stay
        } else {
            // First, so that a scene this frame opens is for the device that opened it.
            let device_changed = input::catch_up_device();
            let keeps_leave = matches!(&scene, Scene::Words(words) if words.keeps_leave()) || matches!(&scene, Scene::Wifi(settings) if settings.keeps_leave());
            let next = scene.frame(&back, assets, &actions[..count]);
            if device_changed && next == Next::Stay {
                scene.change_device(&back);
            }
            // Leaving is the loop's, not each scene's: Escape, or a tap of View.
            // The bottom scene can't be left, so a tap there does nothing.
            // The word editor keeps it in word entry, as its way back to moving, and the Wi-Fi
            // settings while a passphrase is typed, back to the list.
            let leaving = actions[..count].contains(&Action::Leave) && stack.can_leave() && !keeps_leave;
            if leaving && next == Next::Stay { Next::Pop } else { next }
        };
        match system {
            Some(Action::MainMenu) => next = Next::MainMenu,
            Some(Action::Diagnostics) => next = Next::Push(Which::Checks),
            Some(Action::Playground) => next = Next::Push(Which::Playground),
            Some(Action::WifiSettings) => next = Next::Push(Which::Wifi),
            Some(Action::Explain) => next = scene.explained().map_or(next, |text| Next::Push(Which::Explain(text))),
            _ => {}
        }
        if let Some(which) = replace {
            next = Next::Replace(which);
        }

        // A frame that drew something waits for its flip, which takes at the start of the
        // display's next frame, and so keeps time with it; one that drew nothing waits for
        // the timer. The timer's count wraps around, which wrapping subtraction handles.
        let flipping = display::present();
        while if flipping { display::waiting() } else { board::microseconds().wrapping_sub(frame_start) < FRAME_MICROSECONDS } {
            usb::poll();
            console::echo_pending_input();
            den::poll();
        }
        display::settle();
        frame_start = if flipping { board::microseconds() } else { frame_start.wrapping_add(FRAME_MICROSECONDS) };
        // The flip swapped the buffers, so whatever's drawn from here goes on the other.
        let back = display::back(framebuffer);
        net::report();
        wifi::poll();
        integrity::poll();

        // Switches, commands and images can take a while, and nothing should rush to catch
        // up after them.
        let mut slow = false;
        if system == Some(Action::Restart) {
            uncover_scene(&mut panel, &scene, &back);
            // Hiding a scene saves its work, as the editor does.
            let _ = scene.switch(Which::Menu, &back, assets);
            println!("System button: restarting.");
            watchdog::reboot(false);
        }
        if let Some(which) = stack.follow(next) {
            uncover_scene(&mut panel, &scene, &back);
            scene = scene.switch(which, &back, assets);
            slow = true;
        }

        if let Some(command) = console::take_command() {
            uncover_scene(&mut panel, &scene, &back);
            match command {
                Command::RunChecks => checks::run_all(),
                Command::PrintDeviceTree => devices::print_all(),
                command => {
                    if let Some(which) = stack.follow(scene.command(&back, assets, command)) {
                        scene = scene.switch(which, &back, assets);
                        // Only once, so two scenes passing it back and forth can't loop.
                        let _ = scene.command(&back, assets, command);
                    }
                }
            }
            slow = true;
        }

        if let Some(size) = upload::take_images() {
            uncover_scene(&mut panel, &scene, &back);
            let started = board::microseconds();
            let used = scene.use_images(&back, assets, &board::upload_memory()[..size as usize]);
            if used {
                let elapsed = board::microseconds().wrapping_sub(started) / MICROSECONDS_PER_MILLISECOND;
                println!("Images: using {} KB from memory, redrawn in {elapsed} ms.", size / KILOBYTE);
                // They carry the page the network serves too.
                net::serve_page(assets.as_mut().and_then(|images| images.get(crate::assets::WEB)));
            } else {
                println!("Images: what arrived isn't a table of images, so nothing changed.");
            }
            upload::images_used(size, used);
            slow = true;
        }
        if slow {
            frame_start = board::microseconds();
        }
    }
}
