//! Deterministic terminal font definitions and Unicode fallbacks, plus
//! discovery of system-installed monospace fonts the user can select.

use std::path::{Path, PathBuf};

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

pub const TERMINAL_FALLBACK_NAME: &str = "OpenXterm Symbols";
pub const HERMES_BRAILLE_FIXTURE: &str =
    "⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⣀⡀⠀⣀⣀⠀⢀⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀\n⠀⠀⠀⠀⠀⠀⢀⣠⣴⣾⣿⣿⣇⠸⣿⣿⠇⣸⣿⣿⣷⣦⣄⡀⠀⠀⠀⠀⠀⠀";

/// A monospace font found installed on the system, offered as a terminal
/// font choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFont {
    /// Friendly family name shown in the picker and stored in prefs.
    pub name: String,
    /// Absolute path to the regular-weight font file.
    pub path: PathBuf,
}

/// Well-known monospace fonts and the standard locations distributions
/// install them to. The first existing path per family wins; families
/// are probed in this order (the ones users most often mean by "the
/// usual Ubuntu/Linux/tmux fonts" first). Bitmap-only fonts (Terminus)
/// are intentionally excluded since egui rasterizes outlines.
pub const MONOSPACE_FONT_CANDIDATES: &[(&str, &[&str])] = &[
    (
        "DejaVu Sans Mono",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
        ],
    ),
    (
        "Ubuntu Mono",
        &[
            "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
            "/usr/share/fonts/ubuntu/UbuntuMono-Regular.ttf",
            "/usr/share/fonts/TTF/UbuntuMono-Regular.ttf",
        ],
    ),
    (
        "Liberation Mono",
        &[
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf",
        ],
    ),
    (
        "JetBrains Mono",
        &[
            "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
        ],
    ),
    (
        "Fira Code",
        &[
            "/usr/share/fonts/truetype/firacode/FiraCode-Regular.ttf",
            "/usr/share/fonts/TTF/FiraCode-Regular.ttf",
        ],
    ),
    (
        "Fira Mono",
        &[
            "/usr/share/fonts/truetype/fira/FiraMono-Regular.ttf",
            "/usr/share/fonts/TTF/FiraMono-Regular.otf",
        ],
    ),
    (
        "Hack",
        &[
            "/usr/share/fonts/truetype/hack/Hack-Regular.ttf",
            "/usr/share/fonts/hack/Hack-Regular.ttf",
        ],
    ),
    (
        "Source Code Pro",
        &[
            "/usr/share/fonts/truetype/source-code-pro/SourceCodePro-Regular.ttf",
            "/usr/share/fonts/OTF/SourceCodePro-Regular.otf",
            "/usr/share/fonts/adobe-source-code-pro/SourceCodePro-Regular.otf",
        ],
    ),
    (
        "Cascadia Code",
        &[
            "/usr/share/fonts/truetype/cascadia-code/CascadiaCode-Regular.ttf",
            "/usr/share/fonts/TTF/CascadiaCode.ttf",
        ],
    ),
    (
        "Noto Sans Mono",
        &[
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/google-noto/NotoSansMono-Regular.ttf",
        ],
    ),
    (
        "Inconsolata",
        &[
            "/usr/share/fonts/truetype/inconsolata/Inconsolata.ttf",
            "/usr/share/fonts/inconsolata/Inconsolata-Regular.ttf",
        ],
    ),
    (
        "FreeMono",
        &["/usr/share/fonts/truetype/freefont/FreeMono.ttf"],
    ),
];

/// Discover installed monospace fonts by probing the candidate paths with
/// the supplied existence predicate. Each family contributes at most one
/// entry (its first existing path), preserving candidate order. Pure over
/// `exists` so it is testable without touching the filesystem.
pub fn discover_with(exists: impl Fn(&Path) -> bool) -> Vec<SystemFont> {
    MONOSPACE_FONT_CANDIDATES
        .iter()
        .filter_map(|(name, paths)| {
            paths
                .iter()
                .map(Path::new)
                .find(|path| exists(path))
                .map(|path| SystemFont {
                    name: (*name).to_string(),
                    path: path.to_path_buf(),
                })
        })
        .collect()
}

/// Discover installed monospace fonts against the real filesystem.
pub fn discover_system_monospace_fonts() -> Vec<SystemFont> {
    discover_with(|path| path.exists())
}

pub fn bundled_terminal_fallback() -> &'static [u8] {
    include_bytes!("../assets/fonts/OpenXtermSymbols-Regular.ttf")
}

/// The family the modern look sets headings in: Geist Medium, then everything
/// the interface's own family falls back to. Always registered, because egui
/// panics on a family it was never given.
pub const INTERFACE_MEDIUM_FAMILY: &str = "openxterm-interface-medium";
const INTERFACE_REGULAR: &str = "Geist";
const INTERFACE_MEDIUM: &str = "Geist Medium";

/// Put the modern look's interface font in front of egui's own, which stays
/// behind it for what it lacks (Greek, most of all). `modern` false leaves the
/// interface as the Legacy Look has it. The terminal's fonts are not touched.
/// Call last: the medium family copies the chain the others have built.
pub fn with_interface_font(mut definitions: FontDefinitions, modern: bool) -> FontDefinitions {
    let mut chain = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if modern {
        definitions.font_data.insert(
            INTERFACE_REGULAR.to_string(),
            FontData::from_static(include_bytes!("../assets/fonts/Geist-Regular.ttf")).into(),
        );
        definitions.font_data.insert(
            INTERFACE_MEDIUM.to_string(),
            FontData::from_static(include_bytes!("../assets/fonts/Geist-Medium.ttf")).into(),
        );
        if let Some(family) = definitions.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, INTERFACE_REGULAR.to_string());
        }
        chain.insert(0, INTERFACE_MEDIUM.to_string());
    }
    definitions
        .families
        .insert(FontFamily::Name(INTERFACE_MEDIUM_FAMILY.into()), chain);
    definitions
}

/// The baseline definitions: egui's built-in families plus the Phosphor icon
/// font appended to Proportional for toolbar/tab glyphs, and the bundled
/// braille/symbol fallback appended behind it on Monospace and Proportional.
pub fn terminal_font_definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    definitions.font_data.insert(
        TERMINAL_FALLBACK_NAME.to_string(),
        FontData::from_static(bundled_terminal_fallback()).into(),
    );
    // Phosphor supplies the toolbar/tab icon glyphs, and it must be registered
    // *before* the symbol font so it wins glyph lookup for the private-use
    // codepoints the icon constants use. The symbol font also covers
    // Powerline's U+E0A0-U+E0BF block, which overlaps twelve Phosphor icons -
    // including ARROWS_OUT (U+E0A2), where Powerline's "readonly" padlock
    // rendered in place of the Fullscreen button's arrows, and FOLDER_OPEN
    // (U+E256). `add_to_fonts` appends only to Proportional, so the Monospace
    // chain is untouched and the terminal keeps resolving Powerline glyphs
    // from the terminal font (falling back to the symbol font when the
    // selected system font lacks the block).
    egui_phosphor::add_to_fonts(&mut definitions, egui_phosphor::Variant::Regular);
    // The braille/symbol font backs both the terminal (Monospace) and the
    // UI (Proportional). Without proportional coverage, geometric glyphs
    // such as the tab strip's status dot (U+25CF) render as tofu boxes;
    // Phosphor does not cover those, so lookup falls through to here.
    for family in [FontFamily::Monospace, FontFamily::Proportional] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push(TERMINAL_FALLBACK_NAME.to_string());
    }
    definitions
}

/// Every Phosphor icon constant the UI renders. Kept here so a test can
/// assert each one actually resolves to a Phosphor glyph rather than to a
/// same-codepoint glyph in the bundled symbol font.
pub const UI_ICON_GLYPHS: &[(&str, &str)] = &[
    ("ARROW_SQUARE_OUT", egui_phosphor::regular::ARROW_SQUARE_OUT),
    (
        "ARROW_BEND_LEFT_UP",
        egui_phosphor::regular::ARROW_BEND_LEFT_UP,
    ),
    ("ARROW_CLOCKWISE", egui_phosphor::regular::ARROW_CLOCKWISE),
    ("ARROWS_IN", egui_phosphor::regular::ARROWS_IN),
    ("ARROWS_OUT", egui_phosphor::regular::ARROWS_OUT),
    ("BROADCAST", egui_phosphor::regular::BROADCAST),
    ("CARET_DOWN", egui_phosphor::regular::CARET_DOWN),
    ("CARET_RIGHT", egui_phosphor::regular::CARET_RIGHT),
    ("CARET_UP", egui_phosphor::regular::CARET_UP),
    ("CLIPBOARD_TEXT", egui_phosphor::regular::CLIPBOARD_TEXT),
    (
        "CLOCK_COUNTER_CLOCKWISE",
        egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE,
    ),
    ("CODE", egui_phosphor::regular::CODE),
    ("COMMAND", egui_phosphor::regular::COMMAND),
    ("DESKTOP_TOWER", egui_phosphor::regular::DESKTOP_TOWER),
    ("DOWNLOAD_SIMPLE", egui_phosphor::regular::DOWNLOAD_SIMPLE),
    ("FILE", egui_phosphor::regular::FILE),
    ("FOLDER", egui_phosphor::regular::FOLDER),
    ("FLOPPY_DISK", egui_phosphor::regular::FLOPPY_DISK),
    ("FOLDER_OPEN", egui_phosphor::regular::FOLDER_OPEN),
    ("FOLDER_PLUS", egui_phosphor::regular::FOLDER_PLUS),
    ("GEAR_SIX", egui_phosphor::regular::GEAR_SIX),
    ("HARD_DRIVES", egui_phosphor::regular::HARD_DRIVES),
    ("HOUSE", egui_phosphor::regular::HOUSE),
    ("HOUSE_LINE", egui_phosphor::regular::HOUSE_LINE),
    ("LINK_SIMPLE", egui_phosphor::regular::LINK_SIMPLE),
    ("LIST_CHECKS", egui_phosphor::regular::LIST_CHECKS),
    ("LOCK", egui_phosphor::regular::LOCK),
    ("MAGNIFYING_GLASS", egui_phosphor::regular::MAGNIFYING_GLASS),
    ("MINUS", egui_phosphor::regular::MINUS),
    ("MONITOR", egui_phosphor::regular::MONITOR),
    ("PALETTE", egui_phosphor::regular::PALETTE),
    ("PENCIL_SIMPLE", egui_phosphor::regular::PENCIL_SIMPLE),
    ("PLUS", egui_phosphor::regular::PLUS),
    ("QUESTION", egui_phosphor::regular::QUESTION),
    ("PLUGS_CONNECTED", egui_phosphor::regular::PLUGS_CONNECTED),
    (
        "SQUARE_SPLIT_HORIZONTAL",
        egui_phosphor::regular::SQUARE_SPLIT_HORIZONTAL,
    ),
    ("STAR", egui_phosphor::regular::STAR),
    (
        "SLIDERS_HORIZONTAL",
        egui_phosphor::regular::SLIDERS_HORIZONTAL,
    ),
    ("TERMINAL", egui_phosphor::regular::TERMINAL),
    ("TERMINAL_WINDOW", egui_phosphor::regular::TERMINAL_WINDOW),
    ("TOOLBOX", egui_phosphor::regular::TOOLBOX),
    ("USB", egui_phosphor::regular::USB),
    ("WARNING", egui_phosphor::regular::WARNING),
    ("X", egui_phosphor::regular::X),
];

/// Registration key for a user-selected system font.
pub fn system_font_key(name: &str) -> String {
    format!("system-mono:{name}")
}

/// `font` with its tables of joined characters hidden, so that a terminal
/// shows the `->` and `!=` the program wrote and not an arrow and a crossed
/// equals sign. egui has no switch for it, and applies what it finds.
///
/// A font file starts with a list of its tables, sorted by name. The names of
/// the two that join characters are changed to ones no reader looks for, which
/// keep their places in the list. Marks are placed by another table.
pub fn without_ligatures(mut font: Vec<u8>) -> Vec<u8> {
    let number = |font: &[u8], at: usize, bytes: usize| {
        font.get(at..at + bytes).map_or(0, |found| {
            found
                .iter()
                .fold(0, |sum, byte| sum << 8 | usize::from(*byte))
        })
    };
    // A collection holds several fonts, and starts with where each is.
    let faces: Vec<usize> = if font.starts_with(b"ttcf") {
        (0..number(&font, 8, 4).min(font.len() / 4))
            .map(|face| number(&font, 12 + 4 * face, 4))
            .collect()
    } else {
        vec![0]
    };
    for face in faces {
        for table in 0..number(&font, face + 4, 2) {
            let at = face + 12 + 16 * table;
            match font.get_mut(at..at + 4) {
                Some(name) if name == b"GSUB" => name.copy_from_slice(b"GSU "),
                Some(name) if name == b"morx" => name.copy_from_slice(b"mor "),
                _ => {}
            }
        }
    }
    font
}

/// Definitions with `primary` (a discovered font's name and bytes) placed
/// at the front of the Monospace family so the terminal renders in it,
/// keeping egui's built-in monospace and the symbol fallback behind it for
/// glyph coverage. `None` yields the plain baseline.
pub fn terminal_font_definitions_with(primary: Option<(&str, Vec<u8>)>) -> FontDefinitions {
    let mut definitions = terminal_font_definitions();
    if let Some((name, bytes)) = primary {
        let key = system_font_key(name);
        definitions.font_data.insert(
            key.clone(),
            FontData::from_owned(without_ligatures(bytes)).into(),
        );
        definitions
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, key);
    }
    definitions
}

/// The egui family a terminal profile's font is registered under.
pub fn profile_font_family(name: &str) -> FontFamily {
    FontFamily::Name(format!("profile:{name}").into())
}

/// Register each profile font as its own family: that font first, then
/// everything the monospace family falls back to, so a glyph the profile font
/// lacks still draws. Call after [`with_fallback_fonts`], so the fallbacks are
/// in the monospace list being copied.
pub fn with_profile_fonts(
    mut definitions: FontDefinitions,
    fonts: &[(String, Vec<u8>)],
) -> FontDefinitions {
    let monospace = definitions
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    for (name, bytes) in fonts {
        let key = system_font_key(name);
        definitions.font_data.insert(
            key.clone(),
            FontData::from_owned(without_ligatures(bytes.clone())).into(),
        );
        let mut chain = vec![key.clone()];
        chain.extend(
            monospace
                .iter()
                .filter(|existing| **existing != key)
                .cloned(),
        );
        definitions
            .families
            .insert(profile_font_family(name), chain);
    }
    definitions
}

/// Installed fonts that cover scripts the terminal fonts do not, appended
/// last so they are only consulted for a glyph nothing earlier has. Without
/// them Chinese, Japanese and Korean text - file names in `ls`, a `git log`
/// author, a localised error - drew as a row of empty boxes even on systems
/// with CJK fonts installed. Each entry is a family label and the places
/// distributions install it, with the face index inside a collection.
///
/// Noto Color Emoji is not listed: its glyphs are bitmaps and egui draws only
/// outlines. Unifont Upper is a plain but legible last resort for emoji.
pub const SYSTEM_FALLBACK_CANDIDATES: &[(&str, &[(&str, u32)])] = &[
    (
        // Face 5 of the collection is Noto Sans Mono CJK JP.
        "Noto Sans Mono CJK",
        &[
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 5),
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 5),
            (
                "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
                5,
            ),
        ],
    ),
    (
        "Droid Sans Fallback",
        &[
            (
                "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                0,
            ),
            (
                "/usr/share/fonts/google-droid-sans-fonts/DroidSansFallbackFull.ttf",
                0,
            ),
        ],
    ),
    (
        "WenQuanYi Micro Hei",
        &[
            ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
            (
                "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
                0,
            ),
        ],
    ),
    (
        "Unifont Upper",
        &[
            ("/usr/share/fonts/opentype/unifont/unifont_upper.otf", 0),
            ("/usr/share/fonts/unifont/unifont_upper.otf", 0),
        ],
    ),
];

/// An installed fallback font: its label, file, and face index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FallbackFont {
    pub name: String,
    pub path: PathBuf,
    pub index: u32,
}

/// The fallback fonts present, in candidate order: the first CJK family
/// found, and Unifont Upper. Pure over `exists`.
pub fn discover_fallbacks_with(exists: impl Fn(&Path) -> bool) -> Vec<FallbackFont> {
    let mut found: Vec<FallbackFont> = Vec::new();
    for (name, places) in SYSTEM_FALLBACK_CANDIDATES {
        // The CJK families overlap almost entirely; the first one found is
        // enough.
        let cjk = *name != "Unifont Upper";
        if cjk && found.iter().any(|font| font.name != "Unifont Upper") {
            continue;
        }
        if let Some((path, index)) = places.iter().find(|(path, _)| exists(Path::new(path))) {
            found.push(FallbackFont {
                name: (*name).to_string(),
                path: PathBuf::from(path),
                index: *index,
            });
        }
    }
    found
}

/// Append `fallbacks` (a font's label, bytes and face index) to the end of
/// both families, behind everything already there.
pub fn with_fallback_fonts(
    mut definitions: FontDefinitions,
    fallbacks: &[(String, &'static [u8], u32)],
) -> FontDefinitions {
    for (name, bytes, index) in fallbacks {
        let key = format!("system-fallback:{name}");
        let mut data = FontData::from_static(bytes);
        data.index = *index;
        definitions.font_data.insert(key.clone(), data.into());
        for family in [FontFamily::Monospace, FontFamily::Proportional] {
            definitions
                .families
                .entry(family)
                .or_default()
                .push(key.clone());
        }
    }
    definitions
}

/// The installed fallback fonts, read once per run. They are only consulted
/// for glyphs nothing else has, so the bytes stay for the life of the app
/// rather than being read again on every font change.
pub fn system_fallback_fonts() -> &'static [(String, &'static [u8], u32)] {
    static LOADED: std::sync::OnceLock<Vec<(String, &'static [u8], u32)>> =
        std::sync::OnceLock::new();
    LOADED.get_or_init(|| {
        discover_fallbacks_with(|path| path.is_file())
            .into_iter()
            .filter_map(|font| {
                let bytes = std::fs::read(&font.path).ok()?;
                Some((font.name, &*Box::leak(bytes.into_boxed_slice()), font.index))
            })
            .collect()
    })
}

pub fn install_terminal_fonts(context: &Context) {
    context.set_fonts(with_fallback_fonts(
        terminal_font_definitions(),
        system_fallback_fonts(),
    ));
}
