//! Which columns a file listing shows at a given width.
//!
//! The Remote files sidebar is about 240 points wide, and all five columns
//! need nearly twice that. Drawn anyway, Type and Modified ran off the edge
//! and the Name column was squeezed. So a listing shows the columns that fit,
//! in order of how often they answer the question at hand: the name always,
//! then size, then when it changed, then what kind it is (the icon already
//! says folder or file), then permissions. Whatever a narrow listing hides is
//! still on the row's hover card.

/// A column of a file listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Size,
    Type,
    Modified,
    Permissions,
}

impl Column {
    /// Every column, in the order they are drawn left to right.
    pub const ALL: [Column; 5] = [
        Column::Name,
        Column::Size,
        Column::Type,
        Column::Modified,
        Column::Permissions,
    ];

    /// The header text.
    pub fn title(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Size => "Size",
            Column::Type => "Type",
            Column::Modified => "Modified",
            Column::Permissions => "Permissions",
        }
    }

    /// Room the column needs, in points, for typical values: `12.3 MiB`,
    /// `2026-10-28`, `rwxr-xr-x`. Name's is the least worth keeping.
    pub fn width(self) -> f32 {
        match self {
            Column::Name => 110.0,
            Column::Size => 60.0,
            Column::Type => 56.0,
            Column::Modified => 76.0,
            Column::Permissions => 80.0,
        }
    }
}

/// Which columns are given up first as the listing narrows: the last goes
/// first. Name is never given up.
const PRIORITY: [Column; 4] = [
    Column::Size,
    Column::Modified,
    Column::Type,
    Column::Permissions,
];

/// The columns to draw in `width` points, with `spacing` between columns, in
/// drawing order. A column is shown only if every column ahead of it in
/// priority is too, so the set changes one column at a time as the width
/// does.
pub fn listing_columns(width: f32, spacing: f32) -> Vec<Column> {
    let mut used = Column::Name.width();
    let mut shown = vec![Column::Name];
    for column in PRIORITY {
        used += spacing + column.width();
        if used > width {
            break;
        }
        shown.push(column);
    }
    Column::ALL
        .into_iter()
        .filter(|column| shown.contains(column))
        .collect()
}
