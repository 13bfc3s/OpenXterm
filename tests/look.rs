//! The modern look's rules, and which look the settings ask for.

use openxterm::controllers::look::{
    chosen_surfaces, palette, readable, session_mark, session_tint, stock_palette, surfaces,
    text_on, Look, Surfaces,
};
use openxterm::controllers::oklch::Oklch;
use openxterm::controllers::theme_palette::{contrast_ratio, palette_for, ChromePalette, Rgb};
use openxterm::ui_prefs::{UiPrefs, UiTheme};

/// Every built-in scheme as the modern look starts from it.
fn palettes() -> Vec<(String, ChromePalette)> {
    UiTheme::ALL
        .iter()
        .map(|theme| (format!("{theme:?}"), palette(*theme, true)))
        .collect()
}

/// The places text is drawn on, and whether quiet text is drawn there too.
fn under_text(s: &Surfaces) -> [(&'static str, Rgb, bool); 9] {
    [
        ("page", s.base, true),
        ("sidebar", s.side, true),
        ("card", s.raised, true),
        ("field", s.field, true),
        ("striped row", s.stripe, true),
        ("selected row", s.selected, true),
        ("button", s.control, true),
        ("hovered button", s.control_hover, false),
        ("pressed button", s.control_press, false),
    ]
}

#[test]
fn every_built_in_scheme_meets_aa_in_the_modern_look() {
    let mut failures = Vec::new();
    for (name, palette) in palettes() {
        let s = readable(surfaces(&palette));
        let mut check = |what: String, measured: f32, needed: f32| {
            if measured < needed {
                failures.push(format!("{name}: {what} {measured:.2}:1 < {needed}:1"));
            }
        };
        for (place, below, quiet) in under_text(&s) {
            check(
                format!("text on {place}"),
                contrast_ratio(s.text, below),
                4.5,
            );
            if quiet {
                check(
                    format!("weak on {place}"),
                    contrast_ratio(s.weak, below),
                    4.5,
                );
            }
            if quiet && place != "button" {
                check(
                    format!("link on {place}"),
                    contrast_ratio(s.link, below),
                    4.5,
                );
                check(
                    format!("accent on {place}"),
                    contrast_ratio(s.accent, below),
                    3.0,
                );
            }
        }
        for (what, color) in [("error", s.error), ("warning", s.warning)] {
            for (place, below) in [("page", s.base), ("sidebar", s.side), ("card", s.raised)] {
                check(
                    format!("{what} on {place}"),
                    contrast_ratio(color, below),
                    4.5,
                );
            }
        }
        check(
            "main button".into(),
            contrast_ratio(text_on(s.accent), s.accent),
            4.5,
        );
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Readability is the text's business: the surfaces are what a scheme is
/// recognized by.
#[test]
fn making_a_scheme_readable_never_moves_its_surfaces() {
    for (name, palette) in palettes() {
        let before = surfaces(&palette);
        let after = readable(before);
        assert_eq!(before.base, palette.panel, "{name}");
        assert_eq!(
            under_text(&before).map(|(_, color, _)| color),
            under_text(&after).map(|(_, color, _)| color),
            "{name}"
        );
        assert_eq!(before.hairline, after.hairline, "{name}");
        assert_eq!(before.edge, after.edge, "{name}");
    }
}

/// High contrast draws its outlines on purpose; a hairline would undo that.
#[test]
fn a_scheme_with_strong_outlines_keeps_them() {
    let strong = palette_for(UiTheme::HighContrast).expect("a palette");
    let s = surfaces(&strong);
    assert_eq!(s.edge, strong.outline);
    assert_eq!(s.hairline, strong.outline);
    assert!(contrast_ratio(s.edge, s.base) >= 7.0);

    let soft = palette_for(UiTheme::Dracula).expect("a palette");
    assert!(contrast_ratio(surfaces(&soft).hairline, soft.panel) < 2.0);
}

#[test]
fn a_scheme_the_user_made_is_drawn_with_the_colors_they_picked() {
    let picked = ChromePalette {
        dark: true,
        background: [10, 0, 0],
        panel: [20, 0, 0],
        inset: [30, 0, 0],
        striped: [40, 0, 0],
        widget: [50, 0, 0],
        widget_hover: [60, 0, 0],
        widget_active: [70, 0, 0],
        outline: [80, 0, 0],
        text: [90, 0, 0],
        accent: [100, 0, 0],
    };
    let s = chosen_surfaces(&picked);
    assert_eq!(s.raised, picked.background);
    assert_eq!(s.base, picked.panel);
    assert_eq!(s.field, picked.inset);
    assert_eq!(s.stripe, picked.striped);
    assert_eq!(s.control, picked.widget);
    assert_eq!(s.control_hover, picked.widget_hover);
    assert_eq!(s.control_press, picked.widget_active);
    assert_eq!(s.edge, picked.outline);
    assert_eq!(s.text, picked.text);
    assert_eq!(s.accent, picked.accent);
}

#[test]
fn text_on_any_fill_can_be_read() {
    for r in (0..=255).step_by(15) {
        for g in (0..=255).step_by(15) {
            for b in (0..=255).step_by(15) {
                let fill = [r as u8, g as u8, b as u8];
                let measured = contrast_ratio(text_on(fill), fill);
                assert!(measured >= 4.5, "{fill:?}: {measured:.2}:1");
            }
        }
    }
}

/// A session's color marks its icon and tints its tab, and the title on the
/// tab stays readable whatever color the user gave it.
#[test]
fn a_sessions_color_shows_without_hiding_its_title() {
    let colors: [Rgb; 6] = [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 0],
        [0, 0, 0],
        [255, 255, 255],
    ];
    for (name, palette) in palettes() {
        let s = readable(surfaces(&palette));
        for color in colors {
            for below in [s.side, s.base, s.raised] {
                let measured = contrast_ratio(session_mark(below, color), below);
                assert!(measured >= 3.0, "{name} {color:?}: mark {measured:.2}:1");
            }
            // The open tab, the others, and one under the pointer.
            let open = session_tint(s.control_hover, color, s.text, true);
            let resting = session_tint(s.side, color, s.weak, false);
            let hovered = session_tint(s.control, color, s.weak, false);
            for (tab, fill, title) in [
                ("open", open, s.text),
                ("resting", resting, s.weak),
                ("hovered", hovered, s.weak),
            ] {
                let measured = contrast_ratio(title, fill);
                assert!(
                    measured >= 4.5,
                    "{name} {color:?}: title on the {tab} tab {measured:.2}:1"
                );
            }
            assert_ne!(
                open, resting,
                "{name} {color:?}: the open tab is not marked"
            );
        }
    }
}

/// Settings files from before the look existed say nothing about it, and get
/// the new one.
#[test]
fn the_modern_look_is_the_default_and_the_legacy_one_is_a_setting() {
    assert_eq!(UiPrefs::default().look(), Look::Modern);

    let mut json = serde_json::to_value(UiPrefs::default()).expect("settings serialize");
    json.as_object_mut()
        .expect("an object")
        .remove("legacy_look")
        .expect("the setting is saved");
    let old: UiPrefs = serde_json::from_value(json.clone()).expect("an older file loads");
    assert_eq!(old.look(), Look::Modern);

    json["legacy_look"] = true.into();
    let kept: UiPrefs = serde_json::from_value(json).expect("the setting loads");
    assert_eq!(kept.look(), Look::Legacy);
}

/// Shading belongs to the Legacy Look. Its own switch is remembered while the
/// modern look is on.
#[test]
fn only_the_legacy_look_is_shaded() {
    for (legacy_look, gradients, shaded) in [
        (false, true, false),
        (false, false, false),
        (true, true, true),
        (true, false, false),
    ] {
        let prefs = UiPrefs {
            legacy_look,
            gradients,
            ..Default::default()
        };
        assert_eq!(prefs.shaded(), shaded, "{legacy_look} {gradients}");
        assert_eq!(prefs.gradients, gradients);
    }
}

/// The three the modern look has palettes of its own for, and the desktop's
/// answer for the one that follows it.
#[test]
fn the_stock_three_have_palettes_in_the_modern_look() {
    for dark in [true, false] {
        assert_eq!(palette(UiTheme::System, dark), stock_palette(dark));
        assert_eq!(palette(UiTheme::Dark, dark), stock_palette(true));
        assert_eq!(palette(UiTheme::Light, dark), stock_palette(false));
    }
}

/// A scheme is known by its background, and that is the page here. Each of
/// these has a lighter shade for its panels, which the Legacy Look fills the
/// window with.
#[test]
fn a_ported_scheme_is_drawn_on_its_published_background() {
    for (theme, published) in [
        (UiTheme::Nord, [46, 52, 64]),
        (UiTheme::SolarizedDark, [0, 43, 54]),
        (UiTheme::SolarizedLight, [253, 246, 227]),
        (UiTheme::GruvboxDark, [40, 40, 40]),
        (UiTheme::GruvboxLight, [251, 241, 199]),
        (UiTheme::Dracula, [40, 42, 54]),
        (UiTheme::TokyoNight, [26, 27, 38]),
        (UiTheme::OneDark, [40, 44, 52]),
    ] {
        assert_eq!(surfaces(&palette(theme, true)).base, published, "{theme:?}");
        // And the Legacy Look keeps what it had.
        assert!(palette_for(theme).is_some());
    }
}

/// Readable text used to cost a scheme its accent: Nord's frost blue was
/// drawn nearly white.
#[test]
fn an_accent_stays_the_color_it_is() {
    for theme in UiTheme::ALL {
        let before = surfaces(&palette(theme, true));
        let after = readable(before);
        for (what, color) in [("accent", after.accent), ("link", after.link)] {
            let (from, to) = (Oklch::of(before.accent), Oklch::of(color));
            if from.chroma < 0.02 {
                continue;
            }
            let apart = (from.hue - to.hue).rem_euclid(std::f32::consts::TAU);
            let apart = apart.min(std::f32::consts::TAU - apart).to_degrees();
            assert!(
                apart < 6.0,
                "{theme:?}: {what} turned by {apart:.1} degrees"
            );
            // Weaker than the scheme's own only where a screen has no stronger
            // color that light.
            let strongest = Oklch::of(
                Oklch {
                    lightness: to.lightness,
                    ..from
                }
                .to_rgb(),
            );
            assert!(
                to.chroma > strongest.chroma - 0.01,
                "{theme:?}: {what} faded to {:.3}, {:.3} can be shown",
                to.chroma,
                strongest.chroma
            );
        }
    }
    let nord = readable(surfaces(&palette(UiTheme::Nord, true)));
    assert_eq!(nord.accent, [136, 192, 208]);
}

/// The fields of a light scheme are lighter than its page. The ramp an
/// imported scheme gets made them a grey slab.
#[test]
fn a_light_schemes_fields_are_light() {
    for theme in UiTheme::ALL {
        let s = surfaces(&palette(theme, false));
        if !s.dark {
            assert!(
                Oklch::of(s.field).lightness >= Oklch::of(s.base).lightness,
                "{theme:?}"
            );
        }
    }
}

/// What people look at for hours stays near grey in OpenXterm's own schemes;
/// the accent carries the color.
#[test]
fn openxterms_own_schemes_have_quiet_surfaces() {
    for theme in [
        UiTheme::GraphiteDark,
        UiTheme::GraphiteLight,
        UiTheme::InkDark,
        UiTheme::InkLight,
        UiTheme::EmberDark,
        UiTheme::EmberLight,
        UiTheme::MossDark,
        UiTheme::MossLight,
    ] {
        let s = readable(surfaces(&palette(theme, true)));
        for (place, color, _) in under_text(&s) {
            if place != "selected row" {
                let chroma = Oklch::of(color).chroma;
                assert!(chroma < 0.02, "{theme:?}: {place} has {chroma:.3}");
            }
        }
        assert_eq!(s.text, palette(theme, true).text, "{theme:?}");
    }
}
