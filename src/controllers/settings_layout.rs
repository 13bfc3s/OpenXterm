//! How the Settings window arranges itself at a given width.
//!
//! The window is a list of pages beside the page being read, and every setting
//! is a row: what it is on the left, its control on the right. All of that
//! needs room, and the window can be made as narrow as 320 points, so each part
//! has a narrower form. Which form a width gets is decided here; the shell only
//! draws the answer.

/// The window width below which the page list keeps its icons and drops its
/// names, and the search box moves above the page.
pub const FULL_NAV_MIN_WINDOW: f32 = 620.0;

/// The page list's width with names, and with icons alone.
pub const FULL_NAV_WIDTH: f32 = 184.0;
pub const ICON_NAV_WIDTH: f32 = 44.0;

/// The widest a page's rows get. A control sits at the right-hand end of its
/// row, so in a maximized window an uncapped row puts it a hand's width of
/// empty space away from the words that say what it does.
pub const MAX_PAGE_WIDTH: f32 = 780.0;

/// The narrowest a setting's words may be squeezed to by the control beside
/// them. Below this a sentence breaks every two or three words.
pub const MIN_ROW_TEXT: f32 = 210.0;

/// Space kept between a setting's words and its control.
pub const ROW_GAP: f32 = 20.0;

/// The narrowest a scheme card gets, and the space between two.
pub const MIN_CARD_WIDTH: f32 = 138.0;
pub const CARD_GAP: f32 = 10.0;

/// Whether the page list has room for the pages' names.
pub fn nav_shows_names(window_width: f32) -> bool {
    window_width >= FULL_NAV_MIN_WINDOW
}

/// How wide the page draws in the space it is given.
pub fn page_width(available: f32) -> f32 {
    available.clamp(0.0, MAX_PAGE_WIDTH)
}

/// Where a setting's control goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowShape {
    /// At the right-hand end, with the words wrapped to `text_width`.
    Beside { text_width: f32 },
    /// On a line of its own under the words, which get the whole width.
    Below,
}

/// The shape of a row `width` wide whose control is `control_width` wide.
pub fn row_shape(width: f32, control_width: f32) -> RowShape {
    let text_width = width - control_width - ROW_GAP;
    if text_width >= MIN_ROW_TEXT {
        RowShape::Beside { text_width }
    } else {
        RowShape::Below
    }
}

/// How many scheme cards fit across `width`, and how wide each is so that the
/// row ends where the page does.
pub fn card_columns(width: f32) -> (usize, f32) {
    let columns = (((width + CARD_GAP) / (MIN_CARD_WIDTH + CARD_GAP)).floor() as usize).max(1);
    let gaps = CARD_GAP * (columns - 1) as f32;
    (columns, ((width - gaps) / columns as f32).max(1.0).floor())
}
