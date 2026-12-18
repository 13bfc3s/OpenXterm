//! Tests for `openxterm::controllers::theme_palette`.

use openxterm::collection_schemes::COLLECTION_SCHEMES;
use openxterm::controllers::theme_palette::{
    accent_from_ansi, chrome_contrast, contrast_ratio, derive_chrome, is_dark, mix, palette_for,
    perceived_luma, relative_luminance, terminal_contrast, weakest, ChromePalette, ContrastGrade,
};
use openxterm::ui_prefs::{CustomUiThemeConfig, UiTheme, UiThemeGroup};

fn xterm_ansi() -> [[u8; 3]; 16] {
    [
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
    ]
}

#[test]
fn mixing_interpolates_rather_than_offsetting() {
    // `channel + delta` underflows on pure black and overflows on pure white,
    // which silently inverts a ramp at exactly the schemes most likely to hit
    // it - a near-black background is the common case, not the edge case.
    assert_eq!(mix([0, 0, 0], [255, 255, 255], 0.0), [0, 0, 0]);
    assert_eq!(mix([0, 0, 0], [255, 255, 255], 1.0), [255, 255, 255]);
    assert_eq!(mix([0, 0, 0], [255, 255, 255], 0.5), [127, 127, 127]);
    // Both endpoints stay put under an over-range t rather than wrapping.
    assert_eq!(mix([255, 255, 255], [0, 0, 0], 2.0), [0, 0, 0]);
    assert_eq!(mix([0, 0, 0], [255, 255, 255], -1.0), [0, 0, 0]);
}

#[test]
fn the_surface_ramp_actually_separates() {
    // The reason the ramp is lifted from the background instead of read out of
    // the scheme's own greys: Gotham's background and bright black are six
    // levels apart, so borrowing those slots gives a chrome whose window, panel
    // and widgets are indistinguishable.
    for scheme in &COLLECTION_SCHEMES {
        let colors = scheme.rgb_colors();
        let palette = derive_chrome(colors.background, colors.foreground, &colors.ansi);
        let distance =
            |color: [u8; 3]| (perceived_luma(color) - perceived_luma(palette.background)).abs();
        assert!(
            distance(palette.panel) < distance(palette.striped),
            "{}: panel and striped do not separate",
            scheme.name
        );
        assert!(
            distance(palette.striped) < distance(palette.widget),
            "{}: striped and widget do not separate",
            scheme.name
        );
        assert!(
            distance(palette.widget) < distance(palette.widget_hover),
            "{}: widget and its hover do not separate",
            scheme.name
        );
        assert!(
            distance(palette.widget_hover) < distance(palette.outline),
            "{}: hover and outline do not separate",
            scheme.name
        );
    }
}

#[test]
fn a_derived_palette_keeps_its_schemes_own_colors() {
    // The window fill *is* the scheme's background and the text *is* its
    // foreground, so a derived chrome is recognisably the scheme rather than a
    // grey approximation of it.
    let ansi = xterm_ansi();
    let palette = derive_chrome([20, 10, 5], [240, 230, 210], &ansi);
    assert_eq!(palette.background, [20, 10, 5]);
    assert_eq!(palette.text, [240, 230, 210]);
    assert!(palette.dark);
}

#[test]
fn lightness_is_read_off_the_two_colors() {
    // Two of the nineteen bundled schemes are light, so a hand-recorded flag
    // would eventually disagree with the palette it described.
    assert!(is_dark([0, 0, 0], [255, 255, 255]));
    assert!(!is_dark([255, 255, 255], [0, 0, 0]));
    let light = derive_chrome([250, 248, 240], [40, 40, 40], &xterm_ansi());
    assert!(!light.dark);
}

#[test]
fn the_accent_is_the_most_chromatic_bright_slot() {
    // Chroma rather than saturation: saturation alone ranked a dark muddy red
    // above the vivid gold Trim Yer Beard is recognised by.
    // Trim Yer Beard's own two candidates, with the rest of the bright range
    // held neutral so the comparison is between exactly those.
    let mut ansi = [[0x40, 0x40, 0x40]; 16];
    ansi[9] = [0x8C, 0x4F, 0x4A]; // muddy red: 55% saturation
    ansi[11] = [0xBC, 0x9D, 0x66]; // the gold it is recognised by: 46%
    assert_eq!(accent_from_ansi(&ansi, [1, 2, 3]), [0xBC, 0x9D, 0x66]);

    // Slot 15 is bright white - a text color, never an accent - so it is
    // skipped even when it is the most chromatic thing in the range.
    let mut only_white = [[0x40, 0x40, 0x40]; 16];
    only_white[15] = [0xFF, 0x00, 0x00];
    assert_eq!(accent_from_ansi(&only_white, [1, 2, 3]), [0x40, 0x40, 0x40]);

    // An all-grey bright range has no accent in it, so the fallback is used
    // rather than a grey being promoted to the scheme's signature color.
    let flat = [[0x40, 0x40, 0x40]; 16];
    assert_eq!(accent_from_ansi(&flat, [1, 2, 3]), [0x40, 0x40, 0x40]);
}

#[test]
fn a_pressed_widget_follows_an_overridden_accent() {
    // The pressed fill is derived from the accent everywhere else, so leaving it
    // behind would make an overridden accent read as a bug: links and selection
    // change color and the button you just pressed does not.
    let palette = derive_chrome([10, 10, 10], [230, 230, 230], &xterm_ansi());
    let recolored = palette.with_accent([255, 0, 128]);
    assert_eq!(recolored.accent, [255, 0, 128]);
    assert_ne!(recolored.widget_active, palette.widget_active);
    // Everything not derived from the accent is untouched.
    assert_eq!(recolored.background, palette.background);
    assert_eq!(recolored.widget, palette.widget);
    assert_eq!(recolored.text, palette.text);
}

#[test]
fn wcag_luminance_is_not_the_brightness_estimate() {
    // Rec. 601 luma is a gamma-encoded brightness estimate and is right for
    // "black or white text here". A contrast *ratio* is only defined against
    // linearized luminance, and using luma instead reports mid-tones as far
    // more contrasty than they are.
    assert!((relative_luminance([255, 255, 255]) - 1.0).abs() < 0.001);
    assert!(relative_luminance([0, 0, 0]).abs() < 0.001);
    // Mid grey: luma says halfway, luminance says a fifth of the way.
    let mid = [128, 128, 128];
    assert!((perceived_luma(mid) / 255.0 - 0.5).abs() < 0.01);
    assert!(relative_luminance(mid) < 0.25);
}

#[test]
fn contrast_ratio_spans_one_to_twenty_one() {
    assert!((contrast_ratio([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
    assert!((contrast_ratio([120, 30, 200], [120, 30, 200]) - 1.0).abs() < 0.001);
    // Symmetric, so a readout cannot depend on which color was named first.
    assert_eq!(
        contrast_ratio([10, 20, 30], [200, 210, 220]),
        contrast_ratio([200, 210, 220], [10, 20, 30])
    );
}

#[test]
fn the_grades_sit_on_the_wcag_thresholds() {
    assert_eq!(ContrastGrade::from_ratio(2.99), ContrastGrade::Fail);
    assert_eq!(ContrastGrade::from_ratio(3.0), ContrastGrade::AaLarge);
    assert_eq!(ContrastGrade::from_ratio(4.49), ContrastGrade::AaLarge);
    assert_eq!(ContrastGrade::from_ratio(4.5), ContrastGrade::Aa);
    assert_eq!(ContrastGrade::from_ratio(6.99), ContrastGrade::Aa);
    assert_eq!(ContrastGrade::from_ratio(7.0), ContrastGrade::Aaa);
    // Terminal text is small text, so "large text only" is a warning here.
    assert!(!ContrastGrade::AaLarge.passes_body_text());
    assert!(ContrastGrade::Aa.passes_body_text());
    for grade in [
        ContrastGrade::Fail,
        ContrastGrade::AaLarge,
        ContrastGrade::Aa,
        ContrastGrade::Aaa,
    ] {
        assert!(!grade.label().is_empty(), "{grade:?} label");
        assert!(grade.advice().len() > 20, "{grade:?} advice is too thin");
    }
    // Ordered worst to best, so `weakest` and any future comparison agree with
    // the reading a person would take.
    assert!(ContrastGrade::Fail < ContrastGrade::AaLarge);
    assert!(ContrastGrade::Aa < ContrastGrade::Aaa);
}

#[test]
fn the_weakest_reading_is_the_one_reported() {
    let palette = palette_for(UiTheme::OpenXtermDark).expect("a house palette");
    let readings = chrome_contrast(&palette);
    let worst = weakest(&readings).expect("three readings");
    for reading in &readings {
        assert!(reading.ratio >= worst.ratio);
    }
    // A tie keeps the earlier surface, so the summary names the same one every
    // time rather than reordering under a rounding change.
    let flat = ChromePalette {
        panel: palette.background,
        widget: palette.background,
        ..palette
    };
    assert_eq!(weakest(&chrome_contrast(&flat)).unwrap().surface, "Window");
}

#[test]
fn no_built_in_palette_is_illegible() {
    // Not an AA assertion: `Mostly Bright` reaches 4.46:1 on the window and
    // 3.79:1 on widgets, which misses AA by a hair. It is an imported scheme
    // and stays faithful to what its author published - the readout in Settings
    // is how a user finds that out, and this test is the floor below which a
    // scheme would be unusable rather than merely thin.
    for theme in UiTheme::ALL {
        let Some(palette) = palette_for(theme) else {
            continue;
        };
        let worst = weakest(&chrome_contrast(&palette)).expect("three readings");
        assert!(
            worst.grade > ContrastGrade::Fail,
            "{}: {} is only {:.2}:1",
            theme.label(),
            worst.surface,
            worst.ratio
        );
    }
}

#[test]
fn high_contrast_is_actually_maximal() {
    // The theme exists for low-vision use, so its window and panels are the one
    // place a 21:1 assertion belongs.
    let palette = palette_for(UiTheme::HighContrast).expect("a house palette");
    let readings = chrome_contrast(&palette);
    assert_eq!(readings[0].grade, ContrastGrade::Aaa);
    assert!((readings[0].ratio - 21.0).abs() < 0.01);
    assert!((readings[1].ratio - 21.0).abs() < 0.01);
}

#[test]
fn only_the_toolkits_own_three_have_no_palette() {
    // Every other theme's colors have to be answerable without a frame, because
    // that is what lets the picker preview them.
    for theme in UiTheme::ALL {
        let expected_none = theme.group() == UiThemeGroup::Stock;
        assert_eq!(
            palette_for(theme).is_none(),
            expected_none,
            "{}",
            theme.label()
        );
    }
    assert_eq!(
        UiTheme::ALL
            .iter()
            .filter(|theme| palette_for(**theme).is_none())
            .count(),
        3
    );
}

#[test]
fn a_collection_theme_is_derived_from_its_published_scheme() {
    for theme in UiTheme::in_group(UiThemeGroup::Collection) {
        let scheme = COLLECTION_SCHEMES
            .iter()
            .find(|scheme| scheme.name == theme.label())
            .unwrap_or_else(|| panic!("{} has no published scheme", theme.label()));
        let colors = scheme.rgb_colors();
        let palette = palette_for(theme).expect("a collection palette");
        assert_eq!(palette.background, colors.background, "{}", scheme.name);
        assert_eq!(palette.text, colors.foreground, "{}", scheme.name);
        assert_eq!(palette.dark, scheme.is_dark(), "{}", scheme.name);
        // Not transcribed: the whole palette must equal what the derivation
        // produces, so a scheme cannot drift from its published values.
        assert_eq!(
            palette,
            derive_chrome(colors.background, colors.foreground, &colors.ansi),
            "{}",
            scheme.name
        );
    }
}

#[test]
fn a_palette_round_trips_through_the_saved_scheme_type() {
    let palette = palette_for(UiTheme::Espresso).expect("a house palette");
    let config = palette.to_config("Mine".to_string());
    assert_eq!(config.name, "Mine");
    assert_eq!(ChromePalette::from_config(&config), palette);
    // And the other direction, from a scheme the user built by hand.
    let hand_built = CustomUiThemeConfig {
        name: "Hand built".to_string(),
        ..CustomUiThemeConfig::default()
    };
    assert_eq!(
        ChromePalette::from_config(&hand_built).to_config("Hand built".to_string()),
        hand_built
    );
}

#[test]
fn the_preview_strip_says_what_a_scheme_looks_like() {
    let palette = palette_for(UiTheme::Nord).expect("a ported palette");
    let swatches = palette.swatches();
    // Surfaces first, then what the scheme is *about*: its accent and its text.
    assert_eq!(swatches[0], palette.background);
    assert_eq!(swatches[3], palette.accent);
    assert_eq!(swatches[4], palette.text);
    // Two schemes that differ meaningfully must preview differently.
    let other = palette_for(UiTheme::GruvboxLight).expect("a ported palette");
    assert_ne!(swatches, other.swatches());
}

#[test]
fn a_terminal_scheme_reports_its_text_and_its_lost_slots() {
    let ansi = xterm_ansi();
    let report = terminal_contrast([16, 16, 16], [220, 220, 220], &ansi);
    assert!(report.text_grade.passes_body_text());
    // Slot 0 is "black" on a near-black background. Ordinary, not an error -
    // which is why these are reported rather than refused.
    assert!(report.illegible_ansi.contains(&0));
    assert!(!report.illegible_ansi.contains(&15));
    // Reported in slot order, so the summary reads the same every time.
    let mut sorted = report.illegible_ansi.clone();
    sorted.sort_unstable();
    assert_eq!(report.illegible_ansi, sorted);
    let summary = report.summary();
    assert!(summary.contains(":1"), "{summary}");
    assert!(summary.contains("ANSI 0"), "{summary}");

    // A scheme whose foreground is nearly its background is the failure the
    // readout exists to catch before it is selected.
    let bad = terminal_contrast([30, 30, 30], [45, 45, 45], &ansi);
    assert_eq!(bad.text_grade, ContrastGrade::Fail);
    assert!(!bad.text_grade.passes_body_text());
}

#[test]
fn ensure_contrast_leaves_a_readable_color_alone() {
    use openxterm::controllers::theme_palette::ensure_contrast;
    assert_eq!(
        ensure_contrast([229, 229, 229], [24, 26, 27], 4.5),
        [229, 229, 229]
    );
}

#[test]
fn ensure_contrast_moves_the_least_way_to_the_threshold() {
    use openxterm::controllers::theme_palette::{contrast_ratio, ensure_contrast};
    // Mid grey on a dark panel goes lighter, on a light one darker.
    let on_dark = ensure_contrast([110, 110, 110], [30, 30, 30], 4.5);
    assert!(contrast_ratio(on_dark, [30, 30, 30]) >= 4.5);
    assert!(on_dark[0] > 110);
    let on_light = ensure_contrast([150, 150, 150], [250, 250, 250], 4.5);
    assert!(contrast_ratio(on_light, [250, 250, 250]) >= 4.5);
    assert!(on_light[0] < 150);
    // Barely: a little short ends a little past, not at white.
    let near = ensure_contrast([140, 140, 140], [30, 30, 30], 4.5);
    assert!(near[0] < 200, "{near:?}");
}

#[test]
fn readable_chrome_fixes_text_never_surfaces() {
    use openxterm::controllers::theme_palette::{
        contrast_ratio, readable_chrome, weak_text, ChromeReading,
    };
    let dim = ChromeReading {
        window: [40, 40, 40],
        panel: [45, 45, 45],
        field: [20, 20, 20],
        text: [120, 120, 120],
        button_text: [120, 120, 120],
        button_fill: [70, 70, 70],
        selection_text: [60, 60, 60],
        selection_fill: [80, 120, 200],
        link: [60, 90, 160],
        error: [150, 40, 40],
        warning: [140, 110, 20],
        fade: [45, 45, 45],
    };
    let fixed = readable_chrome(dim);
    assert_eq!(
        (fixed.window, fixed.panel, fixed.field, fixed.button_fill),
        (dim.window, dim.panel, dim.field, dim.button_fill)
    );
    for surface in [fixed.window, fixed.panel, fixed.field] {
        assert!(contrast_ratio(fixed.text, surface) >= 4.5);
    }
    assert!(contrast_ratio(fixed.button_text, fixed.button_fill) >= 4.5);
    assert!(contrast_ratio(fixed.button_text, fixed.field) >= 4.5);
    assert!(contrast_ratio(weak_text(fixed.text, fixed.fade), fixed.panel) >= 4.5);
    assert!(contrast_ratio(fixed.selection_text, fixed.selection_fill) >= 4.5);
    assert!(contrast_ratio(fixed.selection_text, fixed.panel) >= 3.0);
    for color in [fixed.link, fixed.error, fixed.warning] {
        assert!(contrast_ratio(color, fixed.panel) >= 4.5);
    }
}

#[test]
fn a_translucent_fill_is_read_as_it_shows_over_the_panel() {
    use openxterm::controllers::theme_palette::over;
    // 45% orange, premultiplied, over cream.
    assert_eq!(over([81, 53, 9, 115], [235, 219, 178]), [210, 173, 107]);
    assert_eq!(over([10, 20, 30, 255], [200, 200, 200]), [10, 20, 30]);
    assert_eq!(over([0, 0, 0, 0], [200, 100, 50]), [200, 100, 50]);
}

/// A mid-tone accent cannot be both a 3:1 ring on the panels and 4.5:1 text
/// on its own fill; selected text then takes the theme's text color.
#[test]
fn a_mid_tone_accent_hands_selected_text_to_the_text_color() {
    use openxterm::controllers::theme_palette::{contrast_ratio, readable_chrome, ChromeReading};
    let gruvbox_light = ChromeReading {
        window: [251, 241, 199],
        panel: [235, 219, 178],
        field: [251, 241, 199],
        text: [60, 56, 54],
        button_text: [60, 56, 54],
        button_fill: [213, 196, 161],
        selection_text: [181, 118, 20],
        selection_fill: [210, 173, 107],
        link: [181, 118, 20],
        error: [157, 0, 6],
        warning: [181, 118, 20],
        fade: [235, 219, 178],
    };
    let fixed = readable_chrome(gruvbox_light);
    assert_eq!(fixed.selection_text, [60, 56, 54]);
    assert!(contrast_ratio(fixed.selection_text, fixed.selection_fill) >= 4.5);
}
