//! Bringing terminal color schemes in from elsewhere, and sending them out.
//!
//! `docs/design/theme-system.md` has listed import/export as a later theme
//! feature since the MVP scope was written. Until now a custom scheme could
//! only be built by clicking eighteen color pickers, or by hand-editing
//! `prefs.json`, so the thousands of schemes already published in the formats
//! below were unreachable and a scheme built here could not be shared or
//! backed up.
//!
//! Three input formats are accepted, chosen because between them they cover
//! most of what a scheme is actually published as:
//!
//! - **terminal.sexy JSON**, which is also what [`export_scheme`] writes, so a
//!   scheme round-trips through this module and through terminal.sexy itself.
//! - **Windows Terminal JSON**, whose slots are named (`brightBlack`) rather
//!   than indexed.
//! - **Xresources**, the `*.color0: #073642` form every `.Xresources` and
//!   `.Xdefaults` on the internet uses.
//!
//! The format is detected from the text, not asked for, because someone pasting
//! a scheme in has no reason to know which of the three they have.
//!
//! Everything here is text in, values out: no file is read or written, and the
//! shell decides where the text came from (a paste, the clipboard) and what to
//! do with the result.

use crate::controllers::theme_palette::Rgb;

/// A scheme parsed out of pasted text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedScheme {
    /// The scheme's own name when it carried one, else empty - the caller names
    /// it. Never invented here: a scheme called `Untitled` that the user then
    /// saves is worse than an empty field they have to fill in.
    pub name: String,
    /// Credited author, when the format carries one. Preserved through
    /// [`export_scheme`] so a scheme keeps its attribution when it is passed on.
    pub author: Option<String>,
    pub background: Rgb,
    pub foreground: Rgb,
    /// The sixteen ANSI slots: normal in 0-7, bright in 8-15.
    pub ansi: [Rgb; 16],
}

impl ImportedScheme {
    /// The scheme as a savable custom entry, under `name`.
    ///
    /// The author is dropped, because the stored type has nowhere to keep it and
    /// inventing a field to hold an unverifiable string would be worse than the
    /// notice the import already shows.
    pub fn to_config(&self, name: String) -> crate::ui_prefs::CustomThemeConfig {
        crate::ui_prefs::CustomThemeConfig {
            name,
            foreground: self.foreground,
            background: self.background,
            ansi: self.ansi,
        }
    }
}

/// Parse one color. `#rrggbb` and `#rgb`, with or without the `#`, plus X11's
/// own `rgb:rr/gg/bb`.
///
/// `#rgb` expands by repeating each digit (`#f0a` is `#ff00aa`), which is what
/// CSS and X11 both do - scaling by 17 rather than 16 so `f` reaches 255.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("rgb:") {
        let mut parts = rest.split('/');
        let mut channel = || {
            let part = parts.next()?;
            // X11 allows 1 to 4 hex digits per channel; take the top byte.
            let scaled = u16::from_str_radix(part, 16).ok()?;
            Some(match part.len() {
                1 => (scaled as u8) * 17,
                2 => scaled as u8,
                3 => (scaled >> 4) as u8,
                4 => (scaled >> 8) as u8,
                _ => return None,
            })
        };
        let rgb = [channel()?, channel()?, channel()?];
        return parts.next().is_none().then_some(rgb);
    }
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let pair = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    let single = |at: usize| {
        u8::from_str_radix(&digits[at..at + 1], 16)
            .ok()
            .map(|v| v * 17)
    };
    match digits.len() {
        6 => Some([pair(0)?, pair(2)?, pair(4)?]),
        3 => Some([single(0)?, single(1)?, single(2)?]),
        _ => None,
    }
}

/// `"#rrggbb"`, lowercase - the form every one of the accepted input formats
/// also reads back.
pub fn format_hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// Which format the text looks like.
///
/// Detected rather than asked for. JSON is unambiguous from its first
/// non-whitespace character; anything else is treated as Xresources, which is a
/// line format and fails with a specific message if it holds no color lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SchemeFormat {
    Json,
    Xresources,
}

/// Guess the format of pasted text.
pub fn detect_format(text: &str) -> SchemeFormat {
    if text.trim_start().starts_with('{') {
        SchemeFormat::Json
    } else {
        SchemeFormat::Xresources
    }
}

/// Parse a pasted scheme in whichever of the accepted formats it is in.
///
/// Errors are written for the person who pasted the text, so they name what was
/// wrong with *their* input - "found 8 colors, need 16" - rather than reporting
/// a parser state.
pub fn parse_scheme(text: &str) -> Result<ImportedScheme, String> {
    if text.trim().is_empty() {
        return Err("Nothing to import: paste a color scheme first.".to_string());
    }
    match detect_format(text) {
        SchemeFormat::Json => parse_json(text),
        SchemeFormat::Xresources => parse_xresources(text),
    }
}

/// The Windows Terminal slot names, in ANSI order. `purple` is its name for
/// magenta; both spellings are accepted because schemes in the wild use each.
const WINDOWS_TERMINAL_SLOTS: [&[&str]; 16] = [
    &["black"],
    &["red"],
    &["green"],
    &["yellow"],
    &["blue"],
    &["purple", "magenta"],
    &["cyan"],
    &["white"],
    &["brightBlack"],
    &["brightRed"],
    &["brightGreen"],
    &["brightYellow"],
    &["brightBlue"],
    &["brightPurple", "brightMagenta"],
    &["brightCyan"],
    &["brightWhite"],
];

fn parse_json(text: &str) -> Result<ImportedScheme, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("That is not valid JSON: {error}."))?;
    let object = value
        .as_object()
        .ok_or_else(|| "Expected a JSON object holding one color scheme.".to_string())?;

    let string = |key: &str| object.get(key).and_then(serde_json::Value::as_str);
    let color = |key: &str| -> Result<Rgb, String> {
        let raw = string(key).ok_or_else(|| format!("Missing \"{key}\"."))?;
        parse_hex(raw).ok_or_else(|| format!("\"{key}\" is not a color: {raw:?}."))
    };

    let background = color("background")?;
    let foreground = color("foreground")?;

    // terminal.sexy publishes the sixteen slots as one array; ours writes the
    // same shape. `ansi` is accepted as well, since that is what the field is
    // called everywhere else in this codebase.
    let array = object
        .get("color")
        .or_else(|| object.get("ansi"))
        .and_then(serde_json::Value::as_array);
    let ansi = match array {
        Some(entries) => {
            if entries.len() != 16 {
                return Err(format!(
                    "A scheme needs 16 ANSI colors; \"color\" has {}.",
                    entries.len()
                ));
            }
            let mut ansi = [[0u8; 3]; 16];
            for (index, entry) in entries.iter().enumerate() {
                let raw = entry
                    .as_str()
                    .ok_or_else(|| format!("ANSI slot {index} is not a string."))?;
                ansi[index] = parse_hex(raw)
                    .ok_or_else(|| format!("ANSI slot {index} is not a color: {raw:?}."))?;
            }
            ansi
        }
        None => {
            // Windows Terminal names its slots instead of indexing them.
            let mut ansi = [[0u8; 3]; 16];
            for (index, names) in WINDOWS_TERMINAL_SLOTS.iter().enumerate() {
                let raw = names.iter().find_map(|name| string(name)).ok_or_else(|| {
                    format!(
                        "Missing both \"color\" and \"{}\", so this is neither a \
                             terminal.sexy nor a Windows Terminal scheme.",
                        names[0]
                    )
                })?;
                ansi[index] = parse_hex(raw)
                    .ok_or_else(|| format!("\"{}\" is not a color: {raw:?}.", names[0]))?;
            }
            ansi
        }
    };

    Ok(ImportedScheme {
        name: string("name").unwrap_or_default().trim().to_string(),
        author: string("author")
            .map(str::trim)
            .filter(|author| !author.is_empty())
            .map(str::to_owned),
        background,
        foreground,
        ansi,
    })
}

fn parse_xresources(text: &str) -> Result<ImportedScheme, String> {
    let mut background = None;
    let mut foreground = None;
    let mut ansi: [Option<Rgb>; 16] = [None; 16];

    for line in text.lines() {
        let line = line.trim();
        // `!` is Xresources' comment marker; `#` starts a cpp directive, and
        // `#define COLOR7 #dddddd` is a definition, not a resource line.
        if line.is_empty() || line.starts_with('!') || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(':') {
            Some(split) => split,
            None => continue,
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        // The resource is the last dotted component: `*.color4`, `URxvt*color4`
        // and `xterm.vt100.color4` all name slot 4.
        let resource = key
            .rsplit(['.', '*'])
            .next()
            .unwrap_or(key)
            .trim()
            .to_ascii_lowercase();
        let color = match parse_hex(value) {
            Some(color) => color,
            // A named color (`*background: black`) is legal Xresources and not
            // something to guess at, so it is skipped rather than failing the
            // whole paste.
            None => continue,
        };
        match resource.as_str() {
            "background" => background = Some(color),
            "foreground" => foreground = Some(color),
            other => {
                if let Some(index) = other
                    .strip_prefix("color")
                    .and_then(|digits| digits.parse::<usize>().ok())
                {
                    if index < 16 {
                        ansi[index] = Some(color);
                    }
                }
            }
        }
    }

    let found = ansi.iter().filter(|slot| slot.is_some()).count();
    if found == 0 && background.is_none() && foreground.is_none() {
        return Err(
            "No color scheme found. Expected JSON, or Xresources lines like \
             \"*.color0: #073642\"."
                .to_string(),
        );
    }
    if found != 16 {
        let missing: Vec<String> = ansi
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_none())
            .map(|(index, _)| index.to_string())
            .collect();
        return Err(format!(
            "A scheme needs all 16 ANSI colors; color{} {} missing.",
            if missing.len() == 1 { "" } else { "s" },
            missing.join(", ")
        ));
    }
    // Background and foreground are the two an Xresources file most often
    // leaves to the terminal's own defaults, and they are recoverable from the
    // palette: slot 0 and slot 7 are what a bare xterm uses.
    let background = background.unwrap_or_else(|| ansi[0].expect("all 16 slots present"));
    let foreground = foreground.unwrap_or_else(|| ansi[7].expect("all 16 slots present"));

    Ok(ImportedScheme {
        name: String::new(),
        author: None,
        background,
        foreground,
        ansi: ansi.map(|slot| slot.expect("all 16 slots present")),
    })
}

/// Write a scheme as terminal.sexy JSON.
///
/// That format rather than one of our own, for two reasons: it is what the
/// bundled collection is published in, so an exported scheme can be pasted
/// straight into terminal.sexy's own editor; and [`parse_scheme`] reads it back,
/// so export and import are inverses instead of two half-compatible features.
pub fn export_scheme(
    name: &str,
    author: Option<&str>,
    background: Rgb,
    foreground: Rgb,
    ansi: &[Rgb; 16],
) -> String {
    let mut out = String::from("{\n");
    out.push_str(&format!("  \"name\": {},\n", json_string(name)));
    if let Some(author) = author.map(str::trim).filter(|a| !a.is_empty()) {
        out.push_str(&format!("  \"author\": {},\n", json_string(author)));
    }
    out.push_str(&format!(
        "  \"background\": \"{}\",\n",
        format_hex(background)
    ));
    out.push_str(&format!(
        "  \"foreground\": \"{}\",\n",
        format_hex(foreground)
    ));
    out.push_str("  \"color\": [\n");
    for (index, color) in ansi.iter().enumerate() {
        let comma = if index + 1 == ansi.len() { "" } else { "," };
        out.push_str(&format!("    \"{}\"{comma}\n", format_hex(*color)));
    }
    out.push_str("  ]\n}\n");
    out
}

/// Quote a string for JSON. Delegated to `serde_json` rather than hand-escaped:
/// a scheme name is user input and can hold quotes, backslashes and newlines.
fn json_string(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// A name that is not already taken, by suffixing a counter.
///
/// Imports collide constantly - half the schemes on the internet are called
/// Solarized Dark, and one of them is already built in - and the alternative to
/// renaming is either refusing the import or silently overwriting a scheme the
/// user built. `taken` is compared case-insensitively, because two schemes whose
/// names differ only in case are indistinguishable in a picker.
pub fn unique_name(base: &str, taken: &[String]) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "Imported" } else { base };
    let is_taken = |candidate: &str| {
        taken
            .iter()
            .any(|name| name.eq_ignore_ascii_case(candidate))
    };
    if !is_taken(base) {
        return base.to_string();
    }
    for suffix in 2..1000 {
        let candidate = format!("{base} ({suffix})");
        if !is_taken(&candidate) {
            return candidate;
        }
    }
    // A thousand schemes of one name is not a case worth a fallible signature;
    // the last candidate is still a usable, if unhelpful, name.
    format!("{base} (1000)")
}
