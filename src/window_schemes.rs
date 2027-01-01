//! Terminal schemes that match a window scheme, under the same name.
//!
//! Every window scheme OpenXterm draws or ports has one: here, or in
//! [`crate::term_render::BUILTIN_THEMES`] for the three that were there first.
//! The terminal.sexy collection is its own pair, see
//! [`crate::collection_schemes`].
//!
//! OpenXterm's own eight (Graphite, Ink, Ember and Moss, dark and light) have
//! their hues close to one lightness, so none shouts and none is lost: every
//! slot programs print text in reads at 4.5:1 or better, and the grey of
//! comments, slot 8, at 3.5:1. The ported ones are as published, except that
//! One Dark's white and bright black are its text and comment colors, where
//! the published file has comment grey for white and nearly the background
//! for bright black, and Solarized Light's text is the darker of its two, as
//! in the window scheme.

use std::borrow::Cow;

use eframe::egui::Color32;

use crate::term_render::TermTheme;
use crate::ui_prefs::UiThemeGroup;

/// One terminal scheme, its colors as `0xrrggbb`.
#[derive(Clone, Copy, Debug)]
pub struct WindowScheme {
    /// The window scheme's own name.
    pub name: &'static str,
    /// The section both are listed under.
    pub group: UiThemeGroup,
    pub background: u32,
    pub foreground: u32,
    /// The sixteen ANSI slots: normal in 0-7, bright in 8-15.
    pub ansi: [u32; 16],
}

impl WindowScheme {
    pub fn term_theme(&self) -> TermTheme {
        let color = |value: u32| {
            let [_, r, g, b] = value.to_be_bytes();
            Color32::from_rgb(r, g, b)
        };
        TermTheme {
            name: Cow::Borrowed(self.name),
            foreground: color(self.foreground),
            background: color(self.background),
            ansi: self.ansi.map(color),
        }
    }
}

pub const WINDOW_SCHEMES: [WindowScheme; 17] = [
    WindowScheme {
        name: "Graphite Dark",
        group: UiThemeGroup::House,
        background: 0x141415,
        foreground: 0xededed,
        ansi: [
            0x343537, 0xde6261, 0x73bf84, 0xd6ae57, 0x6aa6e3, 0xd188c1, 0x53bdc8, 0xdadbdc,
            0x7f8083, 0xfe8581, 0x96dfa5, 0xf5cf7d, 0x90c6fe, 0xf1a9e0, 0x7bdce7, 0xf6f7f7,
        ],
    },
    WindowScheme {
        name: "Graphite Light",
        group: UiThemeGroup::House,
        background: 0xfafafa,
        foreground: 0x171717,
        ansi: [
            0x1a1a1c, 0xa93f3c, 0x287a3b, 0x8b5d00, 0x3368aa, 0x924884, 0x037488, 0x6b6c6e,
            0x7f8083, 0x991b21, 0x026626, 0x724b00, 0x0e539d, 0x812d73, 0x015e6f, 0x3c3d3f,
        ],
    },
    WindowScheme {
        name: "Ink Dark",
        group: UiThemeGroup::House,
        background: 0x0b0d14,
        foreground: 0xeef0f5,
        ansi: [
            0x31353f, 0xdd616b, 0x5fc194, 0xd1b157, 0x63a8e1, 0xc98bcc, 0x53bdc3, 0xd7dbe2,
            0x7b808b, 0xfd848a, 0x85e1b5, 0xf0d17d, 0x88c8ff, 0xe8aceb, 0x7bdde2, 0xf5f7fb,
        ],
    },
    WindowScheme {
        name: "Ink Light",
        group: UiThemeGroup::House,
        background: 0xf5f7fa,
        foreground: 0x111827,
        ansi: [
            0x161b23, 0xa93e45, 0x057b4c, 0x895e01, 0x286aa8, 0x8b4b8f, 0x047583, 0x666c77,
            0x7a808b, 0x99192c, 0x01653d, 0x6f4c02, 0x005696, 0x79307f, 0x035f6b, 0x383d47,
        ],
    },
    WindowScheme {
        name: "Ember Dark",
        group: UiThemeGroup::House,
        background: 0x1a1613,
        foreground: 0xefe9de,
        ansi: [
            0x39352f, 0xd8695d, 0x92b972, 0xd7ad63, 0x5eabd7, 0xd689ae, 0x60bdb7, 0xdddad5,
            0x848078, 0xf78b7d, 0xb2d994, 0xf7cd87, 0x82cbf6, 0xf6aacd, 0x86ddd7, 0xf8f6f4,
        ],
    },
    WindowScheme {
        name: "Ember Light",
        group: UiThemeGroup::House,
        background: 0xf7f4ee,
        foreground: 0x1f1b16,
        ansi: [
            0x1e1a13, 0xa74339, 0x477629, 0x905a00, 0x0d6ea2, 0x994771, 0x07767b, 0x716b63,
            0x857f77, 0x97211c, 0x306300, 0x754901, 0x025a86, 0x882b5e, 0x016064, 0x423c35,
        ],
    },
    WindowScheme {
        name: "Moss Dark",
        group: UiThemeGroup::House,
        background: 0x101612,
        foreground: 0xe6ebe2,
        ansi: [
            0x323731, 0xd56b5f, 0x82bc83, 0xc5b568, 0x5badd0, 0xd28bb3, 0x6abdad, 0xd8dcd7,
            0x7d827b, 0xf48d80, 0xa4dba4, 0xe5d58c, 0x80cdef, 0xf1abd2, 0x8edccc, 0xf5f7f5,
        ],
    },
    WindowScheme {
        name: "Moss Light",
        group: UiThemeGroup::House,
        background: 0xf5f7f1,
        foreground: 0x1a1f17,
        ansi: [
            0x181c16, 0xa5453b, 0x34793d, 0x836202, 0x00709d, 0x954a76, 0x067773, 0x686e66,
            0x7d827a, 0x95251f, 0x07661f, 0x6b4f02, 0x025b80, 0x842f64, 0x02615d, 0x3a3f38,
        ],
    },
    WindowScheme {
        name: "Espresso",
        group: UiThemeGroup::House,
        background: 0x241a16,
        foreground: 0xe8d5c0,
        ansi: [
            0x3f322b, 0xcf7065, 0x9eb576, 0xd4ad71, 0x66accd, 0xd28da7, 0x70bbb1, 0xe2d8d3,
            0x8c7d75, 0xeb8e82, 0xbad294, 0xf0cb91, 0x86c8e8, 0xeeaac4, 0x90d7cd, 0xfbf6f3,
        ],
    },
    WindowScheme {
        name: "High Contrast",
        group: UiThemeGroup::House,
        background: 0x000000,
        foreground: 0xffffff,
        ansi: [
            0x262626, 0xfc6661, 0x81dd85, 0xe5cf4b, 0x6ec4ff, 0xf398eb, 0x3bdde5, 0xe5e5e5,
            0xa0a0a0, 0xff8a83, 0xa3faa5, 0xffed85, 0xb1deff, 0xfec5f8, 0x79f8ff, 0xffffff,
        ],
    },
    WindowScheme {
        name: "Nord",
        group: UiThemeGroup::Ported,
        background: 0x2e3440,
        foreground: 0xd8dee9,
        ansi: [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
            0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
        ],
    },
    WindowScheme {
        name: "Solarized Light",
        group: UiThemeGroup::Ported,
        background: 0xfdf6e3,
        foreground: 0x586e75,
        ansi: [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
        ],
    },
    WindowScheme {
        name: "Gruvbox Dark",
        group: UiThemeGroup::Ported,
        background: 0x282828,
        foreground: 0xebdbb2,
        ansi: [
            0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
            0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
        ],
    },
    WindowScheme {
        name: "Gruvbox Light",
        group: UiThemeGroup::Ported,
        background: 0xfbf1c7,
        foreground: 0x3c3836,
        ansi: [
            0xfdf4c1, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0x7c6f64,
            0x928374, 0x9d0006, 0x79740e, 0xb57614, 0x076678, 0x8f3f71, 0x427b58, 0x3c3836,
        ],
    },
    WindowScheme {
        name: "Dracula",
        group: UiThemeGroup::Ported,
        background: 0x282a36,
        foreground: 0xf8f8f2,
        ansi: [
            0x000000, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xbfbfbf,
            0x4d4d4d, 0xff6e67, 0x5af78e, 0xf4f99d, 0xcaa9fa, 0xff92d0, 0x9aedfe, 0xe6e6e6,
        ],
    },
    WindowScheme {
        name: "Tokyo Night",
        group: UiThemeGroup::Ported,
        background: 0x1a1b26,
        foreground: 0xc0caf5,
        ansi: [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
        ],
    },
    WindowScheme {
        name: "One Dark",
        group: UiThemeGroup::Ported,
        background: 0x282c34,
        foreground: 0xabb2bf,
        ansi: [
            0x2c323c, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
            0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
        ],
    },
];
