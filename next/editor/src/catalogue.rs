//! The catalogue, "The catalogue" in `docs/vision.md`: every instruction Kitsune can write,
//! not only the table's, by the reference's eight categories. Right Right in the table opens
//! it. All eight categories show a page at once, as the table's groups do, the first button
//! picking a category and the second an instruction on it. Right Right and Left Left turn
//! every category's page together, as a code can't name the category it's paging, so they're
//! never instructions, and the Left and Right categories hold one fewer a page.

use actions::codes::{two, Codes, BUTTONS};

use crate::reference::{Entry, CATEGORIES};

/// The D-pad's left and right, by their places in `BUTTONS`.
const LEFT: usize = 6;
const RIGHT: usize = 7;
pub const NEXT_PAGE: u8 = two(RIGHT, RIGHT);
pub const PREVIOUS_PAGE: u8 = two(LEFT, LEFT);

const _: () = assert!(CATEGORIES.len() == BUTTONS.len());

/// Instructions every word of which reads as one of their aliases, as `lslv x0, x1, x2` is
/// always `lsl x0, x1, x2`, so inserting one would show something else. They have pages,
/// which their aliases' pages name, but aren't offered.
pub const SHOWN_AS_ALIASES: [&str; 7] = ["lslv", "lsrv", "asrv", "rorv", "ubfm", "sbfm", "bfm"];

/// A category's instructions in the catalogue.
fn offered(category: usize) -> impl Iterator<Item = &'static Entry> {
    CATEGORIES[category].entries.iter().filter(|entry| !SHOWN_AS_ALIASES.contains(&entry.mnemonic))
}

/// What a code in the catalogue does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Insert(&'static str),
    NextPage,
    PreviousPage,
}

/// The second buttons a category's instructions go on, by place: all but a page turner.
fn places(category: usize) -> impl Iterator<Item = usize> {
    (0..BUTTONS.len()).filter(move |&second| ![NEXT_PAGE, PREVIOUS_PAGE].contains(&two(category, second)))
}

fn per_page(category: usize) -> usize {
    places(category).count()
}

/// How many pages a category of `count` instructions needs.
pub fn pages_needed(category: usize, count: usize) -> usize {
    count.div_ceil(per_page(category))
}

/// How many pages there are: as many as the longest category needs.
pub fn pages() -> usize {
    (0..CATEGORIES.len()).map(|category| pages_needed(category, offered(category).count())).max().unwrap_or(1).max(1)
}

/// Where a category of `count` instructions puts them on a page: each one's second button's
/// place, and its index in the category.
pub fn layout(category: usize, page: usize, count: usize) -> impl Iterator<Item = (usize, usize)> {
    let first = page * per_page(category);
    places(category).zip(first..count)
}

/// A category's instructions on a page, each with its second button's place.
pub fn on_page(category: usize, page: usize) -> impl Iterator<Item = (usize, &'static Entry)> {
    layout(category, page, offered(category).count()).filter_map(move |(place, index)| offered(category).nth(index).map(|entry| (place, entry)))
}

/// What a code does on a page. The pages go round, the last's next being the first.
pub fn choose(page: usize, code: u8) -> Option<Choice> {
    match code {
        NEXT_PAGE => Some(Choice::NextPage),
        PREVIOUS_PAGE => Some(Choice::PreviousPage),
        _ => {
            let (category, second) = (usize::from(code) / BUTTONS.len(), usize::from(code) % BUTTONS.len());
            let category = (category < BUTTONS.len()).then_some(category)?;
            on_page(category, page).find(|&(place, _)| place == second).map(|(_, entry)| Choice::Insert(entry.mnemonic))
        }
    }
}

/// The page after `page`, or before it, going round.
pub fn turn(page: usize, choice: Choice) -> usize {
    turn_of(page, choice, pages())
}

/// The same, with this many pages.
pub fn turn_of(page: usize, choice: Choice, pages: usize) -> usize {
    match choice {
        Choice::NextPage => (page + 1) % pages,
        Choice::PreviousPage => (page + pages - 1) % pages,
        Choice::Insert(_) => page,
    }
}

/// The codes on a page: its instructions', and the page turners.
pub fn codes(page: usize) -> Codes {
    Codes::Two(core::array::from_fn(|category| {
        let instructions = on_page(category, page).fold(0u8, |bits, (place, _)| bits | 1 << place);
        let turners = places_turning(category);
        instructions | turners
    }))
}

/// The second buttons that turn the page after this category's first.
fn places_turning(category: usize) -> u8 {
    (0..BUTTONS.len()).filter(|&second| [NEXT_PAGE, PREVIOUS_PAGE].contains(&two(category, second))).fold(0, |bits, place| bits | 1 << place)
}
