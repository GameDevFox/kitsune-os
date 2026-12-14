//! Commands for the kernel: what the page's keys do, as opcodes with arguments, so that
//! similar actions share one opcode and anything can send them, not only a keyboard. Each
//! has an opcode of its own; they're grouped here only to handle them together.

pub(crate) const SHOW_AKI: u8 = 11;
pub(crate) const GLASSES: u8 = 12;
pub(crate) const CUBE: u8 = 13;
pub(crate) const PLAY: u8 = 14;
pub(crate) const CLEAR: u8 = 15;
pub(crate) const RUN_CHECKS: u8 = 16;
pub(crate) const PRINT_DEVICE_TREE: u8 = 17;
// 18 is `Message::Booted`.
pub(crate) const EYES: u8 = 19;
pub(crate) const MOUTH: u8 = 20;
pub(crate) const EARS: u8 = 21;
pub(crate) const POSE: u8 = 22;
pub(crate) const SLIDE: u8 = 23;

/// Something that can be turned off or on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Off,
    On,
    /// Off if it's on, and on if it's off.
    Toggle,
}

/// What draws a spinning cube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A test tone, higher on the left.
    Tone,
    /// The loaded voice clip, which Aki says.
    Clip,
}

/// Aki's eyes, as she rests: she blinks only with the open ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Open,
    Happy,
    Sparkle,
    Embarrassed,
    Angry,
}

/// Aki's mouth, as she rests: talking moves it, then puts it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouth {
    Open,
    Closed,
    Smile,
    LargeSmile,
    Grin,
    Pout,
    Angry,
}

/// Aki's pose, her whole body: only the original version has any but the gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Gesture,
    Pointing,
    JoinedHands,
    RelaxedHands,
}

/// Every pose, eyes and mouth, in the order the page lists them and a tap goes through them.
pub const ALL_POSES: [Pose; 4] = [Pose::Gesture, Pose::Pointing, Pose::JoinedHands, Pose::RelaxedHands];
pub const ALL_EYES: [Eyes; 5] = [Eyes::Open, Eyes::Happy, Eyes::Sparkle, Eyes::Embarrassed, Eyes::Angry];
pub const ALL_MOUTHS: [Mouth; 7] = [Mouth::Open, Mouth::Closed, Mouth::Smile, Mouth::LargeSmile, Mouth::Grin, Mouth::Pout, Mouth::Angry];

/// The one after `current` in `all`, going round from the last to the first, as a button
/// that's tapped to go through choices does. The first if `current` isn't there.
pub fn after<T: Copy + PartialEq>(all: &[T], current: T) -> T {
    let next = all.iter().position(|each| *each == current).map_or(0, |at| (at + 1) % all.len());
    all[next]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Draws a version of Aki in place of what's there: 0 is the original, then the
    /// PC-98 look at x1, x2 and x4.
    ShowAki { version: u8 },
    Glasses(Switch),
    /// A spinning cube in the logo's place. Either renderer's cube stops the other's.
    Cube { renderer: Renderer, switch: Switch },
    Play(Sound),
    /// Clears the whole screen.
    Clear,
    /// Runs the drivers' checks, with results as text.
    RunChecks,
    /// Prints the device tree as text, which takes several seconds.
    PrintDeviceTree,
    /// Aki's eyes and mouth, chosen separately, as the Godot scene does. Only the original
    /// and x1 versions have expressions; the others keep her usual face.
    Eyes(Eyes),
    Mouth(Mouth),
    /// Aki's cat ears, which only the original and x1 versions have.
    Ears(Switch),
    Pose(Pose),
    /// Aki slides off the right of the screen, or back on to where she stands: on is on
    /// the screen.
    Slide(Switch),
}

const fn switch_code(switch: Switch) -> u8 {
    match switch {
        Switch::Off => 0,
        Switch::On => 1,
        Switch::Toggle => 2,
    }
}

fn switch_from(code: u8) -> Option<Switch> {
    [Switch::Off, Switch::On, Switch::Toggle].into_iter().find(|switch| switch_code(*switch) == code)
}

const fn renderer_code(renderer: Renderer) -> u8 {
    match renderer {
        Renderer::Cpu => 0,
        Renderer::Gpu => 1,
    }
}

fn renderer_from(code: u8) -> Option<Renderer> {
    [Renderer::Cpu, Renderer::Gpu].into_iter().find(|renderer| renderer_code(*renderer) == code)
}

const fn sound_code(sound: Sound) -> u8 {
    match sound {
        Sound::Tone => 0,
        Sound::Clip => 1,
    }
}

fn sound_from(code: u8) -> Option<Sound> {
    [Sound::Tone, Sound::Clip].into_iter().find(|sound| sound_code(*sound) == code)
}

impl Command {
    /// Writes the opcode and arguments into `output`, returning how many bytes.
    pub(crate) fn to_bytes(self, output: &mut [u8]) -> usize {
        let bytes: &[u8] = match self {
            Self::ShowAki { version } => &[SHOW_AKI, version],
            Self::Glasses(switch) => &[GLASSES, switch_code(switch)],
            Self::Cube { renderer, switch } => &[CUBE, renderer_code(renderer), switch_code(switch)],
            Self::Play(sound) => &[PLAY, sound_code(sound)],
            Self::Clear => &[CLEAR],
            Self::RunChecks => &[RUN_CHECKS],
            Self::PrintDeviceTree => &[PRINT_DEVICE_TREE],
            Self::Eyes(eyes) => &[EYES, ALL_EYES.iter().position(|each| *each == eyes).unwrap() as u8],
            Self::Mouth(mouth) => &[MOUTH, ALL_MOUTHS.iter().position(|each| *each == mouth).unwrap() as u8],
            Self::Ears(switch) => &[EARS, switch_code(switch)],
            Self::Slide(switch) => &[SLIDE, switch_code(switch)],
            Self::Pose(pose) => &[POSE, ALL_POSES.iter().position(|each| *each == pose).unwrap() as u8],
        };
        output[..bytes.len()].copy_from_slice(bytes);
        bytes.len()
    }

    /// Reads a command from its opcode and arguments, or `None` if it isn't one.
    pub(crate) fn from_bytes(opcode: u8, arguments: &[u8]) -> Option<Self> {
        match (opcode, arguments) {
            (SHOW_AKI, &[version]) => Some(Self::ShowAki { version }),
            (GLASSES, &[switch]) => Some(Self::Glasses(switch_from(switch)?)),
            (CUBE, &[renderer, switch]) => Some(Self::Cube { renderer: renderer_from(renderer)?, switch: switch_from(switch)? }),
            (PLAY, &[sound]) => Some(Self::Play(sound_from(sound)?)),
            (CLEAR, &[]) => Some(Self::Clear),
            (RUN_CHECKS, &[]) => Some(Self::RunChecks),
            (PRINT_DEVICE_TREE, &[]) => Some(Self::PrintDeviceTree),
            (EYES, &[code]) => ALL_EYES.get(usize::from(code)).map(|eyes| Self::Eyes(*eyes)),
            (MOUTH, &[code]) => ALL_MOUTHS.get(usize::from(code)).map(|mouth| Self::Mouth(*mouth)),
            (EARS, &[switch]) => Some(Self::Ears(switch_from(switch)?)),
            (SLIDE, &[switch]) => Some(Self::Slide(switch_from(switch)?)),
            (POSE, &[code]) => ALL_POSES.get(usize::from(code)).map(|pose| Self::Pose(*pose)),
            _ => None,
        }
    }
}
