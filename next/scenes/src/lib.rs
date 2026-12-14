//! Which scenes are open: a stack of their names, and what a scene can ask of it, as "The
//! screen: scenes" in `docs/vision.md` describes. Nothing is drawn here, so it's tested on
//! the host; the kernel's `scene/mod.rs` shows whichever comes out on top.
#![cfg_attr(not(test), no_std)]

use editor::programs::Name;

/// The scenes there are, to name one to switch to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Title,
    Menu,
    Playground,
    Console,
    /// The Console, running the checks once it's showing.
    Checks,
    /// The worlds, which open the list of levels at one.
    Worlds,
    /// The list of levels, at the world the level last chosen is in.
    Levels,
    /// A level, by its place in `levels::LEVELS`: Aki's introduction, then the editor on the
    /// learner's program for it, and her verdict on each check.
    Level(usize),
    /// The Programs list, which opens the editor.
    Programs,
    /// The editor, on a program, by its file's name.
    Editor(Name),
    /// The editor, on an example, by its place in the list, which it saves a copy of once it's
    /// changed.
    Example(usize),
    /// An instruction's page from the reference, by its mnemonic.
    Reference(&'static str),
    /// The memory viewer, set up as whoever opens it says.
    Memory(memview::Config),
    /// Aki explaining a scene at length, by her explanation.
    Explain(&'static [u8]),
    /// The memory viewer on the kernel itself, its code, constants and variables, which can
    /// only be looked at. Only the kernel knows where that is, so it sets the viewer up.
    Kernel,
    /// The word editor's list of documents.
    Documents,
    /// The Wi-Fi settings: the networks found, and joining one.
    Wifi,
    /// The word editor, on a document, by its file's name.
    Document(Name),
}

/// What opens when nothing else is, as after leaving the last scene.
pub const DEFAULT: Which = Which::Title;

/// What a scene wants after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    /// Opens a scene over this one, which leaving it comes back to.
    Push(Which),
    /// Opens a scene in place of this one, as Unix's `exec` does a program, so leaving it
    /// goes to whatever was below this.
    Replace(Which),
    Pop,
    /// The Menu alone, from wherever this is.
    MainMenu,
}

/// How many scenes deep the stack goes. Pushing onto a full one forgets the oldest.
pub const STACK_DEPTH: usize = 8;

/// The scenes open, by name, the top showing. Only that one is alive; popping shows the
/// one below afresh. It's never left empty, as `DEFAULT` opens then.
pub struct Stack {
    names: [Which; STACK_DEPTH],
    depth: usize,
}

impl Stack {
    pub fn new(first: Which) -> Self {
        Self { names: [first; STACK_DEPTH], depth: 1 }
    }

    /// The scenes open, the one showing last.
    pub fn open(&self) -> &[Which] {
        &self.names[..self.depth]
    }

    /// Whether leaving the scene showing would go anywhere.
    pub fn can_leave(&self) -> bool {
        self.open() != [DEFAULT]
    }

    /// Puts `which` on top, unless it's there already, to be shown afresh.
    fn push(&mut self, which: Which) {
        if self.open().last() == Some(&which) {
            return;
        }
        if self.depth == STACK_DEPTH {
            self.names.copy_within(1.., 0);
            self.depth -= 1;
        }
        self.names[self.depth] = which;
        self.depth += 1;
    }

    /// What `next` asks for, carried out on the stack: the scene to show now, if any.
    pub fn follow(&mut self, next: Next) -> Option<Which> {
        match next {
            Next::Stay => return None,
            Next::Pop if !self.can_leave() => return None,
            Next::MainMenu if self.open().last() == Some(&Which::Menu) => return None,
            Next::Push(which) => self.push(which),
            Next::Replace(which) => {
                self.depth -= 1;
                self.push(which);
            }
            Next::Pop => {
                self.depth -= 1;
                if self.depth == 0 {
                    self.push(DEFAULT);
                }
            }
            Next::MainMenu => {
                self.depth = 0;
                self.push(Which::Menu);
            }
        }
        self.open().last().copied()
    }
}
