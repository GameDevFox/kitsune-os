//! The networks the Wi-Fi screen lists: each name once, as a network on two bands or with
//! several access points is found once for each, without the hidden ones, whose name is
//! empty or all zero bytes, and the network saved on the card first, found or not, as it's the one most often wanted.

use actions::codes::{Codes, BUTTONS};

/// As many as the screen has rows for.
pub const MOST: usize = 24;
const NAME_BYTES: usize = 32;
const SECONDS: usize = BUTTONS.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed {
    name: [u8; NAME_BYTES],
    length: usize,
    pub saved: bool,
}

impl Listed {
    pub fn name(&self) -> &[u8] {
        &self.name[..self.length]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct List {
    listed: [Option<Listed>; MOST],
    count: usize,
}

impl List {
    /// The saved network's name, if any, then those `found`, in their order, each name once,
    /// as many as fit.
    pub fn new<'a>(saved: Option<&[u8]>, found: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut list = Self { listed: [None; MOST], count: 0 };
        let named = saved.into_iter().map(|name| (name, true)).chain(found.map(|name| (name, false)));
        for (name, saved) in named {
            if list.count == MOST || name.iter().all(|&byte| byte == 0) || name.len() > NAME_BYTES || list.names().any(|listed| listed.name() == name) {
                continue;
            }
            let mut listed = Listed { name: [0; NAME_BYTES], length: name.len(), saved };
            listed.name[..name.len()].copy_from_slice(name);
            list.listed[list.count] = Some(listed);
            list.count += 1;
        }
        list
    }

    pub fn names(&self) -> impl Iterator<Item = &Listed> {
        self.listed[..self.count].iter().flatten()
    }

    pub fn get(&self, index: usize) -> Option<&Listed> {
        self.listed.get(index)?.as_ref()
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Two-button codes, one for each listed, in order: the first eight start with A.
    pub fn codes(&self) -> Codes {
        if self.count == 0 {
            return Codes::None;
        }
        Codes::Two(core::array::from_fn(|first| {
            let seconds = self.count.saturating_sub(first * SECONDS).min(SECONDS);
            ((1u16 << seconds) - 1) as u8
        }))
    }
}

/// The buttons of the code for the network listed at `index`.
pub fn code(index: usize) -> [usize; 2] {
    [index / SECONDS, index % SECONDS]
}
