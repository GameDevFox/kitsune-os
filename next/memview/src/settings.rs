//! The settings along the top of the viewer, "Settings along the top" in `docs/vision.md`:
//! each one's values, and how changing one changes another.

/// Bytes on a row: a power of 2, or as many as fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowBytes {
    /// 2 to this power.
    Power(u8),
    Full,
}

/// A space after every so many bytes, a power of 2, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    None,
    Every(u8),
}

/// How each byte shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Hex,
    Kit64,
    Ascii,
    /// Hex, a row an instruction, with each row's beside it: the user's idea on 2026-12-11.
    /// It sets the row, the grouping and numbers to fit, and puts them back after.
    Instructions,
}

impl View {
    pub const ALL: [View; 4] = [View::Hex, View::Kit64, View::Ascii, View::Instructions];

    /// The cells a byte takes.
    pub fn width(self) -> usize {
        match self {
            View::Hex | View::Instructions => 2,
            View::Kit64 | View::Ascii => 1,
        }
    }

    /// The one after it in `ALL`, round to the first.
    pub fn next(self) -> Self {
        let place = Self::ALL.iter().position(|&view| view == self).unwrap_or(0);
        Self::ALL[(place + 1) % Self::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            View::Hex => "hex",
            View::Kit64 => "Kit64",
            View::Ascii => "ASCII",
            View::Instructions => "instructions",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    /// Read again every frame.
    Live,
    /// Read on coming onto the screen, and when asked.
    Once,
}

impl Refresh {
    pub fn other(self) -> Self {
        match self {
            Refresh::Live => Refresh::Once,
            Refresh::Once => Refresh::Live,
        }
    }
}

/// The largest group, 8 bytes, as 2 to this power.
pub const LARGEST_GROUP: u8 = 3;
/// Past any row a screen could hold, as 2 to this power.
const MOST_POWER: u8 = 16;

/// What the instructions view replaced, to put back when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Before {
    row: RowBytes,
    grouping: Grouping,
    as_numbers: bool,
    view: View,
}

/// The instructions view's row, one instruction, 2 to this power.
const INSTRUCTION_POWER: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub row: RowBytes,
    pub grouping: Grouping,
    /// Each group shown as the number it holds, rather than as stored: big endian rather than
    /// little. Only with a grouping.
    pub as_numbers: bool,
    pub right_to_left: bool,
    pub bottom_to_top: bool,
    pub view: View,
    pub refresh: Refresh,
    /// In the instructions view, what it replaced.
    pub before: Option<Before>,
}

impl Default for Settings {
    /// 32 bytes a row, the user's choice on 2026-12-11, in groups of 4, as stored, live.
    fn default() -> Self {
        Self { row: RowBytes::Power(5), grouping: Grouping::Every(2), as_numbers: false, right_to_left: false, bottom_to_top: false, view: View::Hex, refresh: Refresh::Live, before: None }
    }
}

impl Settings {
    /// The grouping the row is shown in: the one chosen, or while a row is smaller, the row's
    /// size, until it's big enough again, the user's choice on 2026-12-11.
    pub fn grouping_in_use(&self) -> Grouping {
        match (self.row, self.grouping) {
            (RowBytes::Power(row), Grouping::Every(group)) => Grouping::Every(group.min(row)),
            (_, grouping) => grouping,
        }
    }

    /// Bytes in a group as shown, or `None` without a grouping.
    pub fn group_bytes(&self) -> Option<usize> {
        match self.grouping_in_use() {
            Grouping::None => None,
            Grouping::Every(power) => Some(1 << power),
        }
    }

    /// The cells `bytes` bytes take on a row.
    pub fn row_width(&self, bytes: usize) -> usize {
        let gaps = self.group_bytes().map_or(0, |group| bytes.div_ceil(group).saturating_sub(1));
        bytes * self.view.width() + gaps
    }

    /// The most bytes a row holds in `columns` cells, in whole groups.
    pub fn most_bytes(&self, columns: usize) -> usize {
        let group = self.group_bytes().unwrap_or(1);
        let mut bytes = 0;
        while self.row_width(bytes + group) <= columns {
            bytes += group;
        }
        bytes.max(1)
    }

    /// The largest power of 2 a row can be in `columns` cells, grouped as it would be.
    fn largest_power(&self, columns: usize) -> u8 {
        let fits = |power: u8| {
            let mut settings = *self;
            settings.set_row(RowBytes::Power(power));
            settings.row_width(1 << power) <= columns
        };
        (0..MOST_POWER).take_while(|&power| fits(power)).last().unwrap_or(0)
    }

    /// Bytes on a row in `columns` cells.
    pub fn row_bytes(&self, columns: usize) -> usize {
        match self.row {
            RowBytes::Power(power) => 1 << power,
            RowBytes::Full => self.most_bytes(columns),
        }
    }

    /// The row sizes offered: the powers of 2 that fit, then full width.
    pub fn row_choices(&self, columns: usize) -> impl Iterator<Item = RowBytes> {
        (0..=self.largest_power(columns)).map(RowBytes::Power).chain([RowBytes::Full])
    }

    /// The groupings offered: none, then every 1, 2, 4 or 8 bytes, as far as a row could be.
    pub fn grouping_choices(&self, columns: usize) -> impl Iterator<Item = Grouping> {
        let largest = self.largest_power(columns).min(LARGEST_GROUP);
        [Grouping::None].into_iter().chain((0..=largest).map(Grouping::Every))
    }

    /// Sets the row's size. A grouping bigger than it is kept, and shown smaller meanwhile.
    pub fn set_row(&mut self, row: RowBytes) {
        self.leave_instructions();
        self.row = row;
    }

    /// Sets the grouping, growing a row that would be smaller.
    pub fn set_grouping(&mut self, grouping: Grouping) {
        self.leave_instructions();
        self.grouping = grouping;
        if let (RowBytes::Power(row), Grouping::Every(group)) = (self.row, grouping) {
            self.row = RowBytes::Power(row.max(group));
        }
    }

    /// Shows groups as numbers or as stored.
    pub fn set_numbers(&mut self, as_numbers: bool) {
        self.leave_instructions();
        self.as_numbers = as_numbers;
    }

    /// Changes the view. Into instructions, the row, grouping and numbers are set to suit,
    /// and out of it they're put back.
    pub fn set_view(&mut self, view: View) {
        self.leave_instructions();
        if view == View::Instructions {
            self.before = Some(Before { row: self.row, grouping: self.grouping, as_numbers: self.as_numbers, view: self.view });
            (self.row, self.grouping, self.as_numbers) = (RowBytes::Power(INSTRUCTION_POWER), Grouping::Every(INSTRUCTION_POWER), true);
        }
        self.view = view;
    }

    /// Ends the instructions view, if it's on, putting back what it replaced.
    fn leave_instructions(&mut self) {
        if let Some(before) = self.before.take() {
            (self.row, self.grouping, self.as_numbers, self.view) = (before.row, before.grouping, before.as_numbers, before.view);
        }
    }

    /// Whether groups can be shown as numbers, which takes a grouping to say how big.
    pub fn numbers_allowed(&self) -> bool {
        self.grouping != Grouping::None
    }
}
