//! Lightness, strength and hue of a color, and moving one without the others.
//!
//! In OKLCH equal steps of lightness look equal and a hue stays the same hue
//! while it gets lighter, neither of which is true of red, green and blue.
//! [`super::theme_palette::ensure_contrast`] blends a color toward white to
//! make it readable, which washes it out: Nord's frost blue became nearly
//! white. [`with_contrast`] moves the lightness and keeps the color.

use super::theme_palette::{contrast_ratio, Rgb};

/// A color as OKLCH.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    /// 0 is black, 1 is white.
    pub lightness: f32,
    /// How strong the color is. Grey is 0; the strongest screen colors are
    /// near 0.3.
    pub chroma: f32,
    /// In radians.
    pub hue: f32,
}

impl Oklch {
    pub fn of(color: Rgb) -> Self {
        let [r, g, b] = color.map(|channel| {
            let c = f32::from(channel) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Self {
            lightness,
            chroma: a.hypot(b),
            hue: b.atan2(a),
        }
    }

    /// The nearest color a screen can show: as strong as asked for, or as
    /// strong as that lightness allows.
    pub fn to_rgb(self) -> Rgb {
        let lightness = self.lightness.clamp(0.0, 1.0);
        let (mut low, mut high) = (0.0_f32, self.chroma.max(0.0));
        if !shows(linear(lightness, high, self.hue)) {
            for _ in 0..16 {
                let middle = (low + high) / 2.0;
                if shows(linear(lightness, middle, self.hue)) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            high = low;
        }
        linear(lightness, high, self.hue).map(|c| {
            let c = c.clamp(0.0, 1.0);
            let encoded = if c <= 0.003_130_8 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        })
    }
}

/// Linear red, green and blue, which fall outside 0 to 1 for a color no screen
/// can show.
fn linear(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

fn shows(color: [f32; 3]) -> bool {
    color.iter().all(|c| (-0.000_5..=1.000_5).contains(c))
}

/// `color` made lighter or darker, whichever takes less, until it has `min`
/// contrast on `background`; unchanged when it already has. Its hue stays, and
/// its strength as far as a screen can show it. When neither direction gets
/// there, black or white, whichever reads better.
pub fn with_contrast(color: Rgb, background: Rgb, min: f32) -> Rgb {
    if contrast_ratio(color, background) >= min {
        return color;
    }
    const STEP: f32 = 0.004;
    let from = Oklch::of(color);
    let at = |lightness: f32| Oklch { lightness, ..from }.to_rgb();
    for step in 1..=(1.0 / STEP) as usize {
        let by = step as f32 * STEP;
        for lightness in [from.lightness + by, from.lightness - by] {
            if (0.0..=1.0).contains(&lightness) {
                let moved = at(lightness);
                if contrast_ratio(moved, background) >= min {
                    return moved;
                }
            }
        }
    }
    let (white, black) = ([255, 255, 255], [0, 0, 0]);
    if contrast_ratio(white, background) >= contrast_ratio(black, background) {
        white
    } else {
        black
    }
}

/// `surface` a step nearer its text, with a little of `color` in it: what lies
/// under a selected row. The step is the same for every color, so a yellow
/// scheme's selection is as quiet as a blue one's.
pub fn tinted(surface: Rgb, color: Rgb, step: f32, share: f32, strongest: f32) -> Rgb {
    let below = Oklch::of(surface);
    let tint = Oklch::of(color);
    Oklch {
        lightness: below.lightness + step,
        chroma: (tint.chroma * share).min(strongest),
        hue: tint.hue,
    }
    .to_rgb()
}
