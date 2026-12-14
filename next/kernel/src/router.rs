//! Where messages go. Every line into the kernel, serial, UDP and the page's WebSocket
//! today, only unwraps its bytes into a `protocol::Message` and hands it here, and this
//! passes it to the part of the kernel it's for, whichever line it came by. See "Messages
//! and lines" in `docs/design.md`.

use protocol::{Input, Message};

use crate::input::{self, Event};
use crate::{console, upload};

pub fn route(message: Message) {
    match message {
        // Each enters where its device would, so the rest of the way is the same.
        Message::Input(Input::Key(key)) => input::push_key(key),
        Message::Input(Input::Pad(pad)) => input::virtual_pad(pad),
        Message::Input(Input::Action(action)) => input::push(Event::Action(action)),
        Message::Scene(which) => input::push(Event::Replace(which)),
        Message::MouseMove { dx, dy } => console::move_mouse(i32::from(dx), i32::from(dy)),
        Message::Command(command) => console::give_command(command),
        Message::UploadStart { .. }
        | Message::InstallFromMemory { .. }
        | Message::UploadChunk { .. }
        | Message::UploadCommit
        | Message::UseImages { .. }
        | Message::SaveImages { .. }
        | Message::SaveFile(_)
        | Message::Reboot { .. } => upload::handle(&message),
        // The kernel sends these, and has no use for them.
        Message::UploadReply { .. } | Message::Booted => {}
    }
}
