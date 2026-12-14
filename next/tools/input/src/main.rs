//! Sends the kernel virtual input, through `cargo server`, as if from a device on the Pi, or
//! has it go straight to a scene.

mod parse;

use std::env;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

use parse::{parse, Plan};
use protocol::{Input, Message};
use upload::server::{encode, post};

/// How often a controller's state is sent again while it lasts. The kernel lets go of it
/// after `actions::pad::HOLD_LIMIT_MICROSECONDS` without one, so several can be lost.
const REPEAT: Duration = Duration::from_millis(100);

const USAGE: &str = "\
Sends the Pi keys, controller states, actions or mouse movement, as if from a device
plugged into it, or goes straight to a scene. Needs `cargo server`.

Usage: cargo input key <KEY>...
       cargo input action <ACTION>...
       cargo input pad <HELD>... [then <HELD>...]...
       cargo input mouse <RIGHT> <DOWN>
       cargo input scene <SCENE>

  key     Presses each: a character, or enter, escape, backspace, tab, delete, up, down,
          left, right, page-up, page-down, home, end, f5, insert, f2, f3
  action  Skips the key and button tables: a character, or up, down, left, right, confirm,
          back, leave, delete, page-up, page-down, home, end, look-up, main-menu,
          diagnostics, playground, explain, wifi-settings, restart, which doesn't ask first, unmapped, enter-number,
          more-digits, fewer-digits, run, insert, edit, change-case
  pad     Holds these together, then the next lot, then lets go of everything: up, down,
          left, right, a, b, x, y, lb, rb, lt, rt, ls, rs, menu, view, guide, share,
          left=<DIRECTION>, right=<DIRECTION> such as up or down-left, or none
  mouse   Moves the cursor by this many pixels
  scene   Puts a scene in place of the one showing: title, menu, playground, console,
          checks, programs, kernel, editor <PROGRAM>, example <NAME>,
          memory [ADDRESS], reference <INSTRUCTION>, documents, document <NAME>, wifi.
          A program or document that isn't there opens empty, and is only saved
          once it's changed; an example is copied once it's
          changed; memory is the Den program's, from 0x8000 unless an address is given;
          kernel is the kernel's own memory, and can't be changed

Options:
  --hold <MS>  How long each lasts before the next [default: 150]
  --help       Show this message

This opens the editor's wheel, leans both sticks, and lets go, which inserts:
  cargo input pad lb then lb left=up then lb left=up right=up";

fn send(plan: &Plan) -> Result<(), String> {
    for (index, &message) in plan.messages.iter().enumerate() {
        let started = Instant::now();
        let packet = encode(message);
        post(&packet)?;
        if index + 1 == plan.messages.len() {
            break;
        }
        let repeats = matches!(message, Message::Input(Input::Pad(_)));
        while let Some(left) = plan.hold.checked_sub(started.elapsed()).filter(|left| !left.is_zero()) {
            sleep(if repeats { left.min(REPEAT) } else { left });
            if repeats && started.elapsed() < plan.hold {
                post(&packet)?;
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let result = match parse(&arguments) {
        Ok(None) => {
            println!("{USAGE}");
            Ok(())
        }
        Ok(Some(plan)) => send(&plan),
        Err(error) => Err(format!("{error}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("input: {error}");
            ExitCode::FAILURE
        }
    }
}
