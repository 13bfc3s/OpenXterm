//! The terminal schemes that match a window scheme.

use eframe::egui::Color32;
use openxterm::controllers::look;
use openxterm::controllers::theme_palette::{contrast_ratio, Rgb};
use openxterm::term_render::{available_themes, builtin_themes, theme_by_name, TermTheme};
use openxterm::ui_prefs::{UiTheme, UiThemeGroup};
use openxterm::window_schemes::WINDOW_SCHEMES;

fn rgb(color: Color32) -> Rgb {
    [color.r(), color.g(), color.b()]
}

/// The four OpenXterm draws in a dark and a light version.
fn families() -> Vec<&'static str> {
    WINDOW_SCHEMES
        .iter()
        .map(|scheme| scheme.name)
        .filter(|name| {
            ["Graphite", "Ink", "Ember", "Moss"]
                .iter()
                .any(|family| name.starts_with(family))
        })
        .collect()
}

#[test]
fn every_named_window_scheme_has_a_terminal_scheme_of_that_name() {
    let terminal = builtin_themes();
    for theme in UiTheme::ALL {
        if theme.group() == UiThemeGroup::Stock {
            continue;
        }
        let found: Vec<_> = terminal
            .iter()
            .filter(|scheme| scheme.name == theme.label())
            .collect();
        assert_eq!(found.len(), 1, "{}", theme.label());
    }
}

#[test]
fn a_matching_scheme_is_as_dark_as_its_window_and_listed_beside_it() {
    for scheme in &WINDOW_SCHEMES {
        let theme = UiTheme::ALL
            .into_iter()
            .find(|theme| theme.label() == scheme.name)
            .unwrap_or_else(|| panic!("no window scheme is called {}", scheme.name));
        assert_eq!(theme.group(), scheme.group, "{}", scheme.name);
        let palette = look::palette(theme, true);
        // One picture: the terminal is the window's own page.
        assert_eq!(
            rgb(scheme.term_theme().background),
            palette.panel,
            "{}",
            scheme.name
        );
    }
}

#[test]
fn no_two_built_in_schemes_share_a_name() {
    let mut names: Vec<_> = builtin_themes()
        .iter()
        .map(|theme| theme.name.to_lowercase())
        .collect();
    let count = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), count);
}

/// What the module promises for OpenXterm's own eight.
#[test]
fn no_color_is_lost_in_openxterms_own_schemes() {
    let families = families();
    assert_eq!(families.len(), 8);
    for name in families {
        let scheme = theme_by_name(name, &[]);
        let below = rgb(scheme.background);
        assert!(
            contrast_ratio(rgb(scheme.foreground), below) >= 12.0,
            "{name}"
        );
        for (slot, color) in scheme.ansi.iter().enumerate().skip(1) {
            let needed = if slot == 8 { 3.5 } else { 4.5 };
            let measured = contrast_ratio(rgb(*color), below);
            assert!(
                measured >= needed,
                "{name}: slot {slot} is {measured:.2}:1, under {needed}:1"
            );
        }
        // Programs draw their bars in black on green and cyan.
        for slot in [2, 6] {
            let measured = contrast_ratio(rgb(scheme.ansi[0]), rgb(scheme.ansi[slot]));
            assert!(measured >= 3.0, "{name}: black on {slot} {measured:.2}:1");
        }
    }
}

#[test]
fn high_contrast_means_it_in_the_terminal_too() {
    let scheme = theme_by_name("High Contrast", &[]);
    for (slot, color) in scheme.ansi.iter().enumerate().skip(1) {
        let measured = contrast_ratio(rgb(*color), rgb(scheme.background));
        assert!(measured >= 7.0, "slot {slot} is {measured:.2}:1");
    }
}

/// A release can add a built-in called what someone's own scheme already is.
#[test]
fn a_scheme_the_user_made_wins_over_a_built_in_of_its_name() {
    let own = TermTheme {
        background: Color32::from_rgb(1, 2, 3),
        ..theme_by_name("Nord", &[])
    };
    let custom = [own.clone()];
    assert_eq!(theme_by_name("Nord", &custom), own);
    let named: Vec<_> = available_themes(&custom)
        .into_iter()
        .filter(|theme| theme.name == "Nord")
        .collect();
    assert_eq!(named, [own]);
    assert_eq!(available_themes(&custom).len(), builtin_themes().len());
}
