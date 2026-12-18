//! Every built-in theme held to WCAG AA. See docs/design/accessibility.md.

use eframe::egui::{Color32, Visuals};
use openxterm::controllers::theme_palette::{contrast_ratio, over};
use openxterm::native_window::visuals_for;
use openxterm::ui_prefs::UiTheme;

fn rgb(color: Color32) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

fn ratio(a: Color32, b: Color32) -> f32 {
    contrast_ratio(rgb(a), rgb(b))
}

/// The pairs a chrome theme is read through, each with its threshold.
fn chrome_checks(v: &Visuals) -> Vec<(&'static str, f32, f32)> {
    let text = v.text_color();
    vec![
        ("text on window", ratio(text, v.window_fill), 4.5),
        ("text on panel", ratio(text, v.panel_fill), 4.5),
        ("text on field", ratio(text, v.extreme_bg_color), 4.5),
        (
            "button text",
            ratio(
                v.widgets.inactive.fg_stroke.color,
                v.widgets.inactive.weak_bg_fill,
            ),
            4.5,
        ),
        (
            "field text",
            ratio(v.widgets.inactive.fg_stroke.color, v.extreme_bg_color),
            4.5,
        ),
        (
            "weak text on panel",
            ratio(v.weak_text_color(), v.panel_fill),
            4.5,
        ),
        (
            "selected text",
            contrast_ratio(
                rgb(v.selection.stroke.color),
                over(v.selection.bg_fill.to_array(), rgb(v.panel_fill)),
            ),
            4.5,
        ),
        ("link on panel", ratio(v.hyperlink_color, v.panel_fill), 4.5),
        ("error on panel", ratio(v.error_fg_color, v.panel_fill), 4.5),
        (
            "warning on panel",
            ratio(v.warn_fg_color, v.panel_fill),
            4.5,
        ),
        (
            "focus ring on panel",
            ratio(v.selection.stroke.color, v.panel_fill),
            3.0,
        ),
    ]
}

#[test]
fn every_built_in_chrome_theme_meets_aa() {
    let mut failures = Vec::new();
    for theme in UiTheme::ALL {
        for system_dark in [true, false] {
            let visuals = visuals_for(theme, system_dark);
            for (what, measured, needed) in chrome_checks(&visuals) {
                if measured < needed {
                    failures.push(format!(
                        "{theme:?} (system dark {system_dark}): {what} {measured:.2}:1 < {needed}:1"
                    ));
                }
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_built_in_terminal_theme_meets_aa_for_its_text() {
    let mut failures = Vec::new();
    for theme in openxterm::term_render::builtin_themes() {
        let measured = ratio(theme.foreground, theme.background);
        if measured < 4.5 {
            failures.push(format!("{}: text {measured:.2}:1", theme.name));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
