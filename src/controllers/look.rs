//! Which of the two looks the window wears, and what the modern one is made
//! of: its surfaces, worked out from any color scheme, and its sizes.
//!
//! The Legacy Look is the one OpenXterm had up to 0.6.0. It is kept whole
//! behind Settings > Appearance > Legacy look, so nothing here may change how
//! it draws. The modern look paints the same window from the same schemes with
//! fewer lines: surfaces are told apart by a small step in shade, borders are
//! hairlines, and the accent marks only what is selected, focused or on.

use super::theme_palette::{contrast_ratio, ensure_contrast, mix, ChromePalette, Rgb};

/// How the window is drawn.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Look {
    #[default]
    Modern,
    /// Outlined buttons, gradients and the lighter font, as before 0.7.0.
    Legacy,
}

/// The modern look's corner radii. A control inside a card is rounded less
/// than the card, so the two curves stay parallel.
pub const CONTROL_RADIUS: u8 = 6;
pub const MENU_RADIUS: u8 = 8;
pub const CARD_RADIUS: u8 = 10;

/// The height of a row in the modern look's lists: sessions, tools, snippets.
pub const ROW_HEIGHT: f32 = 26.0;

/// The modern look's activity rail: a square button and its margins.
pub const RAIL_WIDTH: f32 = 36.0;
pub const RAIL_BUTTON: f32 = 28.0;

const BLACK: Rgb = [0, 0, 0];
const WHITE: Rgb = [255, 255, 255];

/// What reads as an outline on purpose. A scheme that draws its outlines this
/// strongly (High contrast) keeps them instead of getting hairlines.
const DELIBERATE_OUTLINE: f32 = 7.0;

/// The modern look's colors, worked out from a [`ChromePalette`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Surfaces {
    pub dark: bool,
    /// The toolbar, tab strip and pages: the scheme's own panel color.
    pub base: Rgb,
    /// The sidebar and rail, a step back from the base.
    pub side: Rgb,
    /// Menus, dialogs and cards, a step in front of it.
    pub raised: Rgb,
    /// Text fields.
    pub field: Rgb,
    /// Every other row of a table.
    pub stripe: Rgb,
    /// The line between two surfaces.
    pub hairline: Rgb,
    /// The line around a control.
    pub edge: Rgb,
    pub control: Rgb,
    pub control_hover: Rgb,
    pub control_press: Rgb,
    /// An empty checkbox, a slider's rail, a switch that is off.
    pub track: Rgb,
    /// Under what is selected.
    pub selected: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
    pub weak: Rgb,
    pub error: Rgb,
    pub warning: Rgb,
}

/// The palettes behind System, Dark and Light in the modern look. The Legacy
/// Look uses the toolkit's own for these three; the accent here is the blue of
/// OpenXterm's icon.
pub const fn stock_palette(dark: bool) -> ChromePalette {
    if dark {
        ChromePalette {
            dark: true,
            background: [22, 23, 25],
            panel: [28, 29, 32],
            inset: [19, 20, 22],
            striped: [33, 34, 38],
            widget: [42, 43, 48],
            widget_hover: [52, 54, 59],
            widget_active: [62, 64, 70],
            outline: [58, 60, 66],
            text: [236, 236, 238],
            accent: [100, 178, 250],
        }
    } else {
        ChromePalette {
            dark: false,
            background: [255, 255, 255],
            panel: [250, 250, 251],
            inset: [255, 255, 255],
            striped: [244, 244, 246],
            widget: [238, 238, 241],
            widget_hover: [229, 229, 233],
            widget_active: [218, 218, 224],
            outline: [212, 212, 218],
            text: [27, 28, 32],
            accent: [18, 102, 204],
        }
    }
}

/// The modern look's surfaces for `palette`.
///
/// Every step is a blend toward the scheme's own text color, so a warm scheme
/// gets warm greys and a blue one blue greys, and any scheme works, the user's
/// own included. Only [`readable`] moves the text itself.
pub fn surfaces(palette: &ChromePalette) -> Surfaces {
    let ChromePalette {
        dark,
        panel: base,
        text,
        accent,
        ..
    } = *palette;
    let step = |on_dark: f32, on_light: f32| mix(base, text, if dark { on_dark } else { on_light });
    let outlined = contrast_ratio(palette.outline, base) >= DELIBERATE_OUTLINE;
    let line = |on_dark: f32, on_light: f32| {
        if outlined {
            palette.outline
        } else {
            step(on_dark, on_light)
        }
    };
    Surfaces {
        dark,
        base,
        side: if dark {
            mix(base, BLACK, 0.2)
        } else {
            step(0.0, 0.035)
        },
        raised: if dark {
            step(0.045, 0.0)
        } else {
            mix(base, WHITE, 0.6)
        },
        field: palette.inset,
        stripe: step(0.03, 0.025),
        hairline: line(0.10, 0.10),
        edge: line(0.17, 0.18),
        control: step(0.08, 0.045),
        control_hover: step(0.13, 0.085),
        control_press: step(0.19, 0.13),
        track: step(0.24, 0.24),
        selected: mix(base, accent, if dark { 0.24 } else { 0.15 }),
        accent,
        text,
        weak: mix(text, base, 0.34),
        error: if dark { [248, 113, 113] } else { [190, 32, 38] },
        warning: if dark { [230, 160, 60] } else { [150, 84, 0] },
    }
}

/// The surfaces for a scheme the user made: each color they picked is used as
/// they picked it, and only what a scheme has no slot for is worked out.
pub fn chosen_surfaces(palette: &ChromePalette) -> Surfaces {
    Surfaces {
        raised: palette.background,
        stripe: palette.striped,
        hairline: mix(palette.panel, palette.outline, 0.5),
        edge: palette.outline,
        control: palette.widget,
        control_hover: palette.widget_hover,
        control_press: palette.widget_active,
        ..surfaces(palette)
    }
}

/// `surfaces` with its text and accent moved just far enough to meet WCAG AA
/// everywhere they are used: 4.5:1 for text, on every surface text sits on.
/// The surfaces themselves are the scheme's character and never move.
pub fn readable(mut surfaces: Surfaces) -> Surfaces {
    // The control fills last: they lie nearest the text, so they decide.
    let under_text = [
        surfaces.base,
        surfaces.side,
        surfaces.raised,
        surfaces.field,
        surfaces.stripe,
        surfaces.selected,
        surfaces.control,
        surfaces.control_hover,
        surfaces.control_press,
    ];
    let on_all = |color: Rgb, under: &[Rgb]| {
        under
            .iter()
            .fold(color, |color, below| ensure_contrast(color, *below, 4.5))
    };
    surfaces.text = on_all(surfaces.text, &under_text);
    surfaces.weak = on_all(surfaces.weak, &under_text[..7]);
    // Links and the focus ring sit on pages, panels, menus and cards, and
    // selected text in a field is drawn in the accent over its own tint.
    surfaces.accent = on_all(surfaces.accent, &under_text[..6]);
    surfaces.error = on_all(surfaces.error, &under_text[..5]);
    surfaces.warning = on_all(surfaces.warning, &under_text[..5]);
    surfaces
}

/// Black or white, whichever reads better on `fill`. The better of the two is
/// never under 4.5:1.
pub fn text_on(fill: Rgb) -> Rgb {
    if contrast_ratio(WHITE, fill) >= contrast_ratio(BLACK, fill) {
        WHITE
    } else {
        BLACK
    }
}

/// A session's own color as the tint behind its tab: enough to tell two hosts
/// apart, and less where more would make `title` hard to read on it.
pub fn session_tint(below: Rgb, color: Rgb, title: Rgb, active: bool) -> Rgb {
    let mut share: f32 = if active { 0.30 } else { 0.12 };
    loop {
        let fill = mix(below, color, share);
        if share <= 0.0 || contrast_ratio(title, fill) >= 4.5 {
            return fill;
        }
        share = (share - 0.03).max(0.0);
    }
}

/// A session's own color for its icon, kept visible (3:1) on `below`.
pub fn session_mark(below: Rgb, color: Rgb) -> Rgb {
    ensure_contrast(color, below, 3.0)
}
