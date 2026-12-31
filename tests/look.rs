//! The modern look's rules, and which look the settings ask for.

use openxterm::controllers::look::{
    chosen_surfaces, readable, session_mark, session_tint, stock_palette, surfaces, text_on, Look,
    Surfaces,
};
use openxterm::controllers::theme_palette::{contrast_ratio, palette_for, ChromePalette, Rgb};
use openxterm::ui_prefs::{UiPrefs, UiTheme};

/// Every built-in scheme as the modern look starts from it.
fn palettes() -> Vec<(String, ChromePalette)> {
    let mut all: Vec<_> = UiTheme::ALL
        .iter()
        .filter_map(|theme| Some((format!("{theme:?}"), palette_for(*theme)?)))
        .collect();
    all.push(("stock dark".into(), stock_palette(true)));
    all.push(("stock light".into(), stock_palette(false)));
    all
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
                    format!("accent on {place}"),
                    contrast_ratio(s.accent, below),
                    4.5,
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
