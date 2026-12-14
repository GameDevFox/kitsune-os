//! Events that arrived while something waited for another, kept for whoever reads events
//! next. A keyboard's report can arrive while a command for another device is answered,
//! and dropping it would leave that endpoint never asked for another.

use super::rings::Event;

/// More than the reports every endpoint could have waiting at once.
const MOST_SET_ASIDE: usize = 16;

pub struct SetAside {
    events: [Option<Event>; MOST_SET_ASIDE],
    first: usize,
    count: usize,
}

impl SetAside {
    pub const fn new() -> Self {
        Self { events: [None; MOST_SET_ASIDE], first: 0, count: 0 }
    }

    /// Keeps an event for later. Returns it if there's no room, for the caller to report.
    pub fn keep(&mut self, event: Event) -> Result<(), Event> {
        if self.count == MOST_SET_ASIDE {
            return Err(event);
        }
        self.events[(self.first + self.count) % MOST_SET_ASIDE] = Some(event);
        self.count += 1;
        Ok(())
    }

    /// The oldest event kept, if any.
    pub fn take(&mut self) -> Option<Event> {
        if self.count == 0 {
            return None;
        }
        let event = self.events[self.first].take();
        self.first = (self.first + 1) % MOST_SET_ASIDE;
        self.count -= 1;
        event
    }
}
