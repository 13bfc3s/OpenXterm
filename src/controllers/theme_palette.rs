//! Chrome palette derivation and readability math, in plain sRGB triples.
//!
//! Two jobs live here, both of them decisions the shell used to make inline:
//!
//! 1. **Deriving an application-chrome palette from a terminal color scheme.**
//!    A terminal scheme is a background, a foreground and sixteen ANSI slots;
//!    the window chrome needs ten surfaces. The expansion is a fixed ramp lifted
//!    from the scheme's own background toward its own foreground, plus an accent
//!    picked out of the bright ANSI slots. This was written for the nineteen
//!    imported schemes and is now offered for *any* scheme, including a
//!    hand-built custom one, which is why it had to leave the draw path.
//! 2. **Saying whether the result is readable.** A user building a scheme by
//!    eye has no way to know that their text-on-panel contrast landed at 2.4:1.
//!    [`contrast_ratio`] is the WCAG 2.1 formula and [`ContrastGrade`] is its
//!    verdict, so the editor can answer the question instead of leaving it to
//!    the user's monitor.
//!
//! Colors are `[u8; 3]` sRGB triples throughout - the same representation
//! `prefs.json` stores - so nothing here needs a display or a graphics type.

/// An sRGB color as stored in preferences: red, green, blue.
pub type Rgb = [u8; 3];

/// The ten chrome surfaces a UI scheme is made of, plus which base it sits on.
///
/// Field names match [`crate::ui_prefs::CustomUiThemeConfig`] so that deriving a
/// scheme and saving it as a custom one is a field-for-field copy rather than a
/// mapping someone has to keep correct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChromePalette {
    /// Whether the scheme is light-text-on-dark.
    pub dark: bool,
    /// Free-standing window/background fill.
    pub background: Rgb,
    /// Side/top/bottom panels and noninteractive widget fill.
    pub panel: Rgb,
    /// Text-edit and deep-inset backgrounds.
    pub inset: Rgb,
    /// Striped-row tint.
    pub striped: Rgb,
    /// Idle interactive widget fill.
    pub widget: Rgb,
    pub widget_hover: Rgb,
    pub widget_active: Rgb,
    /// Separators and widget outlines.
    pub outline: Rgb,
    pub text: Rgb,
    /// Selection, hyperlinks, and hovered/active outlines.
    pub accent: Rgb,
}

/// How far each surface sits from the scheme's background, toward its
/// foreground.
///
/// Toward the *foreground* rather than plain white, so a warm scheme gets warm
/// greys and a cool one cool greys - lifting toward white washes a scheme's
/// character out of exactly the surfaces that cover most of the window.
pub const SURFACE_PANEL: f32 = 0.05;
pub const SURFACE_STRIPED: f32 = 0.09;
pub const SURFACE_WIDGET: f32 = 0.13;
pub const SURFACE_WIDGET_HOVER: f32 = 0.21;
pub const SURFACE_OUTLINE: f32 = 0.32;
/// Text fields sit below the background rather than above it.
pub const SURFACE_INSET: f32 = 0.25;
/// How far a pressed widget is pulled toward the accent.
pub const SURFACE_ACTIVE: f32 = 0.45;

/// Blend `from` toward `to`.
///
/// Interpolation, never `channel + delta`: an offset underflows on pure black
/// and overflows on pure white, which silently inverts a ramp at exactly the
/// schemes most likely to hit it.
pub fn mix(from: Rgb, to: Rgb, t: f32) -> Rgb {
    let channel = |from: u8, to: u8| {
        let from = f32::from(from);
        (from + (f32::from(to) - from) * t).clamp(0.0, 255.0) as u8
    };
    [
        channel(from[0], to[0]),
        channel(from[1], to[1]),
        channel(from[2], to[2]),
    ]
}

/// Perceived brightness on the Rec. 601 weighting.
///
/// Used for the light-or-dark question and for picking readable label text, not
/// for contrast grading - see [`relative_luminance`] for that.
pub fn perceived_luma(color: Rgb) -> f32 {
    0.299 * f32::from(color[0]) + 0.587 * f32::from(color[1]) + 0.114 * f32::from(color[2])
}

/// Whether a scheme paints light text on a dark background.
///
/// Answered from the two colors rather than recorded beside them, so the flag
/// can never disagree with the palette it describes.
pub fn is_dark(background: Rgb, foreground: Rgb) -> bool {
    perceived_luma(background) < perceived_luma(foreground)
}

/// A scheme's signature color: the bright ANSI slot with the most chroma.
///
/// Bright white (slot 15) is skipped - it is a text color, not an accent. Chroma
/// rather than saturation, because saturation alone ranks a dark muddy red above
/// the vivid gold a scheme is actually recognised by: it picked `#8C4F4A` over
/// `#BC9D66` for Trim Yer Beard, which is the wrong answer.
pub fn accent_from_ansi(ansi: &[Rgb; 16], fallback: Rgb) -> Rgb {
    let chroma = |color: &Rgb| {
        let (r, g, b) = (color[0], color[1], color[2]);
        u32::from(r.max(g).max(b)) - u32::from(r.min(g).min(b))
    };
    ansi[9..15]
        .iter()
        .copied()
        .max_by_key(chroma)
        .unwrap_or(fallback)
}

/// Expand a terminal color scheme into a chrome palette.
///
/// The surface ramp is lifted from the scheme's own background by fixed steps
/// rather than read out of its ANSI greys. Schemes differ wildly in how much
/// room they leave between background and "bright black" - Gotham's are
/// `#0a0f14` and `#10151b` - so borrowing those slots would leave some schemes
/// with a chrome whose window, panels and widgets were indistinguishable.
/// Lifting guarantees a legible ramp, and starting from the scheme's own
/// background and aiming at its own foreground keeps the result recognisably
/// that scheme.
pub fn derive_chrome(background: Rgb, foreground: Rgb, ansi: &[Rgb; 16]) -> ChromePalette {
    let accent = accent_from_ansi(ansi, foreground);
    let surface = |t: f32| mix(background, foreground, t);
    let widget = surface(SURFACE_WIDGET);
    ChromePalette {
        dark: is_dark(background, foreground),
        background,
        panel: surface(SURFACE_PANEL),
        inset: mix(background, [0, 0, 0], SURFACE_INSET),
        striped: surface(SURFACE_STRIPED),
        widget,
        widget_hover: surface(SURFACE_WIDGET_HOVER),
        widget_active: mix(widget, accent, SURFACE_ACTIVE),
        outline: surface(SURFACE_OUTLINE),
        text: foreground,
        accent,
    }
}

/// How far a pressed button is pulled toward the accent in OpenXterm's own
/// schemes. Less than [`SURFACE_ACTIVE`]: Graphite's accent is as light as its
/// text, and text on a fill halfway there would be hard to read.
const OWN_ACTIVE: f32 = 0.18;

/// One of OpenXterm's own schemes: a page, the text on it, and one accent. The
/// surfaces are the same ramp an imported scheme gets.
const fn own_scheme(theme: crate::ui_prefs::UiTheme) -> Option<(Rgb, Rgb, Rgb)> {
    use crate::ui_prefs::UiTheme;

    Some(match theme {
        UiTheme::GraphiteDark => ([20, 20, 21], [237, 237, 237], [196, 196, 201]),
        UiTheme::GraphiteLight => ([250, 250, 250], [23, 23, 23], [64, 64, 69]),
        UiTheme::InkDark => ([11, 13, 20], [238, 240, 245], [74, 209, 209]),
        UiTheme::InkLight => ([245, 247, 250], [17, 24, 39], [6, 113, 122]),
        UiTheme::EmberDark => ([26, 22, 19], [239, 233, 222], [241, 142, 76]),
        UiTheme::EmberLight => ([247, 244, 238], [31, 27, 22], [174, 72, 25]),
        UiTheme::MossDark => ([16, 22, 18], [230, 235, 226], [148, 204, 141]),
        UiTheme::MossLight => ([245, 247, 241], [26, 31, 23], [52, 108, 53]),
        _ => return None,
    })
}

fn own_palette((page, text, accent): (Rgb, Rgb, Rgb)) -> ChromePalette {
    // Only the accent is read from the sixteen colors, and there is just one.
    let ramp = derive_chrome(page, text, &[accent; 16]);
    ChromePalette {
        // A light scheme's fields are lighter than its page, not darker.
        inset: if ramp.dark {
            ramp.inset
        } else {
            mix(page, [255, 255, 255], 0.6)
        },
        widget_active: mix(ramp.widget, accent, OWN_ACTIVE),
        ..ramp
    }
}

/// One channel's share of [`relative_luminance`], per WCAG 2.1.
fn linearize(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.1 relative luminance: sRGB linearized, then weighted.
///
/// Distinct from [`perceived_luma`] on purpose. Rec. 601 luma is a cheap
/// brightness estimate on gamma-encoded values and is the right tool for "would
/// black or white text read here". A *contrast ratio* is only defined against
/// linearized luminance, and using the gamma-encoded one instead reports
/// mid-tone pairs as far more contrasty than they are.
pub fn relative_luminance(color: Rgb) -> f32 {
    0.2126 * linearize(color[0]) + 0.7152 * linearize(color[1]) + 0.0722 * linearize(color[2])
}

/// The WCAG contrast ratio between two colors, from 1.0 (identical) to 21.0
/// (black against white). Symmetric in its arguments.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (relative_luminance(a), relative_luminance(b));
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// What a contrast ratio is good enough for.
///
/// The thresholds are WCAG 2.1's: 3:1 for large text and UI boundaries, 4.5:1
/// for body text at AA, 7:1 at AAA. A terminal renders body text at small sizes,
/// so [`ContrastGrade::AaLarge`] is a warning here, not a pass.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ContrastGrade {
    /// Below 3:1. Not usable for text at any size.
    Fail,
    /// 3:1 or better: large text and outlines only.
    AaLarge,
    /// 4.5:1 or better: AA for body text.
    Aa,
    /// 7:1 or better: AAA for body text.
    Aaa,
}

impl ContrastGrade {
    pub fn from_ratio(ratio: f32) -> Self {
        if ratio >= 7.0 {
            Self::Aaa
        } else if ratio >= 4.5 {
            Self::Aa
        } else if ratio >= 3.0 {
            Self::AaLarge
        } else {
            Self::Fail
        }
    }

    /// Short badge text for the settings readout.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fail => "too low",
            Self::AaLarge => "large text only",
            Self::Aa => "AA",
            Self::Aaa => "AAA",
        }
    }

    /// One line saying what the grade means for the pane's own text, phrased for
    /// someone who has never read WCAG.
    pub const fn advice(self) -> &'static str {
        match self {
            Self::Fail => "Text on this surface will be hard to read. Aim for 4.5:1 or better.",
            Self::AaLarge => {
                "Readable at heading sizes but thin for terminal text; 4.5:1 is the target."
            }
            Self::Aa => "Meets the AA target for body text.",
            Self::Aaa => "Meets the stricter AAA target for body text.",
        }
    }

    /// Whether body text at terminal sizes is legible at this grade.
    pub const fn passes_body_text(self) -> bool {
        matches!(self, Self::Aa | Self::Aaa)
    }
}

/// A contrast measurement, ready to print.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContrastReading {
    /// What the text sits on, for the row label.
    pub surface: &'static str,
    pub ratio: f32,
    pub grade: ContrastGrade,
}

impl ContrastReading {
    /// `"Panels  4.9:1  AA"` - the whole row as one string.
    pub fn summary(&self) -> String {
        format!(
            "{}: {:.1}:1 ({})",
            self.surface,
            self.ratio,
            self.grade.label()
        )
    }
}

/// Measure a chrome palette's text against the three surfaces most of the
/// window is covered by.
///
/// Only three, and these three: the window behind free-standing content, the
/// panels that hold the chrome, and the idle widget fill that every button and
/// field starts from. Reporting all ten would bury the two that decide whether
/// the scheme is usable.
pub fn chrome_contrast(palette: &ChromePalette) -> [ContrastReading; 3] {
    let reading = |surface: &'static str, background: Rgb| {
        let ratio = contrast_ratio(palette.text, background);
        ContrastReading {
            surface,
            ratio,
            grade: ContrastGrade::from_ratio(ratio),
        }
    };
    [
        reading("Window", palette.background),
        reading("Panels", palette.panel),
        reading("Widgets", palette.widget),
    ]
}

/// The weakest reading in a set, which is what decides whether a scheme is
/// usable. Ties keep the earlier surface, so the summary names the same one
/// every time rather than reordering under a rounding change.
pub fn weakest(readings: &[ContrastReading]) -> Option<ContrastReading> {
    readings.iter().copied().reduce(|worst, next| {
        if next.ratio < worst.ratio {
            next
        } else {
            worst
        }
    })
}

/// Measure a terminal scheme: its foreground on its background, then each ANSI
/// slot on that same background.
///
/// A terminal scheme fails differently from a chrome one. Its body text is a
/// single pair, but any of the sixteen slots can be the color an application
/// picks for something important - and a slot that vanishes into the background
/// is the defect users describe as "my prompt disappeared".
pub fn terminal_contrast(background: Rgb, foreground: Rgb, ansi: &[Rgb; 16]) -> TerminalContrast {
    let ratio = contrast_ratio(foreground, background);
    let mut illegible = Vec::new();
    for (index, slot) in ansi.iter().enumerate() {
        if contrast_ratio(*slot, background) < 3.0 {
            illegible.push(index);
        }
    }
    TerminalContrast {
        text_ratio: ratio,
        text_grade: ContrastGrade::from_ratio(ratio),
        illegible_ansi: illegible,
    }
}

/// What [`terminal_contrast`] found.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalContrast {
    pub text_ratio: f32,
    pub text_grade: ContrastGrade,
    /// ANSI slot indices under 3:1 against the background, in slot order.
    ///
    /// Slot 0 is ordinary: "black" against a dark background is meant to be
    /// nearly invisible, which is why this is reported rather than treated as an
    /// error.
    pub illegible_ansi: Vec<usize>,
}

impl TerminalContrast {
    /// One line for the settings readout.
    pub fn summary(&self) -> String {
        let mut line = format!(
            "Text on background: {:.1}:1 ({})",
            self.text_ratio,
            self.text_grade.label()
        );
        if !self.illegible_ansi.is_empty() {
            let slots: Vec<String> = self
                .illegible_ansi
                .iter()
                .map(|slot| slot.to_string())
                .collect();
            line.push_str(&format!(
                " \u{2014} low contrast on ANSI {}",
                slots.join(", ")
            ));
        }
        line
    }
}

impl ChromePalette {
    /// Read a user's saved custom scheme. Field-for-field: the config type was
    /// named after these slots so hand-editing `prefs.json` is predictable.
    pub fn from_config(cfg: &crate::ui_prefs::CustomUiThemeConfig) -> Self {
        Self {
            dark: cfg.dark,
            background: cfg.background,
            panel: cfg.panel,
            inset: cfg.inset,
            striped: cfg.striped,
            widget: cfg.widget,
            widget_hover: cfg.widget_hover,
            widget_active: cfg.widget_active,
            outline: cfg.outline,
            text: cfg.text,
            accent: cfg.accent,
        }
    }

    /// Save this palette as a named custom scheme - the other direction of
    /// [`ChromePalette::from_config`], and what "derive a chrome scheme from
    /// this color scheme" produces.
    pub fn to_config(self, name: String) -> crate::ui_prefs::CustomUiThemeConfig {
        crate::ui_prefs::CustomUiThemeConfig {
            name,
            dark: self.dark,
            background: self.background,
            panel: self.panel,
            inset: self.inset,
            striped: self.striped,
            widget: self.widget,
            widget_hover: self.widget_hover,
            widget_active: self.widget_active,
            outline: self.outline,
            text: self.text,
            accent: self.accent,
        }
    }

    /// Replace the accent, and pull the pressed-widget fill along with it.
    ///
    /// The pressed state is derived from the accent everywhere else, so leaving
    /// it behind would make an overridden accent look like a bug: the selection
    /// and the links change color and the button you just pressed does not.
    pub fn with_accent(mut self, accent: Rgb) -> Self {
        self.accent = accent;
        self.widget_active = mix(self.widget, accent, SURFACE_ACTIVE);
        self
    }

    /// The five slots the theme picker previews, in reading order: the window,
    /// a panel over it, an idle widget, the accent, and the text.
    ///
    /// Five because that is the smallest set in which two schemes that differ
    /// meaningfully always look different - the surfaces say how light the
    /// scheme is, the accent says what color it is, and the text says whether it
    /// will read.
    pub const fn swatches(&self) -> [Rgb; 5] {
        [
            self.background,
            self.panel,
            self.widget,
            self.accent,
            self.text,
        ]
    }
}

/// The palette for a built-in UI theme, or `None` for the three that defer to
/// the toolkit's own (`System`, `Dark`, `Light`).
///
/// A collection theme is *derived* from its published scheme here rather than
/// transcribed, so "this is Gotham" stays a true statement and adding a scheme
/// stays a paste. The hand-written ones are ports and are listed out; the match
/// is exhaustive so a new variant has to be placed rather than silently landing
/// wherever a fallback arm said.
pub fn palette_for(theme: crate::ui_prefs::UiTheme) -> Option<ChromePalette> {
    use crate::ui_prefs::UiTheme;

    let palette = match theme {
        // The toolkit's own palettes; the shell asks it for those directly.
        UiTheme::System | UiTheme::Dark | UiTheme::Light => return None,
        UiTheme::GraphiteDark
        | UiTheme::GraphiteLight
        | UiTheme::InkDark
        | UiTheme::InkLight
        | UiTheme::EmberDark
        | UiTheme::EmberLight
        | UiTheme::MossDark
        | UiTheme::MossLight => own_palette(own_scheme(theme)?),
        UiTheme::OpenXtermDark => ChromePalette {
            dark: true,
            background: [14, 15, 17],
            panel: [22, 24, 28],
            inset: [10, 11, 13],
            striped: [28, 31, 36],
            widget: [34, 38, 44],
            widget_hover: [44, 49, 58],
            widget_active: [54, 60, 71],
            outline: [58, 64, 72],
            text: [220, 220, 220],
            accent: [90, 160, 230],
        },
        UiTheme::Nord => ChromePalette {
            dark: true,
            background: [46, 52, 64],
            panel: [59, 66, 82],
            inset: [39, 44, 54],
            striped: [67, 76, 94],
            widget: [67, 76, 94],
            widget_hover: [76, 86, 106],
            widget_active: [94, 129, 172],
            outline: [76, 86, 106],
            text: [216, 222, 233],
            accent: [136, 192, 208],
        },
        UiTheme::SolarizedDark => ChromePalette {
            dark: true,
            background: [0, 43, 54],
            panel: [7, 54, 66],
            inset: [0, 37, 46],
            striped: [7, 54, 66],
            widget: [10, 58, 71],
            widget_hover: [14, 70, 83],
            widget_active: [38, 139, 210],
            outline: [88, 110, 117],
            text: [147, 161, 161],
            accent: [38, 139, 210],
        },
        UiTheme::GruvboxDark => ChromePalette {
            dark: true,
            background: [40, 40, 40],
            panel: [60, 56, 54],
            inset: [29, 32, 33],
            striped: [60, 56, 54],
            widget: [80, 73, 69],
            widget_hover: [102, 92, 84],
            widget_active: [215, 153, 33],
            outline: [102, 92, 84],
            text: [235, 219, 178],
            accent: [250, 189, 47],
        },
        UiTheme::HighContrast => ChromePalette {
            dark: true,
            background: [0, 0, 0],
            panel: [0, 0, 0],
            inset: [0, 0, 0],
            striped: [12, 12, 12],
            widget: [26, 26, 26],
            widget_hover: [51, 51, 51],
            widget_active: [255, 255, 0],
            outline: [255, 255, 255],
            text: [255, 255, 255],
            accent: [255, 255, 0],
        },
        UiTheme::Dracula => ChromePalette {
            dark: true,
            background: [33, 34, 44],
            panel: [40, 42, 54],
            inset: [25, 26, 33],
            striped: [49, 52, 66],
            widget: [68, 71, 90],
            widget_hover: [86, 90, 113],
            widget_active: [189, 147, 249],
            outline: [98, 114, 164],
            text: [248, 248, 242],
            accent: [189, 147, 249],
        },
        UiTheme::TokyoNight => ChromePalette {
            dark: true,
            background: [22, 22, 30],
            panel: [26, 27, 38],
            inset: [16, 16, 20],
            striped: [31, 35, 53],
            widget: [41, 46, 66],
            widget_hover: [52, 58, 85],
            widget_active: [122, 162, 247],
            outline: [59, 66, 97],
            text: [192, 202, 245],
            accent: [122, 162, 247],
        },
        UiTheme::OneDark => ChromePalette {
            dark: true,
            background: [33, 37, 43],
            panel: [40, 44, 52],
            inset: [27, 31, 39],
            striped: [47, 52, 62],
            widget: [62, 68, 81],
            widget_hover: [75, 82, 99],
            widget_active: [97, 175, 239],
            outline: [75, 82, 99],
            text: [171, 178, 191],
            accent: [97, 175, 239],
        },
        // The two light palettes hold their press state to a tinted step rather
        // than the saturated accent: every state's label is drawn in `text`, and
        // dark text on a fully saturated fill is the one combination that loses
        // contrast on a light theme.
        UiTheme::SolarizedLight => ChromePalette {
            dark: false,
            background: [253, 246, 227],
            panel: [238, 232, 213],
            inset: [253, 246, 227],
            striped: [230, 223, 200],
            widget: [224, 216, 191],
            widget_hover: [211, 203, 176],
            widget_active: [192, 214, 228],
            outline: [147, 161, 161],
            text: [88, 110, 117],
            accent: [38, 139, 210],
        },
        UiTheme::GruvboxLight => ChromePalette {
            dark: false,
            background: [251, 241, 199],
            panel: [235, 219, 178],
            inset: [251, 241, 199],
            striped: [227, 214, 173],
            widget: [213, 196, 161],
            widget_hover: [200, 183, 149],
            widget_active: [216, 189, 125],
            outline: [189, 174, 147],
            text: [60, 56, 54],
            accent: [181, 118, 20],
        },
        // Actual coffee: every other named dark palette is a blue or a
        // desaturated olive, so nothing in the set was warm. The press state is
        // a mid-brown rather than the caramel accent, which would not hold the
        // cream text.
        UiTheme::Espresso => ChromePalette {
            dark: true,
            background: [26, 18, 16],
            panel: [36, 26, 22],
            inset: [18, 12, 10],
            striped: [46, 33, 27],
            widget: [58, 42, 34],
            widget_hover: [77, 56, 45],
            widget_active: [107, 74, 51],
            outline: [92, 68, 54],
            text: [232, 213, 192],
            accent: [217, 154, 91],
        },
        // Derived from their published schemes rather than transcribed, so
        // there is nothing to keep in sync and nothing to get wrong. Listed one
        // by one rather than caught by a wildcard, so the match stays
        // exhaustive and a new hand-written palette still has to be placed.
        UiTheme::Monokai
        | UiTheme::Gotham
        | UiTheme::Hybrid
        | UiTheme::TrimYerBeard
        | UiTheme::SweetLove
        | UiTheme::Dawn
        | UiTheme::Hund
        | UiTheme::Invisibone
        | UiTheme::Jmbi
        | UiTheme::Kasugano
        | UiTheme::MostlyBright
        | UiTheme::NavyAndIvory
        | UiTheme::PrettyAndPastel
        | UiTheme::S3r0Modified
        | UiTheme::Vacuous2
        | UiTheme::VisiboneAlt2
        | UiTheme::XDotShare
        | UiTheme::XErosion
        | UiTheme::Yousai => {
            // Matched on the theme's label, which for a collection theme *is*
            // the scheme's published name.
            let colors = crate::collection_schemes::scheme_by_name(theme.label())?.rgb_colors();
            derive_chrome(colors.background, colors.foreground, &colors.ansi)
        }
    };
    Some(palette)
}

/// `color` moved the least distance toward white or black that gives it
/// `min` contrast against `background`, or unchanged when it already has it.
/// Whichever end gets there sooner wins, so a light color on a dark surface
/// is lightened and keeps its hue as far as it can. When neither end can
/// reach `min`, the better end is returned.
pub fn ensure_contrast(color: Rgb, background: Rgb, min: f32) -> Rgb {
    if contrast_ratio(color, background) >= min {
        return color;
    }
    let toward = |target: Rgb| -> Option<Rgb> {
        let at = |t: f32| -> Rgb {
            std::array::from_fn(|i| {
                (f32::from(color[i]) + (f32::from(target[i]) - f32::from(color[i])) * t).round()
                    as u8
            })
        };
        if contrast_ratio(at(1.0), background) < min {
            return None;
        }
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (low + high) / 2.0;
            if contrast_ratio(at(mid), background) >= min {
                high = mid;
            } else {
                low = mid;
            }
        }
        // CornerRadius to whole channels can land a hair under; step until it
        // does not.
        let mut t = high;
        while contrast_ratio(at(t), background) < min && t < 1.0 {
            t = (t + 1.0 / 255.0).min(1.0);
        }
        Some(at(t))
    };
    let distance = |a: Rgb| -> i32 {
        (0..3)
            .map(|i| (i32::from(a[i]) - i32::from(color[i])).abs())
            .sum()
    };
    match (toward([255, 255, 255]), toward([0, 0, 0])) {
        (Some(light), Some(dark)) => {
            if distance(light) <= distance(dark) {
                light
            } else {
                dark
            }
        }
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => {
            if contrast_ratio([255, 255, 255], background) >= contrast_ratio([0, 0, 0], background)
            {
                [255, 255, 255]
            } else {
                [0, 0, 0]
            }
        }
    }
}

/// The colors a chrome theme is read through; see [`readable_chrome`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeReading {
    /// Surfaces text sits on: the window, panels, and text fields.
    pub window: Rgb,
    pub panel: Rgb,
    pub field: Rgb,
    pub text: Rgb,
    pub button_text: Rgb,
    pub button_fill: Rgb,
    /// Selected text, which is also the focus ring, on the selection fill
    /// (as it shows over the panels: see [`over`]).
    pub selection_text: Rgb,
    pub selection_fill: Rgb,
    pub link: Rgb,
    pub error: Rgb,
    pub warning: Rgb,
    /// The color weak text is blended halfway toward: weak text is
    /// `text / 2 + fade / 2`.
    pub fade: Rgb,
}

/// A premultiplied RGBA color as it shows over an opaque `under`.
pub fn over(premultiplied: [u8; 4], under: Rgb) -> Rgb {
    let rest = 1.0 - f32::from(premultiplied[3]) / 255.0;
    std::array::from_fn(|i| {
        (f32::from(premultiplied[i]) + f32::from(under[i]) * rest)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

/// The midpoint weak text is drawn at, channel by channel (each halved, then
/// added).
pub fn weak_text(text: Rgb, fade: Rgb) -> Rgb {
    std::array::from_fn(|i| text[i] / 2 + fade[i] / 2)
}

/// Body text needs 4.5:1 (WCAG 2.1 AA); a focus ring, 3:1.
pub const BODY_TEXT_CONTRAST: f32 = 4.5;
pub const UI_MARK_CONTRAST: f32 = 3.0;

/// `colors` with every text color moved just far enough to meet AA on the
/// surfaces it is drawn on, and the focus ring to 3:1 on the panels. Surfaces
/// are never changed: they are the theme's character, and text is what has
/// to give.
pub fn readable_chrome(colors: ChromeReading) -> ChromeReading {
    let surfaces = [colors.window, colors.panel, colors.field];
    let on_all = |color: Rgb, surfaces: &[Rgb]| {
        surfaces.iter().fold(color, |color, surface| {
            ensure_contrast(color, *surface, BODY_TEXT_CONTRAST)
        })
    };
    let text = on_all(colors.text, &surfaces);
    let panels = [colors.window, colors.panel];
    // egui draws selected text and the focus ring in one color, so it has
    // to read on the panels (3:1, a mark) and on the selection fill (4.5:1,
    // text). A mid-tone accent often cannot do both; then the theme's own
    // text color takes the job, and the accent stays in the fill. Only if
    // that still does not read does the fill move.
    let accent_reads = contrast_ratio(colors.selection_text, colors.selection_fill)
        >= BODY_TEXT_CONTRAST
        && contrast_ratio(colors.selection_text, colors.panel) >= UI_MARK_CONTRAST;
    let selection_text = if accent_reads {
        colors.selection_text
    } else {
        text
    };
    let selection_fill = ensure_contrast(colors.selection_fill, selection_text, BODY_TEXT_CONTRAST);
    // Weak text: choose where it should land, then the fade color that puts
    // it there.
    let mut fade = colors.fade;
    for _ in 0..64 {
        let weak = weak_text(text, fade);
        let wanted = on_all(weak, &panels);
        if wanted == weak {
            break;
        }
        fade = std::array::from_fn(|i| {
            (2 * i32::from(wanted[i]) - i32::from(text[i]) + 1).clamp(0, 255) as u8
        });
    }
    ChromeReading {
        text,
        // Also the text typed into a field, which egui draws in the button
        // text color.
        button_text: on_all(colors.button_text, &[colors.button_fill, colors.field]),
        selection_text,
        selection_fill,
        link: on_all(colors.link, &panels),
        error: on_all(colors.error, &panels),
        warning: on_all(colors.warning, &panels),
        fade,
        ..colors
    }
}
