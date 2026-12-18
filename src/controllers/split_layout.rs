//! How a split tab arranges its panes.
//!
//! Two things stopped being true when panes became viewports, and both live
//! here rather than in the shell.
//!
//! **A split is no longer a direction.** It was one axis with a side: panes
//! went right, or they went down, and `PaneSplitDirection` said which. A grid
//! has no side, so the concept is an *orientation* — the shape the panes are
//! arranged in — and "right"/"down" become "columns"/"rows", which is what
//! they always meant.
//!
//! **Pane count is no longer bounded by size.** It used to be: a minimum
//! fraction of one-tenth of the axis capped a tab at ten panes, and splitting
//! past that reported an error about the minimum. That rule cannot express a
//! grid, where twenty-four panes are five rows of five and no pane is a
//! fraction of any single axis at all. The cap is a stated maximum now, and
//! the minimum fraction goes back to being what it should always have been: a
//! constraint on *dragging a divider*, not on how many panes may exist.

/// The shape a split tab arranges its panes in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SplitOrientation {
    /// Side by side, dividing the width. The old `Right`.
    #[default]
    Columns,
    /// Stacked, dividing the height. The old `Down`.
    Rows,
    /// Row-major cells over both axes.
    Grid,
}

impl SplitOrientation {
    /// The label the orientation button wears: `[ | ]`, `[--]`, `[-|-]`.
    ///
    /// Drawn as text rather than an icon because it is a *diagram* of the
    /// layout — a reader works out what it does from the shape without being
    /// told, which no glyph in the icon set manages.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Columns => "[ | ]",
            Self::Rows => "[\u{2014}]",
            Self::Grid => "[-|-]",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Columns => "Columns",
            Self::Rows => "Rows",
            Self::Grid => "Grid",
        }
    }
}

/// The next orientation in the cycle: columns, rows, grid, columns.
///
/// A cycle rather than a picker because there are three of them and the button
/// shows the current one; a menu would cost a click to say what a glyph
/// already says.
pub const fn next_orientation(current: SplitOrientation) -> SplitOrientation {
    match current {
        SplitOrientation::Columns => SplitOrientation::Rows,
        SplitOrientation::Rows => SplitOrientation::Grid,
        SplitOrientation::Grid => SplitOrientation::Columns,
    }
}

/// The most panes one split tab may hold.
///
/// A stated limit, not a consequence of a minimum size. Twenty-four is what
/// the feature asked for; past it the (+) control stops rather than producing
/// cells too small to read. In a grid that is five rows of five with one cell
/// spare, which is what `ceil(sqrt(n))` columns gives.
pub const MAX_SPLIT_PANES: usize = 24;

/// A split tab always has at least one pane, even a blank one: zero panes is
/// a tab that cannot be drawn or focused.
pub const MIN_SPLIT_PANES: usize = 1;

/// Hold a pane count inside the range a split tab may have.
pub const fn clamp_pane_count(count: usize) -> usize {
    if count < MIN_SPLIT_PANES {
        MIN_SPLIT_PANES
    } else if count > MAX_SPLIT_PANES {
        MAX_SPLIT_PANES
    } else {
        count
    }
}

/// Whether (+) may add another pane.
pub const fn can_add_pane(count: usize) -> bool {
    count < MAX_SPLIT_PANES
}

/// Whether (−) may drop one.
pub const fn can_remove_pane(count: usize) -> bool {
    count > MIN_SPLIT_PANES
}

/// The smallest grid there is. Two panes laid out in one row of two would be
/// a column split wearing a different name, and the feature says what a grid
/// with fewer panes than this looks like: *"if you are in grid orientation and
/// there are fewer panes than 4 leave the missing panes blank"*. Four is the
/// floor that sentence describes, and it is what makes the orientation button
/// visibly do something at the two panes a new split tab opens with.
pub const MIN_GRID_CELLS: usize = 4;

/// The grid's shape for `count` panes, as `(rows, columns)`.
///
/// Columns first, so the cells stay as close to square as the count allows and
/// a row is never left with a single straggler when a wider row would do:
/// three panes are 2x2 with one cell blank, not 3x1. That blank is the
/// feature's own example, and it falls out of the shape rather than being a
/// special case.
pub fn grid_dims(count: usize) -> (usize, usize) {
    let count = count.max(1);
    let columns = ((count as f64).sqrt().ceil() as usize).max(2);
    let rows = count.div_ceil(columns).max(2);
    (rows, columns)
}

/// How many cells the grid draws for `count` panes — always `rows * columns`,
/// so the trailing ones are blank rather than absent.
///
/// The draw path iterates this rather than the pane count, which is what makes
/// the blank cell a consequence of the shape instead of a case to handle.
pub fn grid_cells(count: usize) -> usize {
    let (rows, columns) = grid_dims(count);
    rows * columns
}

/// Whether this orientation lays panes out along one axis, with dividers the
/// user can drag.
///
/// What the grid lacks is not the dividers but the axis: its cells are equal by
/// construction, and there is no single dimension for a fraction to be a
/// fraction *of*. Columns and rows keep `equal_split_fractions` and their
/// draggable shares; the grid reserves no room for a divider because it has
/// none to draw.
pub const fn is_single_axis(orientation: SplitOrientation) -> bool {
    matches!(
        orientation,
        SplitOrientation::Columns | SplitOrientation::Rows
    )
}

/// The fewest panes `orientation` may be shown with.
///
/// A grid's floor is [`MIN_GRID_CELLS`] rather than [`MIN_SPLIT_PANES`]. The
/// original feature said a grid with fewer than four panes "leaves the missing
/// panes blank", and that is what it did: the draw path painted the shape's
/// remaining cells as inert filler. A filler cell looks exactly like a blank
/// *pane* and is the one thing on screen that cannot be bound to, so users
/// clicked it and nothing happened. Giving the grid four real panes says the
/// same thing about the shape and leaves every cell in it usable.
pub const fn min_panes_for(orientation: SplitOrientation) -> usize {
    match orientation {
        SplitOrientation::Grid => MIN_GRID_CELLS,
        SplitOrientation::Columns | SplitOrientation::Rows => MIN_SPLIT_PANES,
    }
}

/// The pane count a grid holding at least `count` panes fills its shape with.
///
/// A grid draws `rows * columns` cells whatever the pane count, so any count
/// that is not itself a whole shape leaves cells over. Rounding the count up to
/// the shape is what makes every drawn cell a pane, and it gives the grid a
/// ladder of counts — 4, 6, 9, 12, 16, 20 — each one row or one column bigger
/// than the last.
///
/// The top of the ladder is the exception the cap forces: `ceil(sqrt(24))` is
/// five columns and five rows, so the last rung is [`MAX_SPLIT_PANES`] panes in
/// a 25-cell shape with a single filler cell. That is the only place one is
/// still drawn.
pub fn grid_pane_count(count: usize) -> usize {
    grid_cells(count.max(MIN_GRID_CELLS)).min(MAX_SPLIT_PANES)
}

/// Hold a pane count inside the range `orientation` may have, rounding a grid
/// up to a full shape. What a tab's pane count is fitted to when it opens, when
/// it is restored, and when the orientation button lands it on a grid.
pub fn pane_count_for(orientation: SplitOrientation, count: usize) -> usize {
    match orientation {
        SplitOrientation::Grid => grid_pane_count(count),
        SplitOrientation::Columns | SplitOrientation::Rows => clamp_pane_count(count),
    }
}

/// The pane count after (+), for an orientation.
///
/// One more along an axis; the next shape up in a grid, because five equal
/// cells do not tile a rectangle and a grid that stopped at five would be
/// back to drawing filler.
pub fn pane_count_after_add(orientation: SplitOrientation, count: usize) -> usize {
    match orientation {
        SplitOrientation::Grid => grid_pane_count(count.saturating_add(1)).max(count),
        SplitOrientation::Columns | SplitOrientation::Rows => {
            if can_add_pane(count) {
                count + 1
            } else {
                count
            }
        }
    }
}

/// The pane count after (−): one fewer along an axis, the next shape down in
/// a grid, and never below [`min_panes_for`].
pub fn pane_count_after_remove(orientation: SplitOrientation, count: usize) -> usize {
    match orientation {
        SplitOrientation::Grid => (MIN_GRID_CELLS..count)
            .rev()
            .map(grid_pane_count)
            .find(|full| *full < count)
            .unwrap_or(MIN_GRID_CELLS),
        SplitOrientation::Columns | SplitOrientation::Rows => {
            if can_remove_pane(count) {
                count - 1
            } else {
                count
            }
        }
    }
}

/// Whether (+) may grow a tab in this orientation.
pub fn can_add_pane_in(orientation: SplitOrientation, count: usize) -> bool {
    pane_count_after_add(orientation, count) > count
}

/// Whether (−) may shrink a tab in this orientation.
pub fn can_remove_pane_in(orientation: SplitOrientation, count: usize) -> bool {
    pane_count_after_remove(orientation, count) < count
}

/// A ready-made layout from the Split menu: a shape and how many panes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SplitPreset {
    pub orientation: SplitOrientation,
    pub panes: usize,
}

/// The Split menu's layouts, in menu order, with their labels. More panes in
/// a shape come from the + beside it.
pub const SPLIT_PRESETS: [(&str, SplitPreset); 3] = [
    (
        "Vertical \u{2014} side by side",
        SplitPreset {
            orientation: SplitOrientation::Columns,
            panes: 2,
        },
    ),
    (
        "Horizontal \u{2014} stacked",
        SplitPreset {
            orientation: SplitOrientation::Rows,
            panes: 2,
        },
    ),
    (
        "Grid \u{2014} 2\u{d7}2",
        SplitPreset {
            orientation: SplitOrientation::Grid,
            panes: 4,
        },
    ),
];

/// What is showing when the user asks to split.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitFrom {
    /// No terminal: Home, or a workspace page.
    Nothing,
    /// A terminal in a tab of its own.
    Terminal,
    /// A split tab, in this shape, with this many panes.
    Split {
        orientation: SplitOrientation,
        panes: usize,
    },
}

/// What a split does. The shell carries it out, then gives every pane that
/// is still blank a new local shell, so the user gets working terminals in
/// one step instead of a layout to fill one pane at a time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitPlan {
    /// Open a new split tab. `with_current` moves the terminal that was
    /// showing into its first pane, so splitting keeps what you were using.
    NewTab {
        orientation: SplitOrientation,
        panes: usize,
        with_current: bool,
    },
    /// Reshape the split tab already showing and grow it to `panes`. Never
    /// shrinks: panes hold sessions the user put there.
    Grow {
        orientation: SplitOrientation,
        panes: usize,
    },
}

/// Split once (the Split button, Ctrl+Shift+D, Ctrl+Shift+E): a terminal
/// becomes two panes in `orientation`, and a split tab gains one more pane
/// (a whole row or column in a grid) in its own shape.
pub fn split_once(from: SplitFrom, orientation: SplitOrientation) -> SplitPlan {
    match from {
        SplitFrom::Split {
            orientation: current,
            panes,
        } => SplitPlan::Grow {
            orientation: current,
            panes: pane_count_after_add(current, panes),
        },
        SplitFrom::Terminal | SplitFrom::Nothing => SplitPlan::NewTab {
            orientation,
            // Two: what you had, and one new pane beside it.
            panes: pane_count_for(orientation, 2),
            with_current: from == SplitFrom::Terminal,
        },
    }
}

/// Apply a layout from the Split menu.
pub fn split_into(from: SplitFrom, preset: SplitPreset) -> SplitPlan {
    let wanted = pane_count_for(preset.orientation, preset.panes);
    match from {
        SplitFrom::Split { panes, .. } => SplitPlan::Grow {
            orientation: preset.orientation,
            panes: pane_count_for(preset.orientation, wanted.max(panes)),
        },
        SplitFrom::Terminal | SplitFrom::Nothing => SplitPlan::NewTab {
            orientation: preset.orientation,
            panes: wanted,
            with_current: from == SplitFrom::Terminal,
        },
    }
}
