//! Rendering of styled terminal cells into egui text layouts.

use std::borrow::Cow;

use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, Stroke, TextFormat};

use crate::controllers::theme_palette::perceived_luma;
use crate::term_screen::{Cell, CellStyle, TermColor};

/// A terminal color scheme: default foreground/background plus the 16
/// named ANSI colors. Indexes 16-255 keep the standard xterm cube/ramp.
#[derive(Clone, Debug, PartialEq)]
pub struct TermTheme {
    pub name: Cow<'static, str>,
    pub foreground: Color32,
    pub background: Color32,
    pub ansi: [Color32; 16],
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The first color schemes; the first entry is the application default.
///
/// The rest of the built-in set comes from [`crate::window_schemes`] and the
/// terminal.sexy collection - see [`builtin_themes`], which is what callers
/// should enumerate. Monokai used to
/// live here as an uncredited port and now comes from the collection under the
/// same name, so a saved `terminal_theme` naming it keeps resolving.
pub const BUILTIN_THEMES: [TermTheme; 3] = [
    TermTheme {
        name: Cow::Borrowed("OpenXterm Dark"),
        foreground: rgb(229, 229, 229),
        background: rgb(24, 26, 27),
        ansi: [
            rgb(0, 0, 0),
            rgb(205, 49, 49),
            rgb(13, 188, 121),
            rgb(229, 229, 16),
            rgb(36, 114, 200),
            rgb(188, 63, 188),
            rgb(17, 168, 205),
            rgb(229, 229, 229),
            rgb(102, 102, 102),
            rgb(241, 76, 76),
            rgb(35, 209, 139),
            rgb(245, 245, 67),
            rgb(59, 142, 234),
            rgb(214, 112, 214),
            rgb(41, 184, 219),
            rgb(255, 255, 255),
        ],
    },
    TermTheme {
        name: Cow::Borrowed("Solarized Dark"),
        foreground: rgb(131, 148, 150),
        background: rgb(0, 43, 54),
        ansi: [
            rgb(7, 54, 66),
            rgb(220, 50, 47),
            rgb(133, 153, 0),
            rgb(181, 137, 0),
            rgb(38, 139, 210),
            rgb(211, 54, 130),
            rgb(42, 161, 152),
            rgb(238, 232, 213),
            rgb(0, 43, 54),
            rgb(203, 75, 22),
            rgb(88, 110, 117),
            rgb(101, 123, 131),
            rgb(131, 148, 150),
            rgb(108, 113, 196),
            rgb(147, 161, 161),
            rgb(253, 246, 227),
        ],
    },
    TermTheme {
        name: Cow::Borrowed("Light"),
        foreground: rgb(56, 58, 66),
        background: rgb(250, 250, 250),
        ansi: [
            rgb(0, 0, 0),
            rgb(202, 18, 67),
            rgb(35, 151, 78),
            rgb(176, 137, 0),
            rgb(0, 113, 193),
            rgb(163, 21, 178),
            rgb(0, 150, 166),
            rgb(150, 152, 150),
            rgb(102, 102, 102),
            rgb(223, 41, 53),
            rgb(29, 184, 90),
            rgb(200, 160, 0),
            rgb(28, 133, 218),
            rgb(191, 47, 207),
            rgb(0, 170, 187),
            rgb(40, 44, 52),
        ],
    },
];

/// Every theme that ships with the application: the hand-written ones, the ones
/// that match a window scheme, then every scheme in the terminal.sexy
/// collection.
///
/// A function rather than a constant because the others are built from their
/// own lists rather than written out here. The first entry is
/// still the application default.
pub fn builtin_themes() -> Vec<TermTheme> {
    BUILTIN_THEMES
        .iter()
        .cloned()
        .chain(
            crate::window_schemes::WINDOW_SCHEMES
                .iter()
                .map(crate::window_schemes::WindowScheme::term_theme),
        )
        .chain(
            crate::collection_schemes::COLLECTION_SCHEMES
                .iter()
                .map(crate::collection_schemes::CollectionScheme::term_theme),
        )
        .collect()
}

/// Every theme there is to choose: the built-in ones, then the user's own.
///
/// A scheme the user made wins over a built-in one of the same name. New ones
/// cannot take a built-in's name, but a release can add a built-in called what
/// theirs already is, and their terminal must not change color for it.
pub fn available_themes(custom: &[TermTheme]) -> Vec<TermTheme> {
    builtin_themes()
        .into_iter()
        .filter(|theme| custom.iter().all(|own| own.name != theme.name))
        .chain(custom.iter().cloned())
        .collect()
}

/// Look up a theme by name among everything built in and the user's custom
/// themes, defaulting to the first built-in.
pub fn theme_by_name(name: &str, custom: &[TermTheme]) -> TermTheme {
    available_themes(custom)
        .into_iter()
        .find(|theme| theme.name == name)
        .unwrap_or_else(|| BUILTIN_THEMES[0].clone())
}

/// Resolve a terminal color through the theme: the 16 named ANSI slots
/// come from the theme, everything else from the xterm cube/ramp or the
/// literal RGB value.
pub fn themed_color(color: TermColor, theme: &TermTheme) -> Color32 {
    match color {
        TermColor::Indexed(index) if index < 16 => theme.ansi[index as usize],
        other => {
            let (r, g, b) = other.to_rgb();
            Color32::from_rgb(r, g, b)
        }
    }
}

/// Bold text, without a bold font: its color, a third further from what it is
/// drawn on. Lighter on a dark background, darker on a light one, where a
/// lighter color would make bold the faintest text on the screen.
fn embolden(color: Color32, background: Color32) -> Color32 {
    let luma = |c: Color32| perceived_luma([c.r(), c.g(), c.b()]);
    let moved = |channel: u8| {
        if luma(color) < luma(background) {
            channel - channel / 3
        } else {
            channel.saturating_add((255 - channel) / 3)
        }
    };
    Color32::from_rgb(moved(color.r()), moved(color.g()), moved(color.b()))
}

/// Resolve a cell style to concrete colors through the theme.
pub fn effective_colors(style: &CellStyle, theme: &TermTheme) -> (Color32, Color32) {
    let fg = style
        .fg
        .map(|color| themed_color(color, theme))
        .unwrap_or(theme.foreground);
    let bg = style
        .bg
        .map(|color| themed_color(color, theme))
        .unwrap_or(theme.background);
    let (mut fg, bg) = if style.inverse { (bg, fg) } else { (fg, bg) };
    if style.bold {
        fg = embolden(fg, bg);
    }
    (fg, bg)
}

/// Build one line's layout job from styled cells, merging runs of equal
/// style into single appends.
pub fn line_layout(cells: &[Cell], font: FontId, theme: &TermTheme) -> LayoutJob {
    line_layout_on_grid(cells, font, theme, None)
}

/// The character grid a row is drawn on: the width of one cell, and how wide
/// the font actually draws a given character.
pub struct CellGrid<'a> {
    pub cell_width: f32,
    pub advance: &'a dyn Fn(char) -> f32,
}

/// [`line_layout`], keeping every glyph on the character grid.
///
/// A row is laid out as text, so each glyph advances by its own width, and
/// that is not the cell's. The terminal font's is a fraction of a pixel off
/// (a cell is a whole number of pixels), which adds up to several columns
/// along a row; a glyph from a fallback font (CJK, symbols, a prompt's icons)
/// can be off by more. Left alone the text drifts off the grid the mouse is
/// mapped to, and a selection starts left or right of where it was drawn.
///
/// So each run is letter-spaced by what its glyphs are short of (or over)
/// their cells - two for a wide character - and only glyphs that are short by
/// the same share a run. egui spaces between the glyphs of a section, never
/// after the last, so what the last is short of is added before whatever
/// follows, as that section's leading space.
pub fn line_layout_on_grid(
    cells: &[Cell],
    font: FontId,
    theme: &TermTheme,
    grid: Option<&CellGrid<'_>>,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    if cells.is_empty() {
        job.append(" ", 0.0, TextFormat::simple(font, theme.foreground));
        return job;
    }

    // What an ordinary character is short of its cell.
    let ascii_short = grid.map_or(0.0, |grid| grid.cell_width - (grid.advance)('m'));
    let mut run = Run::new(cells[0].style, ascii_short);
    // How far the last section left the pen from its cell boundary.
    let mut owed = 0.0_f32;
    for (index, cell) in cells.iter().enumerate() {
        // The hidden half of a wide character: the lead glyph already
        // spans both columns visually.
        if cell.is_wide_continuation() {
            continue;
        }
        // The base glyph plus any combining marks, so composed characters
        // (accents, ZWJ/variation-selector sequences) render as one grapheme
        // in the cell.
        let mut glyphs = composed_glyphs(
            &cell
                .glyph()
                .filter(|ch| drawn_glyph(*ch))
                .collect::<Vec<_>>(),
        );
        let short = match grid {
            None => 0.0,
            Some(grid) => {
                if glyphs.is_empty() {
                    glyphs.push(' ');
                }
                if glyphs.len() == 1 && glyphs[0].is_ascii() {
                    ascii_short
                } else {
                    let span = if cells.get(index + 1).is_some_and(Cell::is_wide_continuation) {
                        2.0
                    } else {
                        1.0
                    };
                    let drawn: f32 = glyphs.iter().map(|ch| (grid.advance)(*ch)).sum();
                    span * grid.cell_width - drawn
                }
            }
        };
        // A mark takes no room of its own, so no spacing may be put before
        // it: on the grid, a cell with one is a section by itself.
        let marked = grid.is_some() && glyphs.len() > 1;
        let joins =
            !marked && !run.marked && cell.style == run.style && (short - run.short).abs() < 0.001;
        if !joins && !run.text.is_empty() {
            append_run(&mut job, &run, &font, theme, owed);
            owed = run.short;
            run.text.clear();
        }
        if run.text.is_empty() {
            run.style = cell.style;
            run.short = short;
            run.marked = marked;
        }
        run.text.extend(glyphs);
    }
    if !run.text.is_empty() || job.sections.is_empty() {
        append_run(&mut job, &run, &font, theme, owed);
    }
    job
}

/// Characters laid out as one section.
struct Run {
    text: String,
    style: CellStyle,
    /// What each glyph is short of its cell; negative when it is wider.
    short: f32,
    /// One cell, with combining marks.
    marked: bool,
}

impl Run {
    fn new(style: CellStyle, short: f32) -> Self {
        Self {
            text: String::new(),
            style,
            short,
            marked: false,
        }
    }
}

/// The characters to draw for a cell's glyph (`chars`: its base and marks,
/// invisible ones already dropped), with conjoining Hangul jamo composed.
///
/// Text is drawn without shaping, so a syllable sent as its jamo (ᄒ + ᅡ +
/// ᆫ, as macOS file names and some input methods produce) was drawn as three
/// glyphs side by side: wider than its two columns, it covered the next
/// cell. Unicode defines that composition arithmetically, so the cell is
/// drawn as the one precomposed syllable (한) it stands for. Only drawing
/// changes: the cell keeps its jamo, so copy and search return what was sent.
pub fn composed_glyphs(chars: &[char]) -> Vec<char> {
    const L_BASE: u32 = 0x1100;
    const V_BASE: u32 = 0x1161;
    const T_BASE: u32 = 0x11A7;
    const S_BASE: u32 = 0xAC00;
    const V_COUNT: u32 = 21;
    const T_COUNT: u32 = 28;
    let leading = |ch: char| (0x1100..=0x1112).contains(&(ch as u32));
    let vowel = |ch: char| (0x1161..=0x1175).contains(&(ch as u32));
    let trailing = |ch: char| (0x11A8..=0x11C2).contains(&(ch as u32));
    let mut out = Vec::with_capacity(chars.len());
    let mut index = 0;
    while index < chars.len() {
        let (l, v) = (chars[index], chars.get(index + 1).copied());
        match v {
            Some(v) if leading(l) && vowel(v) => {
                let t = chars.get(index + 2).copied().filter(|t| trailing(*t));
                let t_index = t.map_or(0, |t| t as u32 - T_BASE);
                let syllable = S_BASE
                    + ((l as u32 - L_BASE) * V_COUNT + (v as u32 - V_BASE)) * T_COUNT
                    + t_index;
                out.push(char::from_u32(syllable).unwrap_or(l));
                index += if t.is_some() { 3 } else { 2 };
            }
            _ => {
                out.push(l);
                index += 1;
            }
        }
    }
    out
}

/// Whether `ch` is drawn at all. Variation selectors, zero-width joiners and
/// the like only steer how the characters around them are shown; a font
/// without a glyph for one draws a "missing" box, which also took up room
/// and pushed the next cell's character over. They stay in the cell, so
/// copying and searching still give them back.
pub fn drawn_glyph(ch: char) -> bool {
    !matches!(
        ch,
        '\u{200B}'..='\u{200F}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{E0100}'..='\u{E01EF}'
    )
}

fn append_run(
    job: &mut LayoutJob,
    run: &Run,
    font: &FontId,
    theme: &TermTheme,
    leading_space: f32,
) {
    let style = &run.style;
    let (fg, bg) = effective_colors(style, theme);
    let format = TextFormat {
        font_id: font.clone(),
        extra_letter_spacing: if run.marked { 0.0 } else { run.short },
        color: fg,
        background: if bg == theme.background {
            Color32::TRANSPARENT
        } else {
            bg
        },
        italics: style.italic,
        underline: if style.underline {
            Stroke::new(1.0_f32, fg)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    job.append(&run.text, leading_space, format);
}

/// The `http(s)://` URL span covering column `col` in `line`, if any,
/// returned as its text. Detection mirrors [`highlight_cells`]: a
/// `http://` or `https://` prefix (case-insensitive) run up to the next
/// whitespace. Columns are character indices, matching terminal cells.
pub fn url_at(line: &str, col: usize) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    let prefix_at = |start: usize, prefix: &str| {
        prefix.chars().enumerate().all(|(offset, expected)| {
            chars
                .get(start + offset)
                .is_some_and(|ch| ch.eq_ignore_ascii_case(&expected))
        })
    };
    let mut index = 0;
    while index < chars.len() {
        if prefix_at(index, "http://") || prefix_at(index, "https://") {
            let len = chars[index..]
                .iter()
                .take_while(|ch| !ch.is_whitespace())
                .count();
            if (index..index + len).contains(&col) {
                return Some(chars[index..index + len].iter().collect());
            }
            index += len;
        } else {
            index += 1;
        }
    }
    None
}

/// Invert the block cursor's cell if `cursor` is on this line, padding a
/// line shorter than the cursor column with blank cells first.
pub fn invert_cursor_cell(line: &mut Vec<Cell>, line_index: usize, cursor: Option<(usize, usize)>) {
    if let Some((cursor_line, col)) = cursor {
        if cursor_line == line_index {
            if line.len() <= col {
                line.resize(col + 1, Cell::default());
            }
            line[col].style.inverse = !line[col].style.inverse;
        }
    }
}

/// Invert the cells of this line that fall inside an ordered selection
/// `range` of `((line, col), (line, col))`, end column inclusive.
pub fn invert_selected_cells(
    line: &mut [Cell],
    line_index: usize,
    range: Option<((usize, usize), (usize, usize))>,
) {
    let Some((start, end)) = range else {
        return;
    };
    if line_index < start.0 || line_index > end.0 {
        return;
    }
    let from = if line_index == start.0 { start.1 } else { 0 };
    let to = if line_index == end.0 {
        (end.1 + 1).min(line.len())
    } else {
        line.len()
    };
    for cell in line.iter_mut().skip(from).take(to.saturating_sub(from)) {
        cell.style.inverse = !cell.style.inverse;
    }
}

/// Paint scrollback-search matches on one line: `(start, end, current)` cell
/// ranges, end exclusive. Every match gets a yellow background and the current
/// one orange, both with black text, so they read on any theme.
pub fn mark_search_matches(line: &mut [Cell], marks: &[(usize, usize, bool)]) {
    for &(start, end, current) in marks {
        let background = if current {
            TermColor::Rgb(255, 140, 0)
        } else {
            TermColor::Rgb(240, 210, 80)
        };
        for cell in line.iter_mut().take(end).skip(start) {
            cell.style.bg = Some(background);
            cell.style.fg = Some(TermColor::Rgb(0, 0, 0));
            cell.style.inverse = false;
        }
    }
}

/// Highlight interesting spans in program output: URLs (underlined link
/// color), IPv4 addresses (cyan), and error/warning keywords (red /
/// yellow). Only cells without an explicit foreground are touched, so
/// application-colored output keeps its own styling.
pub fn highlight_cells(cells: &mut [Cell]) {
    let chars: Vec<char> = cells.iter().map(|cell| cell.character).collect();

    // Case-insensitive ASCII search over cell characters (indices are cell
    // positions, so this stays correct for non-ASCII lines).
    fn find_ascii(chars: &[char], needle: &str, from: usize) -> Option<usize> {
        let needle: Vec<char> = needle.chars().collect();
        (from..chars.len().checked_sub(needle.len() - 1)?).find(|&start| {
            needle
                .iter()
                .enumerate()
                .all(|(offset, expected)| chars[start + offset].eq_ignore_ascii_case(expected))
        })
    }

    let mut apply = |start: usize, len: usize, fg: TermColor, underline: bool| {
        for cell in cells.iter_mut().skip(start).take(len) {
            if cell.style.fg.is_none() {
                cell.style.fg = Some(fg);
                if underline {
                    cell.style.underline = true;
                }
            }
        }
    };

    // URLs: http:// or https:// through the next whitespace.
    let mut search = 0;
    while let Some(start) = find_ascii(&chars, "http", search) {
        let has_prefix = |prefix: &str| {
            prefix.chars().enumerate().all(|(offset, expected)| {
                chars
                    .get(start + offset)
                    .is_some_and(|ch| ch.eq_ignore_ascii_case(&expected))
            })
        };
        if has_prefix("http://") || has_prefix("https://") {
            let len = chars[start..]
                .iter()
                .take_while(|ch| !ch.is_whitespace())
                .count();
            apply(start, len, TermColor::Indexed(12), true);
            search = start + len;
        } else {
            search = start + 4;
        }
    }

    // Keywords signalling problems.
    for (keyword, color) in [
        ("error", TermColor::Indexed(9)),
        ("fatal", TermColor::Indexed(9)),
        ("failed", TermColor::Indexed(9)),
        ("failure", TermColor::Indexed(9)),
        ("warning", TermColor::Indexed(11)),
    ] {
        let mut search = 0;
        while let Some(start) = find_ascii(&chars, keyword, search) {
            let len = keyword.chars().count();
            apply(start, len, color, false);
            search = start + len;
        }
    }

    // IPv4 addresses: four 1-3 digit groups separated by dots.
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_ascii_digit()
            && (index == 0 || (!chars[index - 1].is_ascii_digit() && chars[index - 1] != '.'))
        {
            if let Some(len) = ipv4_length(&chars[index..]) {
                apply(index, len, TermColor::Indexed(14), false);
                index += len;
                continue;
            }
        }
        index += 1;
    }
}

/// Length of an IPv4 address starting at the slice head, if present.
fn ipv4_length(chars: &[char]) -> Option<usize> {
    let mut position = 0;
    for group in 0..4 {
        let digits = chars[position..]
            .iter()
            .take_while(|ch| ch.is_ascii_digit())
            .count();
        if !(1..=3).contains(&digits) {
            return None;
        }
        let value: u32 = chars[position..position + digits]
            .iter()
            .collect::<String>()
            .parse()
            .ok()?;
        if value > 255 {
            return None;
        }
        position += digits;
        if group < 3 {
            if chars.get(position) != Some(&'.') {
                return None;
            }
            position += 1;
        }
    }
    // Reject longer dotted sequences like 1.2.3.4.5.
    if chars.get(position) == Some(&'.')
        && chars.get(position + 1).is_some_and(char::is_ascii_digit)
    {
        return None;
    }
    Some(position)
}
