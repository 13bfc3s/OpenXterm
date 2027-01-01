//! Moving a color's lightness without losing the color.

use openxterm::controllers::oklch::{tinted, with_contrast, Oklch};
use openxterm::controllers::theme_palette::{contrast_ratio, ensure_contrast, Rgb};

const NORD_FROST: Rgb = [136, 192, 208];

/// How far two hues are apart, in degrees.
fn hue_apart(a: Rgb, b: Rgb) -> f32 {
    let turn = std::f32::consts::TAU;
    let apart = (Oklch::of(a).hue - Oklch::of(b).hue).rem_euclid(turn);
    apart.min(turn - apart).to_degrees()
}

#[test]
fn a_color_survives_the_trip_there_and_back() {
    for color in [
        [0, 0, 0],
        [255, 255, 255],
        [20, 20, 21],
        NORD_FROST,
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [250, 189, 47],
    ] {
        let back = Oklch::of(color).to_rgb();
        for channel in 0..3 {
            assert!(
                back[channel].abs_diff(color[channel]) <= 1,
                "{color:?} came back as {back:?}"
            );
        }
    }
}

#[test]
fn lightness_runs_from_black_to_white_and_grey_has_no_chroma() {
    assert!(Oklch::of([0, 0, 0]).lightness < 0.001);
    assert!((Oklch::of([255, 255, 255]).lightness - 1.0).abs() < 0.001);
    assert!(Oklch::of([128, 128, 128]).chroma < 0.001);
    assert!(Oklch::of([255, 0, 0]).chroma > 0.2);
}

/// A color too strong for a screen at its lightness gets weaker, not another
/// hue, which is what cutting its channels off at 255 would make it.
#[test]
fn a_color_no_screen_can_show_keeps_its_hue() {
    let blue = Oklch::of([38, 139, 210]);
    let shown = Oklch {
        lightness: 0.9,
        chroma: 0.3,
        ..blue
    }
    .to_rgb();
    assert!(hue_apart(shown, [38, 139, 210]) < 3.0, "{shown:?}");
    assert!((Oklch::of(shown).lightness - 0.9).abs() < 0.01);
}

#[test]
fn a_readable_color_is_left_alone() {
    assert_eq!(with_contrast(NORD_FROST, [46, 52, 64], 4.5), NORD_FROST);
}

#[test]
fn a_color_becomes_readable_and_stays_the_color_it_was() {
    for (color, below) in [
        ([38, 139, 210], [0, 43, 54]),
        ([38, 139, 210], [253, 246, 227]),
        ([181, 118, 20], [251, 241, 199]),
        ([94, 129, 172], [59, 66, 82]),
    ] {
        let moved = with_contrast(color, below, 4.5);
        assert!(contrast_ratio(moved, below) >= 4.5, "{color:?}");
        assert!(hue_apart(moved, color) < 4.0, "{color:?} became {moved:?}");
        // Blending toward white or black, which is what this replaced, gives
        // up more of the color.
        let blended = ensure_contrast(color, below, 4.5);
        assert!(
            Oklch::of(moved).chroma >= Oklch::of(blended).chroma,
            "{color:?}: {moved:?} is no stronger than {blended:?}"
        );
    }
}

/// On a mid grey not every contrast can be had. The better end is the answer.
#[test]
fn the_impossible_gives_the_better_of_black_and_white() {
    assert_eq!(with_contrast([120, 120, 120], [90, 90, 90], 15.0), [255; 3]);
    assert_eq!(
        with_contrast([120, 120, 120], [170, 170, 170], 15.0),
        [0; 3]
    );
}

#[test]
fn a_tint_is_the_same_step_whatever_the_color() {
    let page = [20, 20, 21];
    let step = |color: Rgb| {
        Oklch::of(tinted(page, color, 0.13, 0.3, 0.045)).lightness - Oklch::of(page).lightness
    };
    for color in [[255, 255, 0], [100, 178, 250], [189, 147, 249]] {
        assert!((step(color) - 0.13).abs() < 0.01, "{color:?}");
    }
    // A grey accent leaves no color in it.
    assert!(Oklch::of(tinted(page, [196, 196, 196], 0.13, 0.3, 0.045)).chroma < 0.004);
}
