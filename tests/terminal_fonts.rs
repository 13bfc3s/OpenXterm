use std::path::Path;

use eframe::egui::{Context, FontDefinitions, FontFamily, FontId, RawInput};
use openxterm::terminal_fonts::{
    bundled_terminal_fallback, discover_with, system_font_key, terminal_font_definitions,
    terminal_font_definitions_with, with_interface_font, HERMES_BRAILLE_FIXTURE,
    INTERFACE_MEDIUM_FAMILY, MONOSPACE_FONT_CANDIDATES, TERMINAL_FALLBACK_NAME, UI_ICON_GLYPHS,
};

#[test]
fn bundled_terminal_fallback_covers_the_hermes_braille_fixture() {
    let face = ttf_parser::Face::parse(bundled_terminal_fallback(), 0)
        .expect("bundled terminal fallback must be a valid font");

    let mut cell_advance = None;
    for character in HERMES_BRAILLE_FIXTURE
        .chars()
        .filter(|character: &char| !character.is_whitespace())
    {
        let glyph = face.glyph_index(character).unwrap_or_else(|| {
            panic!(
                "bundled terminal fallback is missing {character:?} (U+{:04X})",
                character as u32
            )
        });
        let advance = face
            .glyph_hor_advance(glyph)
            .expect("terminal fallback glyph must have a horizontal advance");
        assert_eq!(
            *cell_advance.get_or_insert(advance),
            advance,
            "terminal-art fallback glyphs must retain a uniform cell advance"
        );
    }
}

#[test]
fn terminal_font_definitions_register_braille_fallback_for_monospace_text() {
    let definitions = terminal_font_definitions();

    assert!(definitions.font_data.contains_key(TERMINAL_FALLBACK_NAME));
    let monospace = definitions
        .families
        .get(&FontFamily::Monospace)
        .expect("monospace family");
    assert_eq!(
        monospace.last().map(String::as_str),
        Some(TERMINAL_FALLBACK_NAME),
        "fallback should preserve the preferred monospace font and fill missing glyphs"
    );
}

#[test]
fn proportional_family_gets_symbol_and_icon_fallbacks() {
    // UI text (toolbar buttons, tab strip) is proportional, so the symbol
    // fallback and the Phosphor icon font must both back the Proportional
    // family - otherwise the status dot renders as a tofu box and toolbar
    // icons render as nothing.
    let definitions = terminal_font_definitions();
    let proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .expect("proportional family");
    assert!(
        proportional.iter().any(|f| f == TERMINAL_FALLBACK_NAME),
        "symbol fallback should back proportional UI text"
    );
    assert!(
        proportional.iter().any(|f| f == "phosphor"),
        "phosphor icon font should back proportional UI text"
    );
}

/// The name of the first font in `family`'s fallback chain whose cmap covers
/// `character` - i.e. the font egui will actually rasterize the glyph from.
fn resolving_font(
    definitions: &eframe::egui::FontDefinitions,
    family: &FontFamily,
    character: char,
) -> Option<String> {
    definitions
        .families
        .get(family)
        .expect("family")
        .iter()
        .find(|name| {
            let data = &definitions.font_data[*name];
            ttf_parser::Face::parse((*data.font).as_ref(), data.index)
                .ok()
                .and_then(|face| face.glyph_index(character))
                .is_some()
        })
        .cloned()
}

#[test]
fn ui_icons_resolve_to_phosphor_not_the_powerline_symbol_font() {
    // Regression: the bundled symbol font carries Powerline's U+E0A0-U+E0BF
    // block, which overlaps twelve Phosphor icons. While the symbol font sat
    // ahead of Phosphor in the Proportional chain, ARROWS_OUT (U+E0A2)
    // rendered as Powerline's "readonly" padlock, so the Fullscreen button
    // showed a lock instead of out-pointing arrows.
    let definitions = terminal_font_definitions();

    for (name, glyph) in UI_ICON_GLYPHS {
        let character = glyph
            .chars()
            .next()
            .unwrap_or_else(|| panic!("{name} icon constant is empty"));
        let resolved = resolving_font(&definitions, &FontFamily::Proportional, character);
        assert_eq!(
            resolved.as_deref(),
            Some("phosphor"),
            "{name} (U+{:04X}) must rasterize from Phosphor, not {:?}",
            character as u32,
            resolved
        );
    }
}

#[test]
fn the_terminal_never_resolves_powerline_glyphs_to_an_icon() {
    // Prompt themes (powerlevel10k, starship, tmux) draw the U+E0A0-U+E0BF
    // separators, and those are terminal - Monospace - text. Phosphor claims
    // the same codepoints, so it must never join the Monospace chain;
    // otherwise a prompt separator could rasterize as a toolbar icon.
    let definitions = terminal_font_definitions();
    let monospace = definitions
        .families
        .get(&FontFamily::Monospace)
        .expect("monospace family");
    assert!(
        !monospace.iter().any(|f| f == "phosphor"),
        "the icon font must stay out of the terminal family (got {monospace:?})"
    );

    for character in ['\u{e0a0}', '\u{e0a2}', '\u{e0b0}', '\u{e0b2}'] {
        let resolved = resolving_font(&definitions, &FontFamily::Monospace, character);
        assert!(
            resolved.is_some_and(|font| font != "phosphor"),
            "Powerline U+{:04X} must not come from the icon font",
            character as u32
        );
    }

    // The symbol font is the terminal's last-resort Powerline coverage, used
    // when the user selects a system monospace font that lacks the block.
    let face = ttf_parser::Face::parse(bundled_terminal_fallback(), 0).expect("symbol font");
    for character in ['\u{e0a0}', '\u{e0a2}', '\u{e0b0}', '\u{e0b2}'] {
        assert!(
            face.glyph_index(character).is_some(),
            "symbol font should still cover Powerline U+{:04X}",
            character as u32
        );
    }
}

#[test]
fn ui_text_still_falls_through_to_the_symbol_font_for_geometric_glyphs() {
    // Geometric and Braille glyphs are absent from Phosphor, so proportional
    // UI text still falls through to the symbol font for them - this is what
    // keeps the tab strip's status dot from rendering as a tofu box.
    let definitions = terminal_font_definitions();

    for character in ['\u{25cf}', '\u{2588}', '\u{28ff}'] {
        assert_eq!(
            resolving_font(&definitions, &FontFamily::Proportional, character).as_deref(),
            Some(TERMINAL_FALLBACK_NAME),
            "U+{:04X} must still fall through to the symbol font in UI text",
            character as u32
        );
    }
}

#[test]
fn phosphor_is_registered_ahead_of_the_symbol_font_in_proportional() {
    let definitions = terminal_font_definitions();
    let proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .expect("proportional family");

    let phosphor = proportional
        .iter()
        .position(|f| f == "phosphor")
        .expect("phosphor registered");
    let symbols = proportional
        .iter()
        .position(|f| f == TERMINAL_FALLBACK_NAME)
        .expect("symbol fallback registered");
    assert!(
        phosphor < symbols,
        "Phosphor must outrank the symbol font in the UI family (got {proportional:?})"
    );
}

#[test]
fn discovery_picks_the_first_existing_path_per_family_in_order() {
    // Only the second DejaVu candidate and the first Ubuntu Mono candidate
    // "exist"; each family yields one entry, in candidate order.
    let present = [
        "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
    ];
    let found = discover_with(|path: &Path| present.iter().any(|p| Path::new(p) == path));

    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "DejaVu Sans Mono");
    assert_eq!(
        found[0].path,
        Path::new("/usr/share/fonts/dejavu/DejaVuSansMono.ttf")
    );
    assert_eq!(found[1].name, "Ubuntu Mono");

    // Nothing installed -> nothing offered (the UI shows only "Default").
    assert!(discover_with(|_| false).is_empty());
}

#[test]
fn every_font_candidate_has_a_name_and_at_least_one_path() {
    for (name, paths) in MONOSPACE_FONT_CANDIDATES {
        assert!(!name.is_empty());
        assert!(!paths.is_empty(), "{name} has no candidate paths");
        for path in *paths {
            assert!(path.starts_with('/'), "{name}: {path} should be absolute");
        }
    }
}

#[test]
fn selected_font_is_prepended_to_monospace_ahead_of_the_fallback() {
    let bytes = bundled_terminal_fallback().to_vec();
    let definitions = terminal_font_definitions_with(Some(("DejaVu Sans Mono", bytes)));

    let key = system_font_key("DejaVu Sans Mono");
    assert!(definitions.font_data.contains_key(&key));
    let monospace = definitions
        .families
        .get(&FontFamily::Monospace)
        .expect("monospace family");
    // Chosen font wins glyph lookup; symbol fallback stays last.
    assert_eq!(monospace.first().map(String::as_str), Some(key.as_str()));
    assert_eq!(
        monospace.last().map(String::as_str),
        Some(TERMINAL_FALLBACK_NAME)
    );

    // No selection is the plain baseline (no system font registered).
    let baseline = terminal_font_definitions_with(None);
    assert!(!baseline
        .font_data
        .keys()
        .any(|k| k.starts_with("system-mono:")));
}

#[test]
fn braille_fallback_matches_the_primary_terminal_cell_width() {
    let context = Context::default();
    context.set_fonts(terminal_font_definitions());
    let mut widths = None;
    context
        .run_ui(RawInput::default(), |ui| {
            widths = Some(ui.fonts_mut(|fonts| {
                let font = FontId::monospace(14.0);
                (
                    fonts.glyph_width(&font, 'm'),
                    fonts.glyph_width(&font, '⣿'),
                    fonts.glyph_width(&font, '█'),
                )
            }));
        })
        .textures_delta
        .clear();
    let (cell, braille, block) = widths.expect("font metrics");

    for (name, width) in [("Braille", braille), ("block", block)] {
        assert!(
            (width - cell).abs() <= 0.01 * cell,
            "{name} glyph width {width} must match terminal cell width {cell}"
        );
    }
}

#[test]
fn only_the_first_installed_cjk_font_is_used_plus_unifont() {
    use openxterm::terminal_fonts::discover_fallbacks_with;
    use std::path::Path;

    let installed = [
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/opentype/unifont/unifont_upper.otf",
    ];
    let found = discover_fallbacks_with(|path| installed.iter().any(|p| Path::new(p) == path));

    let names: Vec<&str> = found.iter().map(|font| font.name.as_str()).collect();
    assert_eq!(names, ["Droid Sans Fallback", "Unifont Upper"]);
}

#[test]
fn the_noto_cjk_collection_uses_its_monospace_face() {
    use openxterm::terminal_fonts::discover_fallbacks_with;

    let found = discover_fallbacks_with(|path| path.ends_with("NotoSansCJK-Regular.ttc"));

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "Noto Sans Mono CJK");
    assert_eq!(found[0].index, 5);
}

#[test]
fn no_installed_fallbacks_leaves_the_definitions_alone() {
    use openxterm::terminal_fonts::{terminal_font_definitions, with_fallback_fonts};

    let plain = terminal_font_definitions();
    let same = with_fallback_fonts(terminal_font_definitions(), &[]);

    assert_eq!(plain.families, same.families);
}

/// Fallbacks go last in both families, so they never replace a glyph the
/// terminal font, the symbol font, or an icon already supplies.
#[test]
fn fallback_fonts_are_appended_behind_everything_else() {
    use eframe::egui::FontFamily;
    use openxterm::terminal_fonts::{terminal_font_definitions, with_fallback_fonts};

    let bytes: &'static [u8] = openxterm::terminal_fonts::bundled_terminal_fallback();
    let definitions = with_fallback_fonts(
        terminal_font_definitions(),
        &[("Noto Sans Mono CJK".to_string(), bytes, 5)],
    );

    for family in [FontFamily::Monospace, FontFamily::Proportional] {
        assert_eq!(
            definitions.families[&family].last().map(String::as_str),
            Some("system-fallback:Noto Sans Mono CJK")
        );
    }
    assert_eq!(
        definitions.font_data["system-fallback:Noto Sans Mono CJK"].index,
        5
    );
}

/// A profile's font is its own family: that font first, then the monospace
/// chain, so a glyph it lacks still draws.
#[test]
fn a_profile_font_is_a_family_that_falls_back_to_the_monospace_chain() {
    use eframe::egui::FontFamily;
    let base = openxterm::terminal_fonts::terminal_font_definitions();
    let monospace = base.families[&FontFamily::Monospace].clone();
    let defs = openxterm::terminal_fonts::with_profile_fonts(
        base,
        &[("Some Mono".to_string(), vec![0u8; 4])],
    );
    let family = openxterm::terminal_fonts::profile_font_family("Some Mono");
    let chain = &defs.families[&family];
    let key = openxterm::terminal_fonts::system_font_key("Some Mono");
    assert_eq!(chain[0], key);
    assert_eq!(&chain[1..], &monospace[..]);
    assert!(defs.font_data.contains_key(&key));
    // The global monospace family is untouched.
    assert_eq!(defs.families[&FontFamily::Monospace], monospace);
}

/// The modern look sets the interface in its own font. The terminal's fonts,
/// and every font of the Legacy Look, are as they were.
#[test]
fn the_interface_font_is_the_modern_looks_alone() {
    let before = terminal_font_definitions();
    let legacy = with_interface_font(terminal_font_definitions(), false);
    let modern = with_interface_font(terminal_font_definitions(), true);

    for looks in [&legacy, &modern] {
        assert_eq!(
            looks.families[&FontFamily::Monospace],
            before.families[&FontFamily::Monospace]
        );
    }
    assert_eq!(
        legacy.families[&FontFamily::Proportional],
        before.families[&FontFamily::Proportional]
    );
    let medium = FontFamily::Name(INTERFACE_MEDIUM_FAMILY.into());
    for (family, font) in [
        (FontFamily::Proportional, "Geist"),
        (medium.clone(), "Geist Medium"),
    ] {
        assert_eq!(modern.families[&family][0], font);
        assert_eq!(
            modern.families[&family][1..],
            before.families[&FontFamily::Proportional]
        );
    }
    // Named in either look, so that text asking for it is never a panic.
    assert!(legacy.families.contains_key(&medium));
}

/// Icons share their code points with other fonts' private characters. Put in
/// front of the icon font, the interface font must not have any of them.
#[test]
fn the_interface_font_takes_no_icons_over() {
    let modern = with_interface_font(terminal_font_definitions(), true);
    for (name, glyph) in UI_ICON_GLYPHS {
        for character in glyph.chars() {
            assert_eq!(
                resolving_font(&modern, &FontFamily::Proportional, character).as_deref(),
                Some("phosphor"),
                "{name}"
            );
        }
    }
}

/// The size of the picture of each letter of `text`, drawn in the terminal's
/// font. A joined pair is one picture and an empty one.
fn pictures(definitions: FontDefinitions, text: &str) -> Vec<[u16; 2]> {
    let context = Context::default();
    context.set_fonts(definitions);
    let mut sizes = Vec::new();
    let draw = |ui: &mut eframe::egui::Ui| {
        let drawn = ui.fonts_mut(|fonts| {
            fonts.layout_no_wrap(
                text.to_string(),
                FontId::monospace(20.0),
                eframe::egui::Color32::WHITE,
            )
        });
        sizes = drawn.rows[0]
            .glyphs
            .iter()
            .map(|glyph| {
                let uv = glyph.uv_rect;
                [uv.max[0] - uv.min[0], uv.max[1] - uv.min[1]]
            })
            .collect();
    };
    context
        .run_ui(RawInput::default(), draw)
        .textures_delta
        .clear();
    sizes
}

/// Programs line things up by character, so the terminal shows `->` as two.
#[test]
fn the_terminal_never_joins_characters_into_one_picture() {
    use openxterm::terminal_fonts::{with_profile_fonts, without_ligatures};

    // Any font that joins these will do; the interface's own does.
    let joining = include_bytes!("../assets/fonts/Geist-Regular.ttf").to_vec();
    let mut raw = terminal_font_definitions();
    raw.font_data.insert(
        "raw".to_string(),
        eframe::egui::FontData::from_owned(joining.clone()).into(),
    );
    raw.families
        .get_mut(&FontFamily::Monospace)
        .expect("a monospace family")
        .insert(0, "raw".to_string());
    let text = "-> fi";
    let empty = |sizes: &[[u16; 2]]| sizes.iter().filter(|size| size[0] == 0).count();
    // The space has no picture either.
    assert!(empty(&pictures(raw, text)) > 1, "the font joins nothing");

    let chosen = terminal_font_definitions_with(Some(("Joining", joining.clone())));
    assert_eq!(empty(&pictures(chosen, text)), 1);
    let profile = with_profile_fonts(
        terminal_font_definitions(),
        &[("Joining".to_string(), joining.clone())],
    );
    let data = &profile.font_data[&system_font_key("Joining")].font;
    assert_eq!((**data).as_ref(), &without_ligatures(joining.clone())[..]);
    // And the terminal's own font, for every pair of characters.
    let all: Vec<char> = ('!'..='~').collect();
    let pairs: String = all
        .iter()
        .flat_map(|a| all.iter().flat_map(move |b| [*a, *b]))
        .collect();
    assert_eq!(empty(&pictures(terminal_font_definitions(), &pairs)), 0);

    // A collection, and files that are no fonts at all.
    let mut collection = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10".to_vec();
    collection.extend(b"\0\x01\0\0\0\x01\0\0\0\0\0\0GSUB");
    assert!(without_ligatures(collection).ends_with(b"GSU "));
    for junk in [
        &b""[..],
        b"GSUB",
        b"ttcf\xff\xff\xff\xff\xff\xff\xff\xff\xff",
    ] {
        assert_eq!(without_ligatures(junk.to_vec()), junk);
    }
}
