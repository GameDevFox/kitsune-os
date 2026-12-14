//! The Playground: the kernel's demo, as the main loop was before scenes. Aki in the middle,
//! who changes and slides on the page's commands, the turning logo, a square circling it, a
//! cube in the logo's place on request, drawn by the CPU or the GPU, the cursor and sound.
//! Holding RT shows a code beside each thing about her, and the cube, to go through what
//! it can be: see `controls`. Escape goes back to the Menu.

mod controls;

use protocol::{after, Command, Renderer, Switch, ALL_EYES, ALL_MOUTHS, ALL_POSES};

use super::Next;
use actions::codes::Offers;
use actions::system::Trigger;

use crate::aki::{self, CENTERED};
use crate::assets::Assets;
use crate::console;
use crate::cube::Cube;
use crate::cursor::Cursor;
use crate::gpu_cube::GpuCube;
use crate::input::{self, Action};
use crate::pictures::{self, Pictures};
use crate::sound;
use crate::spin::{self, Spinner};
use crate::square::Square;
use crate::video::{Framebuffer, BLACK};
use actions::device::ByDevice;
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"Aki's Playground. Try things, and see what happens!");

/// Aki's explanation of this scene, at length: see `about.rs`.
pub const EXPLAINED: &[u8] = b"This is my Playground! Nothing here can break, so try anything you like.\n\nEvery button does something. Some change how I look, and the rest you'll have to find for yourself.\n\nIf you're stuck, there's a hint in the corner.";

pub struct Playground {
    square: Square,
    /// The logo's turning, until a clear, which would otherwise bring it straight back.
    spinner: Option<Spinner>,
    cursor: Cursor,
    cube: Cube,
    cube_on: bool,
    gpu_cube: Option<GpuCube>,
    player: sound::Player,
    pictures: Pictures,
    /// What the labels show, while RT's held.
    labels: Option<controls::Shown>,
    /// Whether she was sliding last frame: her slide passes over the labels on her right and
    /// the hint, so they're drawn again once it's over.
    was_sliding: bool,
}

pub const OFFERS: Offers = controls::OFFERS;

impl Playground {
    /// Draws the Playground afresh on `framebuffer`.
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Self {
        framebuffer.fill(BLACK);
        if let Some(images) = assets.as_mut() {
            pictures::draw_startup(framebuffer, images);
        }
        controls::draw_hint(framebuffer);
        Self {
            square: Square::new(),
            spinner: assets.is_some().then(|| Spinner::capture(framebuffer, pictures::LOGO_LEFT, pictures::LOGO_TOP, spin::PLAYGROUND, spin::Start::Turning)),
            cursor: Cursor::new(framebuffer),
            cube: Cube::new(),
            cube_on: false,
            gpu_cube: None,
            player: sound::Player::new(),
            pictures: Pictures::new(assets.is_some(), CENTERED),
            labels: None,
            was_sliding: false,
        }
    }

    /// Stops whatever is running.
    pub fn hide(mut self, framebuffer: &Framebuffer) {
        if let Some(mut running) = self.gpu_cube.take() {
            running.stop(framebuffer);
        }
        self.player.stop();
    }

    fn cube_shown(&self) -> controls::CubeShown {
        match (self.cube_on, self.gpu_cube.is_some()) {
            (_, true) => controls::CubeShown::Gpu,
            (true, false) => controls::CubeShown::Cpu,
            (false, false) => controls::CubeShown::Off,
        }
    }

    /// The command that goes on from what `control` is now to the next.
    fn next_command(&self, control: controls::Control) -> Command {
        use controls::{Control, CubeShown};
        let chosen = self.pictures.chosen();
        match control {
            Control::Glasses => Command::Glasses(Switch::Toggle),
            Control::Ears => Command::Ears(Switch::Toggle),
            Control::Eyes => Command::Eyes(after(&ALL_EYES, chosen.eyes)),
            Control::Mouth => Command::Mouth(after(&ALL_MOUTHS, chosen.mouth)),
            Control::Pose => Command::Pose(after(&ALL_POSES, chosen.pose)),
            Control::Look => Command::ShowAki { version: chosen.version.map_or(0, |version| (version + 1) % aki::VERSIONS.len()) as u8 },
            Control::Slide => Command::Slide(Switch::Toggle),
            Control::Cube => match self.cube_shown() {
                CubeShown::Off => Command::Cube { renderer: Renderer::Cpu, switch: Switch::On },
                CubeShown::Cpu => Command::Cube { renderer: Renderer::Gpu, switch: Switch::On },
                CubeShown::Gpu => Command::Cube { renderer: Renderer::Gpu, switch: Switch::Off },
            },
        }
    }

    /// Shows the labels while RT's codes are open, with what everything is now, or takes
    /// them away, drawing only when that changes. Choosing a code closes them until the next
    /// report opens them again, so once up, the labels stay while RT's held, not flickering.
    fn update_labels(&mut self, framebuffer: &Framebuffer) {
        let codes_open = input::codes().is_some_and(|open| open.trigger == Trigger::Right);
        let still_held = self.labels.is_some() && input::pad().is_some_and(|pad| actions::system::held(&pad, Trigger::Right));
        let open = codes_open || still_held;
        let shown = open.then(|| controls::Shown { aki: self.pictures.chosen(), cube: self.cube_shown(), on_screen: self.pictures.on_screen() });
        let sliding = self.pictures.sliding();
        let slid = core::mem::replace(&mut self.was_sliding, sliding) && !sliding;
        // Her slide passes the hint too, in the bottom right corner.
        if slid {
            controls::draw_hint(framebuffer);
        }
        if shown != self.labels || (slid && shown.is_some()) {
            controls::draw(framebuffer, shown);
            self.labels = shown;
        }
    }

    /// One frame: a code does what it's for, then everything moves on a step.
    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        for &action in actions {
            if let Action::Command(code) = action {
                if let Some(&control) = controls::CONTROLS.get(usize::from(code)) {
                    let command = self.next_command(control);
                    self.command(framebuffer, assets, command);
                }
            }
        }

        // Everything below draws while the cursor is off the screen, so it never ends up
        // in what the cursor saved.
        self.cursor.hide(framebuffer);
        let (dx, dy) = console::take_mouse();
        if dx != 0 || dy != 0 {
            self.cursor.move_by(framebuffer, dx, dy);
        }

        self.square.hide(framebuffer);
        self.update_labels(framebuffer);
        self.pictures.animate(framebuffer, assets, self.player.talking());
        // A cube takes the logo's place while either is on.
        if let Some(spinner) = self.spinner.as_mut() {
            if self.cube_on || self.gpu_cube.is_some() {
                spinner.hide(framebuffer);
            } else {
                spinner.show(framebuffer);
            }
            spinner.step_and_draw(framebuffer);
        }
        if let Some(running) = self.gpu_cube.as_mut() {
            if !running.draw(framebuffer) {
                running.stop(framebuffer);
                self.gpu_cube = None;
            }
        } else if self.cube_on {
            self.cube.draw(framebuffer);
        }
        // It circles the logo's place, outside where a cube draws, so it carries on.
        self.square.step_and_show(framebuffer);
        self.cursor.show(framebuffer);
        self.player.poll();
        Next::Stay
    }

    /// One of the page's commands, other than those every scene's loop handles.
    pub fn command(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, command: Command) {
        // Whatever the command draws must not end up in what these saved.
        self.cursor.hide(framebuffer);
        self.square.hide(framebuffer);
        match command {
            Command::Cube { renderer, switch } => {
                let was_on = match renderer {
                    Renderer::Cpu => self.cube_on,
                    Renderer::Gpu => self.gpu_cube.is_some(),
                };
                let on = match switch {
                    Switch::Off => false,
                    Switch::On => true,
                    Switch::Toggle => !was_on,
                };
                // Either stops whichever cube is running, before maybe starting its own.
                if let Some(mut running) = self.gpu_cube.take() {
                    running.stop(framebuffer);
                }
                if self.cube_on {
                    self.cube.stop(framebuffer);
                    self.cube_on = false;
                }
                match renderer {
                    Renderer::Cpu => self.cube_on = on,
                    Renderer::Gpu if on => self.gpu_cube = GpuCube::new(framebuffer),
                    Renderer::Gpu => {}
                }
            }
            Command::Play(sound) => self.player.play(sound, assets),
            Command::Clear => {
                // It would bring the logo straight back.
                self.spinner = None;
                self.pictures.handle(framebuffer, assets, command);
            }
            Command::ShowAki { .. } | Command::Pose(_) => {
                // Drawing her whole blanks the logo's box too.
                self.pictures.handle(framebuffer, assets, command);
                if let Some(spinner) = self.spinner.as_mut() {
                    spinner.redraw(framebuffer);
                }
            }
            Command::Slide(_) | Command::Glasses(_) | Command::Ears(_) | Command::Eyes(_) | Command::Mouth(_) => {
                self.pictures.handle(framebuffer, assets, command);
            }
            // The loop handles these, whichever scene is showing.
            Command::RunChecks | Command::PrintDeviceTree => {}
        }
    }

    /// Uses new images from upload memory, redrawing Aki from them.
    pub fn use_images(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, images: &[u8]) -> bool {
        self.cursor.hide(framebuffer);
        self.square.hide(framebuffer);
        let used = self.pictures.use_images(framebuffer, assets, images);
        if let Some(spinner) = self.spinner.as_mut() {
            spinner.redraw(framebuffer);
        }
        used
    }
}
