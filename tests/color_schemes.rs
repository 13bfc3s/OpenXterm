//! What every color scheme OpenXterm comes with has to meet.

use eframe::egui::Color32;
use openxterm::color_schemes::{formerly, scheme_of, successor, ColorScheme, COLOR_SCHEMES};
use openxterm::controllers::look;
use openxterm::controllers::oklch::Oklch;
use openxterm::controllers::theme_palette::{contrast_ratio, is_dark, Rgb};
use openxterm::term_render::{available_themes, builtin_themes, theme_by_name, TermTheme};
use openxterm::ui_prefs::{UiTheme, UiThemeGroup};

/// How far apart two colors look, in OKLab. About 0.02 can just be seen.
fn apart(a: Rgb, b: Rgb) -> f32 {
    let at = |color: Rgb| {
        let Oklch {
            lightness,
            chroma,
            hue,
        } = Oklch::of(color);
        [lightness, chroma * hue.cos(), chroma * hue.sin()]
    };
    let (a, b) = (at(a), at(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn dark(scheme: &ColorScheme) -> bool {
    is_dark(scheme.page, scheme.text)
}

fn pairs() -> impl Iterator<Item = (&'static ColorScheme, &'static ColorScheme)> {
    COLOR_SCHEMES.iter().enumerate().flat_map(|(i, one)| {
        COLOR_SCHEMES[i + 1..]
            .iter()
            .map(move |other| (one, other))
            .filter(|(one, other)| dark(one) == dark(other))
    })
}

/// There used to be 33 window schemes and 22 for the terminal, and many of
/// them could not be told apart. A new one has to earn its place. The page
/// counts for more than the accent: it is most of what is on the screen.
#[test]
fn no_two_schemes_look_alike() {
    for (one, other) in pairs() {
        let page = apart(one.page, other.page);
        let accent = apart(one.accent, other.accent);
        assert!(
            3.0 * page + accent >= 0.13,
            "{} and {} look alike: page {page:.3}, accent {accent:.3}",
            one.name(),
            other.name()
        );
        assert!(
            page >= 0.01,
            "{} and {} have the same page",
            one.name(),
            other.name()
        );
    }
}

/// Each family's accent is its own, in dark and in light.
#[test]
fn no_two_families_share_an_accent() {
    for (one, other) in pairs() {
        let family = |scheme: &ColorScheme| scheme.theme.group() != UiThemeGroup::Standard;
        if family(one) && family(other) {
            let accent = apart(one.accent, other.accent);
            assert!(
                accent >= 0.06,
                "{} and {}: {accent:.3}",
                one.name(),
                other.name()
            );
        }
    }
}

#[test]
fn every_window_scheme_has_a_terminal_scheme_of_its_name() {
    let terminal = builtin_themes();
    for theme in UiTheme::ALL {
        let found = terminal.iter().filter(|t| t.name == theme.label()).count();
        assert_eq!(found, usize::from(theme != UiTheme::System), "{theme:?}");
    }
    assert_eq!(terminal.len(), COLOR_SCHEMES.len());
    assert_eq!(terminal[0].name, "Dark");
}

#[test]
fn a_family_comes_in_dark_and_in_light() {
    for theme in UiTheme::in_group(UiThemeGroup::Dark) {
        let family = theme.label().strip_suffix(" Dark").expect("a dark name");
        let light = format!("{family} Light");
        assert!(
            UiTheme::in_group(UiThemeGroup::Light).any(|theme| theme.label() == light),
            "no {light}"
        );
    }
    assert_eq!(
        UiTheme::in_group(UiThemeGroup::Dark).count(),
        UiTheme::in_group(UiThemeGroup::Light).count()
    );
}

/// One picture: a terminal stands on the window's own page.
#[test]
fn the_window_and_the_terminal_of_a_scheme_share_a_page() {
    for scheme in &COLOR_SCHEMES {
        let name = scheme.name();
        assert_eq!(dark(scheme), scheme.theme.is_dark(), "{name}");
        assert_eq!(
            look::palette(scheme.theme, true).panel,
            scheme.page,
            "{name}"
        );
        assert_eq!(scheme_of(scheme.theme).map(ColorScheme::name), Some(name));
    }
    assert!(scheme_of(UiTheme::System).is_none());
}

/// What the module promises: no slot a program prints text in is lost.
#[test]
fn every_color_can_be_read_on_its_page() {
    for scheme in &COLOR_SCHEMES {
        let name = scheme.name();
        let strong = matches!(
            scheme.theme,
            UiTheme::HighContrast | UiTheme::HighContrastLight
        );
        assert!(contrast_ratio(scheme.text, scheme.page) >= 11.0, "{name}");
        for (slot, color) in scheme.ansi.iter().enumerate().skip(1) {
            let needed = match slot {
                _ if strong => 7.0,
                // The grey of comments is meant to be quieter.
                8 => 3.5,
                _ => 4.5,
            };
            let measured = contrast_ratio(*color, scheme.page);
            assert!(
                measured >= needed,
                "{name}: slot {slot} is {measured:.2}:1, under {needed}:1"
            );
        }
        // Programs draw their bars in black on green and on cyan.
        for slot in [2, 6] {
            let measured = contrast_ratio(scheme.ansi[0], scheme.ansi[slot]);
            assert!(measured >= 2.7, "{name}: black on {slot} {measured:.2}:1");
        }
    }
}

/// Red has to look red. The hues lean toward a scheme's accent, and a lean too
/// far would make an error look like a warning.
#[test]
fn the_six_colors_stay_the_colors_they_are_called() {
    let named = [
        (1, 25.0),
        (2, 147.0),
        (3, 85.0),
        (4, 252.0),
        (5, 332.0),
        (6, 203.0),
    ];
    for scheme in &COLOR_SCHEMES {
        for (slot, hue) in named {
            for slot in [slot, slot + 8] {
                let measured = Oklch::of(scheme.ansi[slot]).hue.to_degrees();
                let off = (measured - hue + 540.0).rem_euclid(360.0) - 180.0;
                assert!(
                    off.abs() <= 22.0,
                    "{}: slot {slot} is off by {off:.0} degrees",
                    scheme.name()
                );
            }
        }
    }
}

/// Every name there has been, from the windows' side and the terminals'.
#[test]
fn a_scheme_that_is_gone_gives_the_one_that_took_its_place() {
    for (stored, label, now) in [
        ("OpenXtermDark", "OpenXterm Dark", UiTheme::Dark),
        ("OneDark", "One Dark", UiTheme::SlateDark),
        ("Nord", "Nord", UiTheme::SlateDark),
        ("Dracula", "Dracula", UiTheme::PlumDark),
        ("GruvboxDark", "Gruvbox Dark", UiTheme::BrassDark),
        ("SolarizedLight", "Solarized Light", UiTheme::BrassLight),
        ("VisiboneAlt2", "Visibone Alt. 2", UiTheme::SlateDark),
        ("Monokai", "Monokai", UiTheme::RoseDark),
    ] {
        assert_eq!(UiTheme::from_stored_name(stored), now);
        assert_eq!(theme_by_name(label, &[]).name, now.label());
        assert!(formerly(now).any(|name| name == label), "{label}");
    }
    // A name in use is never on the list of those that are gone: it would be
    // shown as a former name of something else.
    for theme in UiTheme::ALL {
        assert_eq!(successor(theme.stored_name()), None, "{theme:?}");
        assert_eq!(successor(theme.label()), None, "{theme:?}");
        // And nobody is sent from dark to light by an update.
        for name in formerly(theme) {
            assert_eq!(successor(name), Some(theme), "{name}");
        }
    }
    assert_eq!(UiTheme::ALL.into_iter().flat_map(formerly).count(), 30);
}

/// "High Contrast" was the name on screen until a light one came beside it.
#[test]
fn high_contrast_still_finds_the_dark_one() {
    assert_eq!(
        UiTheme::from_stored_name("HighContrast"),
        UiTheme::HighContrast
    );
    assert_eq!(UiTheme::HighContrast.label(), "High Contrast Dark");
}

/// A release can add a built-in called what someone's own scheme already is,
/// and take one away that someone made a copy of under the same name.
#[test]
fn a_scheme_the_user_made_wins_over_a_built_in_of_its_name() {
    for name in ["Slate Dark", "Nord"] {
        let own = TermTheme {
            name: name.into(),
            background: Color32::from_rgb(1, 2, 3),
            ..theme_by_name("Dark", &[])
        };
        let custom = [own.clone()];
        assert_eq!(theme_by_name(name, &custom), own);
        let named: Vec<_> = available_themes(&custom)
            .into_iter()
            .filter(|theme| theme.name == name)
            .collect();
        assert_eq!(named, [own]);
    }
}
