//! Which device instructions are for: the one last used, as games have it, so "A picks"
//! becomes "Enter picks" once a key is pressed. The user's idea, 2026-12-09.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Controller,
    Keyboard,
}

/// Something that differs by device, such as an instruction naming a button or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByDevice<T> {
    pub controller: T,
    pub keyboard: T,
}

impl<T: Copy> ByDevice<T> {
    pub const fn get(&self, device: Device) -> T {
        match device {
            Device::Controller => self.controller,
            Device::Keyboard => self.keyboard,
        }
    }
}

/// The device last used, and the one instructions are shown for, which catches up between
/// frames, so everything drawn in one agrees.
pub struct LastUsed {
    used: Device,
    shown: Device,
}

impl Default for LastUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl LastUsed {
    /// A controller until something's used, as Kitsune OS is controller first.
    pub const fn new() -> Self {
        Self { used: Device::Controller, shown: Device::Controller }
    }

    /// Takes in a press, or a stick leaned far enough to do something. A stick resting a
    /// little off centre shouldn't come here, or it would take over from the keyboard.
    pub fn used(&mut self, device: Device) {
        self.used = device;
    }

    /// Shows instructions for the device last used from now on, returning whether that
    /// changes them.
    pub fn catch_up(&mut self) -> bool {
        let changed = self.shown != self.used;
        self.shown = self.used;
        changed
    }

    pub fn shown(&self) -> Device {
        self.shown
    }
}
