//! Aki explaining the scene below at length, in her bubble, as she does in the levels: View
//! then Y, or Esc then ?, where the scene has an explanation. See "Teaching it, and help
//! where you are" in `docs/vision.md`. A or B, Enter or Backspace, goes back to it.

use super::level::talk::{self, Talk};
use super::Next;
use crate::assets::Assets;
use crate::input::Action;
use crate::video::Framebuffer;

pub struct Explanation {
    talk: Talk,
}

impl Explanation {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, text: &[u8]) -> Self {
        Self { talk: Talk::show(framebuffer, assets, talk::explaining(text)) }
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        if actions.iter().any(|&action| matches!(action, Action::Confirm | Action::Back)) {
            return Next::Pop;
        }
        self.talk.animate(framebuffer, assets);
        Next::Stay
    }

    pub fn change_device(&self, framebuffer: &Framebuffer) {
        self.talk.draw_help(framebuffer);
    }
}
