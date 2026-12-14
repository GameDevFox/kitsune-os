//! A level, as "Levels and skills" in `docs/vision.md` lays it out: Aki introduces it, a
//! line at a time, then the editor opens on the learner's program for it, where running it
//! checks it. Once a check's done, she gives her verdict: well done, or the first case that
//! failed, and a hint, if one of the pitfalls explains it, with a way to step through it.

mod entering;
mod hands;
mod lesson;
mod memory_panel;
mod progress;
pub(super) mod dictionary;
mod spelling;
pub(super) mod typing;
pub(super) mod talk;

use core::sync::atomic::{AtomicUsize, Ordering};

use levels::{Activity, Check, Level, Verdict, LEVELS};

use super::assembly::Assembly;
use super::Next;
use crate::assets::Assets;
use crate::input::Action;
use crate::video::Framebuffer;
pub use progress::status;
use talk::Talk;
use actions::device::ByDevice;
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"Make the program do what Aki asked, then run it to check.");

/// Only one is ever alive, as with `Scene`'s variants.
#[allow(clippy::large_enum_variant)]
enum Stage {
    /// Aki saying the level's introduction, by its line.
    Introducing(Talk, usize),
    Editing(Assembly),
    /// Her verdict on a check.
    Judging(Talk, Check),
}

/// A level or a lesson, from the Levels list, by its place there.
#[allow(clippy::large_enum_variant)]
pub enum LevelScene {
    Coding(Coding),
    Lesson(lesson::LessonScene),
    Hands(hands::HandsScene),
}

/// A level with code to write.
pub struct Coding {
    place: usize,
    level: &'static Level,
    stage: Stage,
}

/// The level whose editor was last showing, by its place plus one, or 0: coming back to it
/// from a scene on top, such as an instruction's page, goes straight back to the editor.
static EDITING: AtomicUsize = AtomicUsize::new(0);

/// The next level shown starts with its introduction, as opening one from the list does.
pub fn from_the_start() {
    EDITING.store(0, Ordering::Relaxed);
}

impl LevelScene {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, place: usize) -> Self {
        let place = place.min(LEVELS.len() - 1);
        match LEVELS[place] {
            Activity::Code(level) => LevelScene::Coding(Coding::show(framebuffer, assets, place, level)),
            Activity::Lesson(lesson) => LevelScene::Lesson(lesson::LessonScene::show(framebuffer, assets, place, lesson)),
            Activity::Hands(hands) => LevelScene::Hands(hands::HandsScene::show(framebuffer, assets, place, hands)),
        }
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        match self {
            LevelScene::Coding(coding) => coding.frame(framebuffer, assets, actions),
            LevelScene::Lesson(lesson) => lesson.frame(framebuffer, assets, actions),
            LevelScene::Hands(hands) => hands.frame(framebuffer, assets, actions),
        }
    }

    pub fn offers(&self) -> actions::codes::Offers {
        match self {
            LevelScene::Coding(coding) => coding.offers(),
            LevelScene::Lesson(lesson) => lesson.offers(),
            LevelScene::Hands(hands) => hands.offers(),
        }
    }

    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        match self {
            LevelScene::Coding(coding) => coding.change_device(framebuffer),
            LevelScene::Lesson(lesson) => lesson.change_device(framebuffer),
            LevelScene::Hands(hands) => hands.change_device(framebuffer),
        }
    }

    pub fn hide(self) {
        if let LevelScene::Coding(coding) = self {
            coding.hide();
        }
        // A program that drove the LED held it: it blinks again once its level's left.
        crate::heartbeat::hold(None);
    }
}

impl Coding {
    fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, place: usize, level: &'static Level) -> Self {
        let stage = if EDITING.load(Ordering::Relaxed) == place + 1 {
            Stage::Editing(Assembly::show_level(framebuffer, level))
        } else {
            Stage::Introducing(Talk::show(framebuffer, assets, talk::introduction(level, 0)), 0)
        };
        Self { place, level, stage }
    }

    fn edit(&mut self, framebuffer: &Framebuffer, then_step: Option<levels::Case>) {
        EDITING.store(self.place + 1, Ordering::Relaxed);
        let mut assembly = Assembly::show_level(framebuffer, self.level);
        if let Some(case) = then_step {
            assembly.step_through(case);
            assembly.change_device(framebuffer);
        }
        self.stage = Stage::Editing(assembly);
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        match &mut self.stage {
            Stage::Introducing(talk, line) => {
                for action in actions {
                    match action {
                        Action::Confirm if *line + 1 < self.level.lines.len() => {
                            *line += 1;
                            talk.say(framebuffer, assets, talk::introduction(self.level, *line));
                        }
                        Action::Confirm => {
                            self.edit(framebuffer, None);
                            return Next::Stay;
                        }
                        Action::Back => return Next::Pop,
                        _ => {}
                    }
                }
                talk.animate(framebuffer, assets);
            }
            Stage::Editing(assembly) => {
                let next = assembly.frame(framebuffer, actions);
                if let Some(check) = assembly.take_finished() {
                    let Stage::Editing(assembly) = core::mem::replace(&mut self.stage, Stage::Introducing(Talk::none(), 0)) else { unreachable!() };
                    assembly.hide();
                    let passed = check.verdict() == Some(Verdict::Passed);
                    if passed {
                        progress::pass(self.place);
                    }
                    let talk = Talk::show(framebuffer, assets, talk::verdict(&check));
                    self.stage = Stage::Judging(talk, check);
                    return Next::Stay;
                }
                return next;
            }
            Stage::Judging(talk, check) => {
                let failed = match check.verdict() {
                    Some(Verdict::Failed { shown, .. }) => check.result(shown).map(|case| case.case()),
                    _ => None,
                };
                // Nothing ran, so there's nothing to step through, or it ran as threads, which
                // stepping can't show yet: A goes back to the program.
                let back_only = match check.verdict() {
                    Some(Verdict::TooManyRows { .. }) => true,
                    Some(Verdict::Failed { .. }) => check.level().threads > 1,
                    _ => false,
                };
                // As agreed: after a failure, A steps through the failed case; after a pass,
                // it goes back to the list. B goes back to the program either way.
                for action in actions {
                    match (action, failed) {
                        (Action::Confirm, None) if !back_only => return Next::Pop,
                        (Action::Confirm, Some(case)) if !back_only => {
                            self.edit(framebuffer, Some(case));
                            return Next::Stay;
                        }
                        (Action::Back | Action::Confirm, _) => {
                            self.edit(framebuffer, None);
                            return Next::Stay;
                        }
                        _ => {}
                    }
                }
                talk.animate(framebuffer, assets);
            }
        }
        Next::Stay
    }

    pub fn offers(&self) -> actions::codes::Offers {
        match &self.stage {
            Stage::Editing(assembly) => assembly.offers(),
            _ => actions::codes::Offers::NONE,
        }
    }

    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        match &mut self.stage {
            Stage::Editing(assembly) => assembly.change_device(framebuffer),
            Stage::Introducing(talk, _) | Stage::Judging(talk, _) => talk.draw_help(framebuffer),
        }
    }

    pub fn hide(self) {
        if let Stage::Editing(assembly) = self.stage {
            assembly.hide();
        }
    }
}
