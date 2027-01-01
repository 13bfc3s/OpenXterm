//! Persisted UI preferences (`prefs.json` in the OpenXterm config
//! directory): terminal color scheme, copy-on-select, and output
//! highlighting.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const PREFS_FILE_NAME: &str = "prefs.json";
pub const MIN_SIDEBAR_WIDTH: f32 = 180.0;
pub const DEFAULT_SIDEBAR_WIDTH: f32 = 240.0;
pub const MAX_SIDEBAR_WIDTH: f32 = 360.0;

fn default_true() -> bool {
    true
}

fn default_sidebar_width() -> f32 {
    DEFAULT_SIDEBAR_WIDTH
}

fn deserialize_sidebar_width<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(f32::deserialize(deserializer)?.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH))
}

/// Default terminal font size in points.
pub const DEFAULT_TERMINAL_FONT_SIZE: f32 = 14.0;

/// Bounds for the whole-window UI scale factor.
pub const MIN_UI_SCALE: f32 = 0.5;
pub const MAX_UI_SCALE: f32 = 2.0;

/// Clamp a UI scale factor to the supported range, treating a
/// non-finite value (e.g. from a hand-edited prefs.json) as 100%.
pub fn clamp_ui_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
    } else {
        1.0
    }
}

/// Application-chrome color scheme. `System` follows the desktop; the
/// rest are curated palettes applied to the whole UI (panels, widgets,
/// accents, text) independently of the terminal color scheme.
///
/// Variant names are the on-disk representation, so they never change.
/// Deserialization is hand-written rather than derived so that a name this
/// build no longer knows resolves to a replacement instead of failing - see
/// [`UiTheme::from_stored_name`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub enum UiTheme {
    /// Follow the desktop preference (dark when it cannot be detected).
    #[default]
    System,
    /// egui's stock dark palette.
    Dark,
    /// egui's stock light palette.
    Light,
    /// Plain greys, with off-white or near-black as the accent.
    GraphiteDark,
    GraphiteLight,
    /// Blue-black and cool white, with teal.
    InkDark,
    InkLight,
    /// Warm charcoal and paper, with orange.
    EmberDark,
    EmberLight,
    /// Green-grey, with sage.
    MossDark,
    MossLight,
    /// OpenXterm's branded dark palette (matches the default terminal).
    OpenXtermDark,
    Nord,
    SolarizedDark,
    GruvboxDark,
    /// Maximum-contrast dark palette for low-vision use.
    HighContrast,
    Dracula,
    TokyoNight,
    /// Atom's One Dark.
    OneDark,
    SolarizedLight,
    GruvboxLight,
    /// Deep coffee browns. Not a port of anything - the named palettes were all
    /// blue or olive, so the set had no warm brown scheme at all.
    Espresso,
    // Every scheme in the terminal.sexy collection, credited to its author.
    // Their palettes are derived from the published scheme rather than written
    // out - see `crate::collection_schemes`. Each variant's `label` is the
    // scheme's published name, which is how the two are matched up.
    Monokai,
    Gotham,
    Hybrid,
    TrimYerBeard,
    SweetLove,
    Dawn,
    Hund,
    Invisibone,
    Jmbi,
    Kasugano,
    MostlyBright,
    NavyAndIvory,
    PrettyAndPastel,
    S3r0Modified,
    Vacuous2,
    VisiboneAlt2,
    XDotShare,
    XErosion,
    Yousai,
}

/// How the picker groups the themes. Forty-odd entries in one flat list is not
/// a menu, it is a haystack.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiThemeGroup {
    /// egui's own palettes, and following the desktop.
    Stock,
    /// Written for OpenXterm.
    House,
    /// Hand-written ports of well-known schemes.
    Ported,
    /// Imported from the terminal.sexy collection, credited to their authors.
    Collection,
}

impl UiThemeGroup {
    pub const ALL: [Self; 4] = [Self::Stock, Self::House, Self::Ported, Self::Collection];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stock => "Stock",
            Self::House => "OpenXterm",
            Self::Ported => "Ported",
            Self::Collection => "terminal.sexy collection",
        }
    }
}

/// A theme name that used to exist, and what to load instead.
///
/// A retired theme must not take the whole preferences file down with it.
/// `UiPrefs::load` falls back to defaults on any parse error, so without this a
/// single stale theme name would silently discard every other preference the
/// user had set - their sidebar width, their locks, their session groups.
/// Mapping to the nearest survivor also means the window does not change
/// character out from under them on the upgrade.
const RETIRED_THEMES: &[(&str, UiTheme)] = &[
    // Dropped in favour of credited terminal.sexy schemes. Catppuccin Mocha was
    // a dark blue-purple; Tokyo Night is the closest of what remains.
    ("CatppuccinMocha", UiTheme::TokyoNight),
];

impl<'de> Deserialize<'de> for UiTheme {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(Self::from_stored_name(&String::deserialize(deserializer)?))
    }
}

impl UiTheme {
    /// Every theme, grouped the way the picker shows them: stock, house, ports,
    /// then the collection in the order it is published.
    pub const ALL: [Self; 41] = [
        Self::System,
        Self::Dark,
        Self::Light,
        Self::GraphiteDark,
        Self::GraphiteLight,
        Self::InkDark,
        Self::InkLight,
        Self::EmberDark,
        Self::EmberLight,
        Self::MossDark,
        Self::MossLight,
        Self::OpenXtermDark,
        Self::HighContrast,
        Self::Espresso,
        Self::Nord,
        Self::SolarizedDark,
        Self::SolarizedLight,
        Self::GruvboxDark,
        Self::GruvboxLight,
        Self::Dracula,
        Self::TokyoNight,
        Self::OneDark,
        Self::Dawn,
        Self::Gotham,
        Self::Hund,
        Self::Hybrid,
        Self::Invisibone,
        Self::Jmbi,
        Self::Kasugano,
        Self::Monokai,
        Self::MostlyBright,
        Self::NavyAndIvory,
        Self::PrettyAndPastel,
        Self::S3r0Modified,
        Self::SweetLove,
        Self::TrimYerBeard,
        Self::Vacuous2,
        Self::VisiboneAlt2,
        Self::XDotShare,
        Self::XErosion,
        Self::Yousai,
    ];

    /// Which section of the picker this theme belongs to.
    ///
    /// Exhaustive, so a new variant has to be placed rather than silently
    /// landing in whichever group a fallback arm named.
    pub const fn group(self) -> UiThemeGroup {
        match self {
            Self::System | Self::Dark | Self::Light => UiThemeGroup::Stock,
            Self::GraphiteDark
            | Self::GraphiteLight
            | Self::InkDark
            | Self::InkLight
            | Self::EmberDark
            | Self::EmberLight
            | Self::MossDark
            | Self::MossLight
            | Self::OpenXtermDark
            | Self::HighContrast
            | Self::Espresso => UiThemeGroup::House,
            Self::Nord
            | Self::SolarizedDark
            | Self::SolarizedLight
            | Self::GruvboxDark
            | Self::GruvboxLight
            | Self::Dracula
            | Self::TokyoNight
            | Self::OneDark => UiThemeGroup::Ported,
            Self::Dawn
            | Self::Gotham
            | Self::Hund
            | Self::Hybrid
            | Self::Invisibone
            | Self::Jmbi
            | Self::Kasugano
            | Self::Monokai
            | Self::MostlyBright
            | Self::NavyAndIvory
            | Self::PrettyAndPastel
            | Self::S3r0Modified
            | Self::SweetLove
            | Self::TrimYerBeard
            | Self::Vacuous2
            | Self::VisiboneAlt2
            | Self::XDotShare
            | Self::XErosion
            | Self::Yousai => UiThemeGroup::Collection,
        }
    }

    /// The themes in one picker section, in `ALL` order.
    pub fn in_group(group: UiThemeGroup) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |theme| theme.group() == group)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System default",
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::GraphiteDark => "Graphite Dark",
            Self::GraphiteLight => "Graphite Light",
            Self::InkDark => "Ink Dark",
            Self::InkLight => "Ink Light",
            Self::EmberDark => "Ember Dark",
            Self::EmberLight => "Ember Light",
            Self::MossDark => "Moss Dark",
            Self::MossLight => "Moss Light",
            Self::OpenXtermDark => "OpenXterm Dark",
            Self::Nord => "Nord",
            Self::SolarizedDark => "Solarized Dark",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::HighContrast => "High Contrast",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::OneDark => "One Dark",
            Self::SolarizedLight => "Solarized Light",
            Self::GruvboxLight => "Gruvbox Light",
            Self::Espresso => "Espresso",
            // A collection theme's label is its scheme's published name; that is
            // how `scheme_for_theme` finds it, so these are not free text.
            Self::Monokai => "Monokai",
            Self::Gotham => "Gotham",
            Self::Hybrid => "Hybrid",
            Self::TrimYerBeard => "Trim Yer Beard",
            Self::SweetLove => "Sweet Love",
            Self::Dawn => "Dawn",
            Self::Hund => "hund",
            Self::Invisibone => "Invisibone",
            Self::Jmbi => "jmbi",
            Self::Kasugano => "Kasugano",
            Self::MostlyBright => "Mostly Bright",
            Self::NavyAndIvory => "Navy and Ivory",
            Self::PrettyAndPastel => "Pretty and Pastel",
            Self::S3r0Modified => "s3r0 modified",
            Self::Vacuous2 => "Vacuous 2",
            Self::VisiboneAlt2 => "Visibone Alt. 2",
            Self::XDotShare => "X::DotShare",
            Self::XErosion => "X::Erosion",
            Self::Yousai => "Yousai",
        }
    }

    /// The variant's on-disk name.
    ///
    /// This is what serde writes, so each arm must match its variant identifier
    /// exactly - `ui_theme_names_on_disk_match_their_variants` checks that
    /// against the real serializer rather than trusting the list.
    pub const fn stored_name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::GraphiteDark => "GraphiteDark",
            Self::GraphiteLight => "GraphiteLight",
            Self::InkDark => "InkDark",
            Self::InkLight => "InkLight",
            Self::EmberDark => "EmberDark",
            Self::EmberLight => "EmberLight",
            Self::MossDark => "MossDark",
            Self::MossLight => "MossLight",
            Self::OpenXtermDark => "OpenXtermDark",
            Self::Nord => "Nord",
            Self::SolarizedDark => "SolarizedDark",
            Self::GruvboxDark => "GruvboxDark",
            Self::HighContrast => "HighContrast",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "TokyoNight",
            Self::OneDark => "OneDark",
            Self::SolarizedLight => "SolarizedLight",
            Self::GruvboxLight => "GruvboxLight",
            Self::Espresso => "Espresso",
            Self::Monokai => "Monokai",
            Self::Gotham => "Gotham",
            Self::Hybrid => "Hybrid",
            Self::TrimYerBeard => "TrimYerBeard",
            Self::SweetLove => "SweetLove",
            Self::Dawn => "Dawn",
            Self::Hund => "Hund",
            Self::Invisibone => "Invisibone",
            Self::Jmbi => "Jmbi",
            Self::Kasugano => "Kasugano",
            Self::MostlyBright => "MostlyBright",
            Self::NavyAndIvory => "NavyAndIvory",
            Self::PrettyAndPastel => "PrettyAndPastel",
            Self::S3r0Modified => "S3r0Modified",
            Self::Vacuous2 => "Vacuous2",
            Self::VisiboneAlt2 => "VisiboneAlt2",
            Self::XDotShare => "XDotShare",
            Self::XErosion => "XErosion",
            Self::Yousai => "Yousai",
        }
    }

    /// Resolve an on-disk name back to a theme.
    ///
    /// A name this build does not know resolves to its replacement (or to the
    /// default) rather than failing the parse - see [`RETIRED_THEMES`] for why
    /// that matters.
    pub fn from_stored_name(name: &str) -> Self {
        if let Some(theme) = Self::ALL.into_iter().find(|t| t.stored_name() == name) {
            return theme;
        }
        RETIRED_THEMES
            .iter()
            .find(|(retired, _)| *retired == name)
            .map(|(_, replacement)| *replacement)
            .unwrap_or_default()
    }

    /// Whether the scheme is dark-on-light.
    ///
    /// A collection theme answers from its own published colors rather than from
    /// a value restated here, so the two can never disagree. The rest are matched
    /// exhaustively: a new hand-written palette then fails to compile until
    /// someone states which it is, instead of silently inheriting whichever
    /// answer a fallback arm gave.
    pub fn is_dark(self) -> bool {
        if self.group() == UiThemeGroup::Collection {
            return crate::collection_schemes::scheme_by_name(self.label())
                .map(crate::collection_schemes::CollectionScheme::is_dark)
                // Unreachable while every collection variant's label matches a
                // published scheme, which `collection_themes_are_credited_and_derived`
                // holds them to.
                .unwrap_or(true);
        }
        match self {
            Self::Light
            | Self::GraphiteLight
            | Self::InkLight
            | Self::EmberLight
            | Self::MossLight
            | Self::SolarizedLight
            | Self::GruvboxLight => false,
            // `System` is resolved elsewhere against the desktop, so its answer
            // here is a neutral default and is never used for palette
            // selection.
            Self::System
            | Self::Dark
            | Self::GraphiteDark
            | Self::InkDark
            | Self::EmberDark
            | Self::MossDark
            | Self::OpenXtermDark
            | Self::Nord
            | Self::SolarizedDark
            | Self::GruvboxDark
            | Self::HighContrast
            | Self::Dracula
            | Self::TokyoNight
            | Self::OneDark
            | Self::Espresso => true,
            // Handled above, by the scheme itself.
            Self::Monokai
            | Self::Gotham
            | Self::Hybrid
            | Self::TrimYerBeard
            | Self::SweetLove
            | Self::Dawn
            | Self::Hund
            | Self::Invisibone
            | Self::Jmbi
            | Self::Kasugano
            | Self::MostlyBright
            | Self::NavyAndIvory
            | Self::PrettyAndPastel
            | Self::S3r0Modified
            | Self::Vacuous2
            | Self::VisiboneAlt2
            | Self::XDotShare
            | Self::XErosion
            | Self::Yousai => true,
        }
    }
}

/// Default scrollback line count for new terminal panes.
fn default_scrollback_limit() -> usize {
    crate::term_screen::DEFAULT_SCROLLBACK
}

fn deserialize_scrollback_limit<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(crate::term_screen::clamp_scrollback(usize::deserialize(
        deserializer,
    )?))
}

/// What happens when a terminal application rings the bell (BEL, 0x07).
/// There is no audible bell (the app has no audio), so a ring is shown.
/// Variant names are stable on disk.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum TerminalBell {
    /// Ignore the bell entirely.
    Off,
    /// Briefly light the terminal's border. The default: it says which
    /// terminal rang without lighting up the whole of it.
    #[default]
    Border,
    /// Briefly flash the whole terminal.
    Visual,
}

/// Whether to reduce motion; see [`crate::controllers::motion`]. Variant
/// names are stable on disk.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum ReduceMotion {
    /// Follow the desktop's setting where it can be read; otherwise off.
    #[default]
    System,
    On,
    Off,
}

impl ReduceMotion {
    pub const ALL: [Self; 3] = [Self::System, Self::On, Self::Off];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "As the desktop",
            Self::On => "On",
            Self::Off => "Off",
        }
    }
}

impl TerminalBell {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub const ALL: [Self; 3] = [Self::Off, Self::Border, Self::Visual];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Border => "Border",
            Self::Visual => "Whole terminal",
        }
    }
}

/// Whether terminal applications may write to the desktop clipboard with OSC 52.
/// Disabled is the safe default; enabled writes are still restricted to the active pane.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Osc52Policy {
    #[default]
    Disabled,
    ActivePane,
}

impl Osc52Policy {
    pub const ALL: [Self; 2] = [Self::Disabled, Self::ActivePane];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::ActivePane => "Allow active pane only",
        }
    }
}

/// Which half of a `Ctrl` / `Ctrl+Shift` chord pair performs the clipboard
/// action. The other half reaches the terminal as its control byte, so the two
/// are always both available - choosing one never costs you the other.
///
/// Variant names are stable on disk.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum ClipboardChord {
    /// The unshifted chord is the clipboard action; the shifted chord sends the
    /// control byte. Familiar from GUI apps.
    Plain,
    /// The shifted chord is the clipboard action; the unshifted chord sends the
    /// control byte. The terminal default, matching GNOME Terminal and Konsole:
    /// it keeps `Ctrl+C` free to interrupt a running command.
    #[default]
    Shifted,
}

impl ClipboardChord {
    pub const ALL: [Self; 2] = [Self::Shifted, Self::Plain];

    /// Whether a chord pressed with this shift state is the clipboard action.
    /// When false, the chord is passed through to the terminal instead.
    pub const fn is_clipboard(self, shift: bool) -> bool {
        match self {
            Self::Plain => !shift,
            Self::Shifted => shift,
        }
    }

    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::Plain => "Ctrl+C copies (Ctrl+Shift+C sends ^C)",
            Self::Shifted => "Ctrl+Shift+C copies (Ctrl+C sends ^C)",
        }
    }

    pub const fn paste_label(self) -> &'static str {
        match self {
            Self::Plain => "Ctrl+V pastes (Ctrl+Shift+V sends ^V)",
            Self::Shifted => "Ctrl+Shift+V pastes (Ctrl+V sends ^V)",
        }
    }
}

/// Which mouse button pastes the clipboard into a terminal.
///
/// Variant names are stable on disk.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum MousePaste {
    /// Right-click pastes the clipboard, as in PuTTY, and middle-click the
    /// primary selection. The pane menu moves to `Shift`+right-click, since
    /// right-click is no longer free to open it.
    #[default]
    Right,
    /// Only middle-click pastes (the primary selection, the long-standing X11
    /// convention). Right-click keeps opening the pane menu.
    Middle,
    /// No mouse paste at all; right-click opens the pane menu.
    Off,
}

impl MousePaste {
    pub const ALL: [Self; 3] = [Self::Right, Self::Middle, Self::Off];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Right => "Right-click, with middle-click for the selection",
            Self::Middle => "Middle-click for the selection",
            Self::Off => "No mouse paste",
        }
    }
}

/// The terminal clipboard bindings, resolved from prefs and passed to the pane
/// renderer as one value rather than four loose arguments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClipboardBindings {
    pub copy: ClipboardChord,
    pub paste: ClipboardChord,
    pub mouse_paste: MousePaste,
    /// Whether finishing a drag-selection copies it without any chord.
    pub copy_on_select: bool,
    /// Whether a paste that could run lines or hide characters is shown for
    /// confirmation first ([`crate::controllers::paste_guard`]).
    pub confirm_risky_paste: bool,
}

impl Default for ClipboardBindings {
    fn default() -> Self {
        Self {
            copy: ClipboardChord::default(),
            paste: ClipboardChord::default(),
            mouse_paste: MousePaste::default(),
            copy_on_select: true,
            confirm_risky_paste: true,
        }
    }
}

/// How on-disk terminal history is bounded. `Lines` and `Size` take a
/// user-entered amount; `Unlimited` never trims. Variant names are stable
/// on disk.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum HistoryMode {
    /// Keep the most recent N lines.
    #[default]
    Lines,
    /// Keep the most recent N megabytes/gigabytes.
    Size,
    /// Keep everything.
    Unlimited,
}

impl HistoryMode {
    pub const ALL: [Self; 3] = [Self::Lines, Self::Size, Self::Unlimited];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Lines => "Lines",
            Self::Size => "Size",
            Self::Unlimited => "Unlimited",
        }
    }
}

/// Unit for the size-based history cap.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum HistorySizeUnit {
    #[default]
    Megabytes,
    Gigabytes,
}

impl HistorySizeUnit {
    pub const ALL: [Self; 2] = [Self::Megabytes, Self::Gigabytes];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Megabytes => "MB",
            Self::Gigabytes => "GB",
        }
    }

    /// Bytes per unit.
    pub const fn factor(self) -> u64 {
        match self {
            Self::Megabytes => crate::terminal_history::BYTES_PER_MB,
            Self::Gigabytes => crate::terminal_history::BYTES_PER_GB,
        }
    }
}

/// Default line cap for on-disk history.
pub const DEFAULT_HISTORY_LINES: usize = 50_000;
/// Default size value (paired with [`HistorySizeUnit::Megabytes`]).
pub const DEFAULT_HISTORY_SIZE_VALUE: f64 = 50.0;

/// Context shown beside the workstation's activity rail.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum SidebarMode {
    #[default]
    Sessions,
    Tools,
    Snippets,
    RemoteFiles,
}

impl SidebarMode {
    pub const fn after_quick_connect_request(self, requested: bool) -> Self {
        if requested {
            Self::Sessions
        } else {
            self
        }
    }

    pub const fn rail_icon(self) -> &'static str {
        // Phosphor icon glyphs (registered in the Proportional font family),
        // matching the toolbar: servers for sessions, toolbox for tools,
        // code note for snippets, open folder for remote files.
        match self {
            Self::Sessions => egui_phosphor::regular::HARD_DRIVES,
            Self::Tools => egui_phosphor::regular::TOOLBOX,
            Self::Snippets => egui_phosphor::regular::CODE,
            Self::RemoteFiles => egui_phosphor::regular::FOLDER_OPEN,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sessions => "Sessions",
            Self::Tools => "Tools",
            Self::Snippets => "Snippets",
            Self::RemoteFiles => "Remote files",
        }
    }
}

/// Sidebar modes that can perform useful work in the current context.
pub fn available_sidebar_modes(has_remote_files: bool) -> Vec<SidebarMode> {
    let mut modes = vec![
        SidebarMode::Sessions,
        SidebarMode::Tools,
        SidebarMode::Snippets,
    ];
    if has_remote_files {
        modes.push(SidebarMode::RemoteFiles);
    }
    modes
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    /// Last selected contextual sidebar mode.
    pub sidebar_mode: SidebarMode,
    /// The split orientation last chosen by the user, reused by the toolbar's
    /// one-click Split so it does not ask again. Spelled in the persisted
    /// vocabulary rather than a third parallel enum.
    #[serde(default)]
    pub split_orientation: crate::workspace_state::WorkspaceSplitOrientation,
    /// Show the remote files pane automatically when a session terminal opens,
    /// the way integrated workstations do. On by default; the sidebar keeps whatever mode it
    /// was in when this is off.
    #[serde(default = "default_true")]
    pub sftp_pane_on_connect: bool,
    /// Move the remote files pane to the directory the session's shell reports,
    /// whenever that directory changes.
    ///
    /// Read from OSC 7 when the shell emits it, and otherwise from the remote
    /// `/proc` after each command ([`crate::controllers::remote_cwd`]). Off by
    /// default: the pane's terminal-folder button goes there on request, and
    /// a pane that moves by itself fights whoever is browsing it. Replaces
    /// `sftp_follow_terminal`, which was on by default; that key is ignored so
    /// existing installs start with the button too.
    #[serde(default)]
    pub sftp_auto_follow: bool,
    /// Open a folder in the sidebar's file panes with one click instead of
    /// two. Off by default: a single click then selects the folder, so it can
    /// be deleted or renamed from the keyboard.
    #[serde(default)]
    pub sidebar_single_click_open: bool,
    /// Width of the contextual sidebar in logical points.
    #[serde(
        default = "default_sidebar_width",
        deserialize_with = "deserialize_sidebar_width"
    )]
    pub sidebar_width: f32,
    /// Whether only the activity rail is currently visible.
    pub sidebar_collapsed: bool,
    /// Name of a built-in terminal theme ([`crate::term_render::BUILTIN_THEMES`]).
    pub terminal_theme: String,
    /// Copy the terminal selection to the clipboard when the drag ends. With
    /// this off, copying needs the copy chord ([`UiPrefs::copy_chord`]).
    pub copy_on_select: bool,
    /// Which `Ctrl`/`Ctrl+Shift` chord copies; the other sends `^C`.
    #[serde(default)]
    pub copy_chord: ClipboardChord,
    /// Which `Ctrl`/`Ctrl+Shift` chord pastes; the other sends `^V`.
    #[serde(default)]
    pub paste_chord: ClipboardChord,
    /// Which mouse button pastes into a terminal.
    #[serde(default)]
    pub mouse_paste: MousePaste,
    /// Show a paste that would run several lines, or that carries invisible
    /// characters, before sending it. On by default: that is the paste a
    /// web page can plant without the user seeing it.
    #[serde(default = "default_true")]
    pub confirm_risky_paste: bool,
    /// On a Wayland desktop, open the window as native Wayland instead of
    /// through XWayland. Off by default: only XWayland receives files dragged
    /// in from a file manager ([`crate::controllers::display_backend`]).
    /// Read at start-up.
    #[serde(default)]
    pub native_wayland: bool,
    /// Ask git whether upstream has moved when OpenXterm starts.
    ///
    /// Off by default: it runs `git fetch` on every launch, which touches the
    /// network and costs a moment at startup, so it is opt-in rather than
    /// something a new install does without being asked.
    #[serde(default)]
    pub check_updates_on_launch: bool,
    /// Draw the window as it looked before 0.7.0
    /// ([`crate::controllers::look`]) rather than in the modern look.
    #[serde(default)]
    pub legacy_look: bool,
    /// Paint panels and buttons with subtle vertical gradients and a top
    /// highlight rather than flat fills. Only the Legacy Look has them; see
    /// [`UiPrefs::shaded`].
    ///
    /// On by default. egui has no gradient support in its widget styling, so
    /// these are painted by hand; turning this off restores the plain fills,
    /// which is also the cheaper path to draw.
    #[serde(default = "default_true")]
    pub gradients: bool,
    /// Ask before quitting while remote sessions, tunnels or transfers would
    /// be cut off ([`crate::controllers::quit_guard`]).
    #[serde(default = "default_true")]
    pub confirm_quit: bool,
    /// Highlight URLs, IPv4 addresses, and error/warning keywords in
    /// otherwise-uncolored output.
    pub highlight_output: bool,
    /// User-defined terminal color schemes, selectable alongside the
    /// built-ins. Edit prefs.json directly to add entries, e.g.:
    /// `{"name": "Mine", "foreground": [220,220,220],
    ///   "background": [10,10,10], "ansi": [[0,0,0], ...16 entries]}`.
    pub custom_themes: Vec<CustomThemeConfig>,
    /// Terminal font size in points (8-32).
    pub font_size: f32,
    /// Named terminal profiles: per-tab shell, theme, and font presets.
    pub terminal_profiles: Vec<TerminalProfileConfig>,
    /// Named command snippets, sendable to terminals from the Snippets menu.
    pub snippets: Vec<SnippetConfig>,
    /// Whole-window UI scale factor applied on top of the platform's
    /// native pixels-per-point (0.5-2.0, default 1.0).
    pub ui_scale: f32,

    /// Ignore mouse drags on layout dividers (the contextual sidebar edge
    /// and terminal pane splitters), so a stray drag cannot disturb a
    /// carefully arranged layout.
    pub lock_panel_resizing: bool,
    /// Ignore the Ctrl+Shift+wheel UI-scale gesture; the Settings slider
    /// still works.
    pub lock_ui_scale: bool,
    /// Ignore the Ctrl+wheel terminal font-size gesture; keyboard
    /// shortcuts and the Settings controls still work.
    pub lock_terminal_font_zoom: bool,
    /// Application chrome theme (terminal colors are separate and follow
    /// [`UiPrefs::terminal_theme`]).
    pub ui_theme: UiTheme,
    /// Preferred terminal monospace font family by friendly name (as
    /// discovered on the system). `None` uses the bundled default stack.
    /// A name that is no longer installed silently falls back to default.
    pub terminal_font_family: Option<String>,
    /// User-defined application-chrome color schemes, selectable alongside
    /// the built-in [`UiTheme`] presets.
    pub custom_ui_themes: Vec<CustomUiThemeConfig>,
    /// Name of the selected custom UI scheme. When `Some` and it matches a
    /// [`UiPrefs::custom_ui_themes`] entry it overrides [`UiPrefs::ui_theme`];
    /// a stale name falls back to the built-in preset.
    pub ui_theme_custom: Option<String>,
    /// Override the selected scheme's accent - the color used for selection,
    /// links, and pressed controls - without building a whole scheme.
    ///
    /// `None` keeps whatever the scheme itself specifies. This is one slot
    /// rather than a scheme because "I like Nord but not that blue" was
    /// otherwise a nineteen-picker job, and the pressed-widget fill is pulled
    /// along with it so an overridden accent does not leave one state behind.
    #[serde(default)]
    pub ui_accent: Option<[u8; 3]>,
    /// Show a confirmation dialog before opening a link Ctrl+clicked in the
    /// terminal. Cleared by the dialog's "Don't ask again" checkbox.
    pub warn_before_following_links: bool,
    /// Whether terminal applications may write to the desktop clipboard via OSC 52.
    pub osc52_policy: Osc52Policy,
    #[serde(default)]
    pub persistent_local_shells: bool,
    /// Scrollback lines retained per terminal pane, above the live screen
    /// (clamped to [`crate::term_screen::MIN_SCROLLBACK`]..=[`crate::term_screen::MAX_SCROLLBACK`]).
    #[serde(
        default = "default_scrollback_limit",
        deserialize_with = "deserialize_scrollback_limit"
    )]
    pub scrollback_limit: usize,
    /// How the terminal reacts when an application rings the bell.
    ///
    /// Left out of the file while it is the default. OpenXterm 0.4.1 and older
    /// do not know `Border`, and a value they cannot read costs them the whole
    /// file, not just this setting.
    #[serde(skip_serializing_if = "TerminalBell::is_default")]
    pub terminal_bell: TerminalBell,
    /// Reduce motion: the bell becomes a still border, blinking text stays
    /// lit, and animations jump to their end.
    #[serde(default)]
    pub reduce_motion: ReduceMotion,
    /// Save each remote session's history to a per-host file on disk.
    /// Off by default: captured output can contain secrets echoed to the
    /// terminal, so it is opt-in.
    pub save_history_to_disk: bool,
    /// How stored history is bounded when [`UiPrefs::save_history_to_disk`].
    pub history_mode: HistoryMode,
    /// Line cap for [`HistoryMode::Lines`].
    pub history_lines: usize,
    /// Size amount for [`HistoryMode::Size`], in [`UiPrefs::history_size_unit`].
    pub history_size_value: f64,
    /// Unit for the size-based history cap.
    pub history_size_unit: HistorySizeUnit,
    /// Where terminal output written to disk goes: per-host history logs, and
    /// transcripts saved by "Save terminal text".
    ///
    /// Empty means each of those keeps its own default - a `history` directory
    /// beside `prefs.json` for the logs, and the home directory for a saved
    /// transcript. Setting this overrides both. A leading `~/` is expanded,
    /// since that is what someone types.
    #[serde(default)]
    pub output_dir: String,
    /// sRGB accent color per saved-session group (folder name). A session
    /// without its own color inherits its group's color for its sidebar
    /// entry and terminal tab.
    #[serde(default)]
    pub group_colors: std::collections::BTreeMap<String, [u8; 3]>,
    /// Session groups (folders) the user has collapsed in the sidebar,
    /// remembered across restarts.
    #[serde(default)]
    pub collapsed_groups: std::collections::BTreeSet<String>,
    /// Per-group lock settings, keyed by group (folder) name.
    #[serde(default)]
    pub group_locks: std::collections::BTreeMap<String, GroupLocks>,
    /// Which live host metrics the remote-session status bar shows.
    #[serde(default)]
    pub host_stats: HostStatsConfig,
    /// Sessions attached to recently, newest first, for the Home view's
    /// recents list.
    #[serde(default)]
    pub recent_sessions: Vec<RecentSession>,
    /// How many uploads and downloads run at once for one session; the rest
    /// wait as queued. Clamped to 1..=8 where it is used.
    pub max_transfers_per_session: usize,
}

/// A session the user attached to, remembered for the Home view's recents
/// list. Keyed by [`crate::workspace_state::TabOrigin`] so a row can be
/// reopened by handing it straight back to the restore path, and so nothing
/// but session/profile *names* is ever persisted here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentSession {
    /// What was attached, and enough metadata to reattach it.
    pub origin: crate::workspace_state::TabOrigin,
    /// Seconds since the Unix epoch when this was last attached. Used only
    /// for ordering and for the relative "2h ago" label.
    pub last_attached: u64,
}

/// Per-group lock settings. `reorder` prevents reordering sessions within
/// the group; `additions` prevents moving sessions into it from outside. A
/// group with either lock set shows a padlock next to its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupLocks {
    pub reorder: bool,
    pub additions: bool,
}

impl GroupLocks {
    /// Whether either lock is engaged (drives the padlock indicator).
    pub fn any(self) -> bool {
        self.reorder || self.additions
    }
}

/// Configuration for the remote-session status bar: a master toggle plus
/// which metrics to display, mirroring the right-click options integrated workstations offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostStatsConfig {
    /// Master switch for the status bar on remote sessions.
    pub enabled: bool,
    pub host: bool,
    pub cpu: bool,
    pub ram: bool,
    pub network_up: bool,
    pub network_down: bool,
    pub network_clients: bool,
    pub processes: bool,
    pub file_descriptors: bool,
    pub uptime: bool,
    pub connected_users: bool,
    pub partitions: bool,
    pub nfs_partitions: bool,
}

impl Default for HostStatsConfig {
    fn default() -> Self {
        // Defaults mirror what integrated workstations enable out of the box.
        Self {
            enabled: true,
            host: true,
            cpu: true,
            ram: true,
            network_up: true,
            network_down: true,
            network_clients: false,
            processes: true,
            file_descriptors: false,
            uptime: true,
            connected_users: true,
            partitions: true,
            nfs_partitions: false,
        }
    }
}

impl HostStatsConfig {
    /// The metrics in display order, paired with their menu labels and
    /// current on/off state, for rendering the bar and its config menu.
    pub fn entries(&self) -> [(HostStatMetric, &'static str, bool); 12] {
        use HostStatMetric::*;
        [
            (Host, "Display host information", self.host),
            (Cpu, "Display CPU information", self.cpu),
            (Ram, "Display RAM information", self.ram),
            (
                NetworkUp,
                "Display network (upload) information",
                self.network_up,
            ),
            (
                NetworkDown,
                "Display network (download) information",
                self.network_down,
            ),
            (
                NetworkClients,
                "Display network connected clients",
                self.network_clients,
            ),
            (Processes, "Display number of processes", self.processes),
            (
                FileDescriptors,
                "Display number of file descriptors",
                self.file_descriptors,
            ),
            (Uptime, "Display uptime", self.uptime),
            (
                ConnectedUsers,
                "Display connected users",
                self.connected_users,
            ),
            (
                Partitions,
                "Display partitions information",
                self.partitions,
            ),
            (NfsPartitions, "Display NFS partitions", self.nfs_partitions),
        ]
    }

    /// Toggle one metric on/off.
    pub fn toggle(&mut self, metric: HostStatMetric, on: bool) {
        use HostStatMetric::*;
        match metric {
            Host => self.host = on,
            Cpu => self.cpu = on,
            Ram => self.ram = on,
            NetworkUp => self.network_up = on,
            NetworkDown => self.network_down = on,
            NetworkClients => self.network_clients = on,
            Processes => self.processes = on,
            FileDescriptors => self.file_descriptors = on,
            Uptime => self.uptime = on,
            ConnectedUsers => self.connected_users = on,
            Partitions => self.partitions = on,
            NfsPartitions => self.nfs_partitions = on,
        }
    }
}

/// A single host metric shown in the remote-session status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostStatMetric {
    Host,
    Cpu,
    Ram,
    NetworkUp,
    NetworkDown,
    NetworkClients,
    Processes,
    FileDescriptors,
    Uptime,
    ConnectedUsers,
    Partitions,
    NfsPartitions,
}

/// A named command snippet. `auto_run` sends Enter after the command text
/// so it executes immediately; otherwise the text is left on the prompt
/// for editing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnippetConfig {
    pub name: String,
    pub command: String,
    pub auto_run: bool,
}

impl Default for SnippetConfig {
    fn default() -> Self {
        // auto_run defaults to true: snippet entries written before the
        // field existed always executed on selection, and deserializing
        // them must preserve that behavior.
        Self {
            name: String::new(),
            command: String::new(),
            auto_run: true,
        }
    }
}

impl SnippetConfig {
    /// The text to paste into a terminal. Trailing newlines are stripped
    /// so an `auto_run` snippet cannot execute twice (once from an
    /// embedded newline, once from the appended Enter), and so a
    /// non-`auto_run` snippet never executes at all.
    pub fn paste_text(&self) -> String {
        self.command.trim_end_matches(['\r', '\n']).to_string()
    }
}

/// A named terminal preset. Unset fields fall back to the global
/// preferences (theme, font size, font family), `$SHELL` (shell command), or
/// the directory OpenXterm was started in (working directory).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TerminalProfileConfig {
    pub name: String,
    pub shell: Option<String>,
    pub theme: Option<String>,
    pub font_size: Option<f32>,
    /// An installed monospace font's name, as Settings lists it.
    pub font_family: Option<String>,
    /// Where a local shell from this profile starts. `~` is expanded.
    pub working_directory: Option<String>,
}

impl TerminalProfileConfig {
    /// What the profile changes, in one line for the list of profiles. Only
    /// the fields that are set: the rest follow the normal settings.
    pub fn summary(&self) -> String {
        let set = |field: &Option<String>| field.clone().filter(|text| !text.trim().is_empty());
        let parts: Vec<String> = [
            set(&self.shell),
            set(&self.theme),
            set(&self.font_family),
            self.font_size.map(|size| format!("{size:.0} pt")),
            set(&self.working_directory),
        ]
        .into_iter()
        .flatten()
        .collect();
        if parts.is_empty() {
            "Uses your normal settings".to_string()
        } else {
            parts.join(" \u{b7} ")
        }
    }

    /// The directory a shell from this profile starts in, `~` expanded
    /// against `home`; `None` when unset, meaning the inherited directory.
    pub fn start_directory(&self, home: Option<&std::path::Path>) -> Option<PathBuf> {
        self.working_directory
            .as_deref()
            .filter(|dir| !dir.trim().is_empty())
            .map(|dir| expand_tilde_with(dir, home))
    }
}

/// A serializable, user-editable application-chrome color scheme. Colors
/// are `[r, g, b]` triples; `dark` picks egui's dark or light base before
/// the overrides are applied. Field names map to the visuals palette used
/// by the built-in UI themes, so hand-editing prefs.json is predictable.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomUiThemeConfig {
    pub name: String,
    /// egui dark base (affects scrollbars/shadows not covered by overrides).
    pub dark: bool,
    /// Free-standing window/background fill.
    pub background: [u8; 3],
    /// Side/top/bottom panels and noninteractive widget fill.
    pub panel: [u8; 3],
    /// Text-edit and deep-inset backgrounds.
    pub inset: [u8; 3],
    /// Striped-row tint.
    pub striped: [u8; 3],
    /// Idle interactive widget fill.
    pub widget: [u8; 3],
    pub widget_hover: [u8; 3],
    pub widget_active: [u8; 3],
    /// Separators and widget outlines.
    pub outline: [u8; 3],
    pub text: [u8; 3],
    /// Selection, hyperlinks, and hovered/active outlines.
    pub accent: [u8; 3],
}

impl Default for CustomUiThemeConfig {
    /// A blank-named scheme seeded with the OpenXterm Dark palette, so the
    /// editor starts from a coherent dark theme rather than black.
    fn default() -> Self {
        Self {
            name: String::new(),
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
        }
    }
}

/// A serializable custom color scheme; colors are `[r, g, b]` triples.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CustomThemeConfig {
    pub name: String,
    pub foreground: [u8; 3],
    pub background: [u8; 3],
    pub ansi: [[u8; 3]; 16],
}

impl Default for CustomThemeConfig {
    /// A blank-named scheme seeded with the standard xterm palette, so
    /// the Settings editor starts from familiar colors instead of black.
    fn default() -> Self {
        Self {
            name: String::new(),
            foreground: [220, 220, 220],
            background: [16, 16, 16],
            ansi: [
                [0, 0, 0],
                [205, 0, 0],
                [0, 205, 0],
                [205, 205, 0],
                [0, 0, 238],
                [205, 0, 205],
                [0, 205, 205],
                [229, 229, 229],
                [127, 127, 127],
                [255, 0, 0],
                [0, 255, 0],
                [255, 255, 0],
                [92, 92, 255],
                [255, 0, 255],
                [0, 255, 255],
                [255, 255, 255],
            ],
        }
    }
}

impl UiPrefs {
    /// Make sure a terminal profile and colour theme named after `look`
    /// exist, so sessions imported pointing at it render that way. Existing
    /// ones of that name are left as the user may have edited them, which
    /// also keeps a re-import from piling up copies. Returns whether
    /// anything was added.
    pub fn adopt_terminal_look(&mut self, look: &crate::mobaxterm_import::TerminalLook) -> bool {
        let mut added = false;
        if !self
            .custom_themes
            .iter()
            .any(|theme| theme.name == look.name)
        {
            self.custom_themes.push(CustomThemeConfig {
                name: look.name.clone(),
                foreground: look.foreground,
                background: look.background,
                ..CustomThemeConfig::default()
            });
            added = true;
        }
        if self.profile(&look.name).is_none() {
            self.terminal_profiles.push(TerminalProfileConfig {
                name: look.name.clone(),
                shell: None,
                theme: Some(look.name.clone()),
                font_size: look.font_size,
                ..TerminalProfileConfig::default()
            });
            added = true;
        }
        added
    }
}

impl CustomThemeConfig {
    pub fn to_theme(&self) -> crate::term_render::TermTheme {
        let color = |[r, g, b]: [u8; 3]| eframe::egui::Color32::from_rgb(r, g, b);
        crate::term_render::TermTheme {
            name: std::borrow::Cow::Owned(self.name.clone()),
            foreground: color(self.foreground),
            background: color(self.background),
            ansi: self.ansi.map(color),
        }
    }
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            sidebar_mode: SidebarMode::Sessions,
            split_orientation: crate::workspace_state::WorkspaceSplitOrientation::Columns,
            sftp_pane_on_connect: true,
            sftp_auto_follow: false,
            sidebar_single_click_open: false,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            sidebar_collapsed: false,
            terminal_theme: "OpenXterm Dark".to_string(),
            copy_on_select: true,
            highlight_output: false,
            custom_themes: Vec::new(),
            font_size: DEFAULT_TERMINAL_FONT_SIZE,
            terminal_profiles: Vec::new(),
            snippets: Vec::new(),
            ui_scale: 1.0,
            lock_panel_resizing: false,
            lock_ui_scale: false,
            lock_terminal_font_zoom: false,
            ui_theme: UiTheme::System,
            terminal_font_family: None,
            max_transfers_per_session: crate::controllers::transfer_slots::DEFAULT_PER_SESSION,
            custom_ui_themes: Vec::new(),
            ui_theme_custom: None,
            ui_accent: None,
            warn_before_following_links: true,
            copy_chord: ClipboardChord::default(),
            paste_chord: ClipboardChord::default(),
            mouse_paste: MousePaste::default(),
            confirm_risky_paste: true,
            native_wayland: false,
            check_updates_on_launch: false,
            legacy_look: false,
            gradients: true,
            confirm_quit: true,
            osc52_policy: Osc52Policy::Disabled,
            persistent_local_shells: false,
            scrollback_limit: crate::term_screen::DEFAULT_SCROLLBACK,
            terminal_bell: TerminalBell::default(),
            reduce_motion: ReduceMotion::System,
            save_history_to_disk: false,
            history_mode: HistoryMode::Lines,
            history_lines: DEFAULT_HISTORY_LINES,
            history_size_value: DEFAULT_HISTORY_SIZE_VALUE,
            history_size_unit: HistorySizeUnit::Megabytes,
            output_dir: String::new(),
            group_colors: std::collections::BTreeMap::new(),
            collapsed_groups: std::collections::BTreeSet::new(),
            group_locks: std::collections::BTreeMap::new(),
            host_stats: HostStatsConfig::default(),
            recent_sessions: Vec::new(),
        }
    }
}

impl UiPrefs {
    /// The look the window is drawn in.
    pub const fn look(&self) -> crate::controllers::look::Look {
        if self.legacy_look {
            crate::controllers::look::Look::Legacy
        } else {
            crate::controllers::look::Look::Modern
        }
    }

    /// Whether surfaces are drawn with gradients and highlights.
    pub const fn shaded(&self) -> bool {
        self.legacy_look && self.gradients
    }

    /// The clipboard bindings to hand the terminal panes.
    pub fn clipboard_bindings(&self) -> ClipboardBindings {
        ClipboardBindings {
            copy: self.copy_chord,
            paste: self.paste_chord,
            mouse_paste: self.mouse_paste,
            copy_on_select: self.copy_on_select,
            confirm_risky_paste: self.confirm_risky_paste,
        }
    }

    /// Look up a terminal profile by name.
    pub fn profile(&self, name: &str) -> Option<&TerminalProfileConfig> {
        self.terminal_profiles
            .iter()
            .find(|profile| profile.name == name)
    }

    /// Look up a snippet by name.
    pub fn snippet(&self, name: &str) -> Option<&SnippetConfig> {
        self.snippets.iter().find(|snippet| snippet.name == name)
    }

    /// The configured storage folder for on-disk terminal output, or `None` to
    /// leave each feature on its own default.
    ///
    /// Not defaulted here on purpose: a per-host history log belongs beside the
    /// other config files, while a saved transcript belongs somewhere the user
    /// will actually find it. Setting the folder overrides both; leaving it empty
    /// changes neither. An unusable value (see [`output_dir_problem`]) is treated
    /// as unset, so a half-typed path never redirects output somewhere odd.
    pub fn configured_output_dir(&self) -> Option<PathBuf> {
        let configured = self.output_dir.trim();
        if configured.is_empty() || output_dir_problem(configured).is_some() {
            return None;
        }
        Some(expand_tilde(configured))
    }

    /// Where per-host history logs go: the configured folder, else a `history`
    /// directory beside `prefs.json`.
    pub fn history_dir(&self) -> Option<PathBuf> {
        self.configured_output_dir()
            .or_else(|| config_file_path(crate::terminal_history::HISTORY_DIR_NAME))
    }

    /// Where a saved terminal transcript goes: the configured folder, else the
    /// home directory (falling back to the process directory).
    pub fn transcript_dir(&self) -> Option<PathBuf> {
        self.configured_output_dir().or_else(|| {
            std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok())
        })
    }

    /// The on-disk history retention to apply to newly opened sessions, or
    /// `None` when history saving is disabled. Amounts are clamped to the
    /// supported range so a hand-edited prefs.json cannot request an absurd
    /// cap (and a non-finite size reverts to the default).
    pub fn history_retention(&self) -> Option<crate::terminal_history::HistoryRetention> {
        use crate::terminal_history::{clamp_history_bytes, clamp_history_lines, HistoryRetention};
        if !self.save_history_to_disk {
            return None;
        }
        Some(match self.history_mode {
            HistoryMode::Unlimited => HistoryRetention::Unlimited,
            HistoryMode::Lines => HistoryRetention::Lines(clamp_history_lines(self.history_lines)),
            HistoryMode::Size => {
                let value = if self.history_size_value.is_finite() {
                    self.history_size_value.max(0.0)
                } else {
                    DEFAULT_HISTORY_SIZE_VALUE
                };
                let bytes = (value * self.history_size_unit.factor() as f64) as u64;
                HistoryRetention::Bytes(clamp_history_bytes(bytes))
            }
        })
    }

    /// The theme name and font size for a tab, applying the named
    /// profile's overrides over the global preferences.
    /// The font family a tab with `profile` draws in: the profile's own,
    /// or `None` for the global terminal font.
    pub fn profile_font_family(&self, profile: Option<&str>) -> Option<String> {
        profile
            .and_then(|name| self.profile(name))
            .and_then(|profile| profile.font_family.clone())
            .filter(|family| !family.trim().is_empty())
    }

    /// Every distinct font family some profile names, sorted, for
    /// registering with egui alongside the global one.
    pub fn profile_font_families(&self) -> Vec<String> {
        let mut families: Vec<String> = self
            .terminal_profiles
            .iter()
            .filter_map(|profile| profile.font_family.clone())
            .filter(|family| !family.trim().is_empty())
            .collect();
        families.sort();
        families.dedup();
        families
    }

    pub fn effective_appearance(&self, profile: Option<&str>) -> (String, f32) {
        let profile = profile.and_then(|name| self.profile(name));
        let theme = profile
            .and_then(|profile| profile.theme.clone())
            .unwrap_or_else(|| self.terminal_theme.clone());
        let font_size = profile
            .and_then(|profile| profile.font_size)
            .unwrap_or(self.font_size)
            .clamp(8.0, 32.0);
        (theme, font_size)
    }
}

/// Expand a leading `~/` (or a bare `~`) against `home`.
///
/// Only the leading form: `~user` is a shell convention this does not implement,
/// and guessing at another account's home directory would be worse than treating
/// the text as the literal directory name it looks like. Without a `home`, a
/// tilde path is left alone so the caller can report it rather than silently
/// resolving somewhere unexpected.
///
/// Takes `home` rather than reading the environment so it stays pure and
/// testable; [`expand_tilde`] is the wrapper that consults `$HOME`.
pub fn expand_tilde_with(path: &str, home: Option<&std::path::Path>) -> PathBuf {
    let path = path.trim();
    let Some(after_tilde) = path.strip_prefix('~') else {
        return PathBuf::from(path);
    };
    let rest = match after_tilde {
        "" => "",
        rest => match rest.strip_prefix('/') {
            Some(rest) => rest,
            // `~something` - not a path relative to home.
            None => return PathBuf::from(path),
        },
    };
    match home {
        Some(home) if rest.is_empty() => home.to_path_buf(),
        Some(home) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// [`expand_tilde_with`] against `$HOME`.
pub fn expand_tilde(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty());
    expand_tilde_with(path, home.as_ref().map(std::path::Path::new))
}

/// Why a typed storage folder cannot be used, or `None` when it is fine (which
/// includes empty - that means "use the default").
///
/// A relative path is refused rather than resolved. It would land wherever the
/// process happened to be started from, which for a desktop launcher is neither
/// predictable nor somewhere the user could find again - and this is a folder
/// whose whole purpose is knowing where the output went.
pub fn output_dir_problem_with(dir: &str, home: Option<&std::path::Path>) -> Option<String> {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expanded = expand_tilde_with(trimmed, home);
    if trimmed.starts_with("~/") || trimmed == "~" {
        if home.is_none() {
            return Some("cannot expand '~': $HOME is not set".to_string());
        }
    } else if trimmed.starts_with('~') {
        return Some("only a leading '~/' is expanded".to_string());
    }
    if !expanded.is_absolute() {
        return Some("must be an absolute path, or start with '~/'".to_string());
    }
    None
}

/// [`output_dir_problem_with`] against `$HOME`.
pub fn output_dir_problem(dir: &str) -> Option<String> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty());
    output_dir_problem_with(dir, home.as_ref().map(std::path::Path::new))
}

/// Resolve the preferences file path from the environment, mirroring the
/// session store's lookup order.
pub fn default_prefs_path() -> Option<PathBuf> {
    config_file_path(PREFS_FILE_NAME)
}

/// Resolve a file inside the OpenXterm config directory from the
/// environment, mirroring the session store's lookup order.
pub fn config_file_path(file_name: &str) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OPENXTERM_CONFIG_DIR") {
        return Some(PathBuf::from(dir).join(file_name));
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("openxterm").join(file_name));
        }
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".config")
                .join("openxterm")
                .join(file_name)
        })
}

impl UiPrefs {
    /// Load saved preferences, falling back to defaults on any problem.
    pub fn load() -> Self {
        default_prefs_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|contents| serde_json::from_str(&contents).ok())
            .unwrap_or_default()
    }

    /// Persist atomically (temp file + rename). A missing config
    /// directory environment is not an error; the preferences just stay
    /// in-memory.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = default_prefs_path() else {
            return Ok(());
        };
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::secure_storage::write_private_atomic(&path, json.as_bytes())
    }
}
