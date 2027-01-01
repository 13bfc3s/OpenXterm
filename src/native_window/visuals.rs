//! Theme resolution: palettes to egui visuals.

use super::*;

pub fn ui_theme_dark_mode(
    preference: crate::ui_prefs::UiTheme,
    system_theme: Option<eframe::egui::Theme>,
) -> bool {
    match preference {
        crate::ui_prefs::UiTheme::System => {
            system_theme.unwrap_or(eframe::egui::Theme::Dark) == eframe::egui::Theme::Dark
        }
        other => other.is_dark(),
    }
}

/// The sizes the interface's rows, toolbar and panels are laid out for. egui's
/// own defaults are half a point larger, and are its to change.
pub(super) fn set_text_sizes(ctx: &eframe::egui::Context) {
    use eframe::egui::TextStyle;

    ctx.all_styles_mut(|style| {
        for (text, size) in [
            (TextStyle::Body, 12.5),
            (TextStyle::Button, 12.5),
            (TextStyle::Monospace, 12.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text) {
                font.size = size;
            }
        }
    });
}

/// The collection scheme a theme is built from, or `None` for the hand-written
/// palettes and egui's stock ones.
///
/// Matched on the theme's label, which for a collection theme *is* the scheme's
/// published name - `collection_themes_are_credited_and_derived` holds the two
/// to that, so this cannot quietly stop resolving when a label is edited.
pub fn scheme_for_theme(
    theme: crate::ui_prefs::UiTheme,
) -> Option<&'static crate::collection_schemes::CollectionScheme> {
    if theme.group() != crate::ui_prefs::UiThemeGroup::Collection {
        return None;
    }
    crate::collection_schemes::scheme_by_name(theme.label())
}

use crate::controllers::theme_palette::ChromePalette;

/// Expand a chrome palette into full egui [`eframe::egui::Visuals`], so a named
/// UI scheme recolors the whole chrome (panels, widgets, accents, text) rather
/// than only toggling dark/light.
///
/// The palettes themselves - every value, for every built-in scheme, and the
/// derivation that expands a terminal scheme into one - live in
/// [`crate::controllers::theme_palette`], which names no drawing type at all.
/// What is left here is the only part that is genuinely about egui: the mapping
/// onto its own style slots.
pub(super) fn visuals_from_palette(palette: &ChromePalette) -> eframe::egui::Visuals {
    use eframe::egui::{Color32, Stroke, Visuals};

    let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let text = rgb(palette.text);
    let accent = rgb(palette.accent);
    let outline = rgb(palette.outline);

    let mut v = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = palette.dark;
    v.window_fill = rgb(palette.background);
    v.panel_fill = rgb(palette.panel);
    v.extreme_bg_color = rgb(palette.inset);
    v.faint_bg_color = rgb(palette.striped);
    v.window_stroke = Stroke::new(1.0_f32, outline);
    v.override_text_color = Some(text);
    v.hyperlink_color = accent;
    v.selection.bg_fill = translucent(accent, 0.45);
    v.selection.stroke = Stroke::new(1.0_f32, accent);

    // Preserve each state's rounding/expansion while recoloring fills,
    // outlines, and text.
    let paint = |w: &mut eframe::egui::style::WidgetVisuals, bg: Color32, stroke: Color32| {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.fg_stroke = Stroke::new(1.0_f32, text);
    };
    let panel = v.panel_fill;
    paint(&mut v.widgets.noninteractive, panel, outline);
    paint(&mut v.widgets.inactive, rgb(palette.widget), outline);
    paint(&mut v.widgets.hovered, rgb(palette.widget_hover), accent);
    paint(&mut v.widgets.active, rgb(palette.widget_active), accent);
    paint(&mut v.widgets.open, rgb(palette.widget), outline);
    v
}

/// Read a chrome palette back out of egui's own visuals.
///
/// Needed only for the three stock choices, which have no palette of their own
/// because they *are* the toolkit's. The theme gallery still has to preview
/// them, and previewing them from the same ten slots as everything else is what
/// lets one card layout serve every scheme.
pub(super) fn palette_from_visuals(v: &eframe::egui::Visuals) -> ChromePalette {
    let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
    ChromePalette {
        dark: v.dark_mode,
        background: rgb(v.window_fill),
        panel: rgb(v.panel_fill),
        inset: rgb(v.extreme_bg_color),
        striped: rgb(v.faint_bg_color),
        widget: rgb(v.widgets.inactive.weak_bg_fill),
        widget_hover: rgb(v.widgets.hovered.weak_bg_fill),
        widget_active: rgb(v.widgets.active.weak_bg_fill),
        outline: rgb(v.widgets.noninteractive.bg_stroke.color),
        text: rgb(v.text_color()),
        accent: rgb(v.selection.stroke.color),
    }
}

/// The chrome palette a built-in theme paints with, the stock three included.
///
/// `system_dark` only decides what `System` resolves to. This is what the theme
/// gallery previews and what the contrast readout measures, so it has to answer
/// for every theme rather than only the ones with a palette of their own.
pub fn chrome_palette_for(theme: crate::ui_prefs::UiTheme, system_dark: bool) -> ChromePalette {
    use crate::ui_prefs::UiTheme;

    if let Some(palette) = crate::controllers::theme_palette::palette_for(theme) {
        return palette;
    }
    let dark = match theme {
        UiTheme::Light => false,
        UiTheme::Dark => true,
        // `System` follows the desktop. Unreachable for anything else: every
        // remaining theme has a palette of its own.
        _ => system_dark,
    };
    palette_from_visuals(&if dark {
        eframe::egui::Visuals::dark()
    } else {
        eframe::egui::Visuals::light()
    })
}

/// The palette a built-in theme has in `look`: the modern look's are its own,
/// see [`crate::controllers::look::palette`].
pub fn chrome_palette_in(
    look: crate::controllers::look::Look,
    theme: crate::ui_prefs::UiTheme,
    system_dark: bool,
) -> ChromePalette {
    use crate::controllers::look::{self, Look};

    match look {
        Look::Modern => look::palette(theme, system_dark),
        Look::Legacy => chrome_palette_for(theme, system_dark),
    }
}

/// Where a terminal scheme card keeps its background, its foreground, and its
/// sixteen ANSI slots inside [`ThemeCard::swatches`].
///
/// A chrome card previews five surfaces; a terminal card has to preview
/// eighteen values, because the thing people want to see about a terminal
/// scheme is the palette an application will actually pick colors out of. One
/// flat vector with a documented layout rather than two card types, so the
/// gallery filtering, sectioning and summary code is shared.
pub const TERMINAL_CARD_BACKGROUND: usize = 0;

pub const TERMINAL_CARD_FOREGROUND: usize = 1;

pub const TERMINAL_CARD_ANSI: usize = 2;

/// What a custom chrome scheme's gallery key is prefixed with.
///
/// A built-in's key is its on-disk name and a custom scheme's is whatever the
/// user called it, and those two namespaces overlap: the editor refuses a name
/// clashing with a built-in's *label* (`OpenXterm Dark`), which leaves its
/// on-disk name (`OpenXtermDark`) free to be taken. Without a prefix, that
/// scheme's card would resolve to the built-in - the wrong scheme selected, and
/// the wrong card outlined. Terminal scheme keys are deliberately *not*
/// prefixed: there the key is the value `prefs.terminal_theme` stores, and its
/// namespace is already single because `theme_by_name` resolves both from one
/// list.
pub const CUSTOM_SCHEME_KEY_PREFIX: &str = "custom:";

/// The cards the chrome theme gallery shows: every built-in preset in its
/// origin's section, then the user's own schemes.
///
/// The swatches come from the same palette the window is painted with, so a
/// card cannot show colors the theme does not use.
pub fn ui_theme_cards(
    prefs: &UiPrefs,
    system_dark: bool,
) -> Vec<crate::controllers::theme_gallery::ThemeCard> {
    use crate::controllers::look::{self, Look};
    use crate::controllers::theme_gallery::ThemeCard;

    let mut cards: Vec<ThemeCard> = crate::ui_prefs::UiTheme::ALL
        .into_iter()
        .map(|theme| {
            let palette = chrome_palette_in(prefs.look(), theme, system_dark);
            // The modern look's window is not its palette's five slots but
            // what is worked out from them.
            let swatches = match prefs.look() {
                Look::Legacy => palette.swatches(),
                Look::Modern => {
                    let drawn = look::readable(look::surfaces(&palette));
                    [
                        drawn.base,
                        drawn.side,
                        drawn.control,
                        drawn.accent,
                        drawn.text,
                    ]
                }
            };
            ThemeCard {
                key: theme.stored_name().to_string(),
                label: theme.label().to_string(),
                // An imported scheme is someone else's work, so the card says
                // whose rather than presenting it as ours.
                author: scheme_for_theme(theme).map(|scheme| scheme.author.to_string()),
                section: theme.group().label().to_string(),
                // Read off the resolved palette rather than from `is_dark`, so
                // `System` answers with whatever the desktop actually is
                // instead of its neutral default.
                dark: palette.dark,
                swatches: swatches.to_vec(),
                custom: false,
            }
        })
        .collect();
    cards.extend(prefs.custom_ui_themes.iter().map(|cfg| {
        let palette = ChromePalette::from_config(cfg);
        ThemeCard {
            key: format!("{CUSTOM_SCHEME_KEY_PREFIX}{}", cfg.name),
            label: cfg.name.clone(),
            author: None,
            section: "Your schemes".to_string(),
            dark: cfg.dark,
            swatches: palette.swatches().to_vec(),
            custom: true,
        }
    }));
    cards
}

/// The gallery section of a built-in terminal scheme that is not from the
/// collection: the one its window scheme is under.
fn section_of(name: &str) -> &'static str {
    use crate::ui_prefs::{UiTheme, UiThemeGroup};

    let group = UiTheme::ALL
        .into_iter()
        .find(|theme| theme.label() == name)
        .map(UiTheme::group);
    match group {
        Some(UiThemeGroup::Ported) => UiThemeGroup::Ported.label(),
        _ => UiThemeGroup::House.label(),
    }
}

/// The cards the terminal scheme gallery shows: OpenXterm's own, the ported
/// ones, the imported collection, then the user's.
///
/// See [`TERMINAL_CARD_BACKGROUND`] for the swatch layout.
pub fn terminal_scheme_cards(prefs: &UiPrefs) -> Vec<crate::controllers::theme_gallery::ThemeCard> {
    use crate::controllers::theme_gallery::ThemeCard;

    let rgb = |color: eframe::egui::Color32| [color.r(), color.g(), color.b()];
    let card = |name: String,
                background: [u8; 3],
                foreground: [u8; 3],
                ansi: &[[u8; 3]; 16],
                author: Option<String>,
                section: &str,
                custom: bool| {
        let mut swatches = vec![background, foreground];
        swatches.extend_from_slice(ansi);
        ThemeCard {
            key: name.clone(),
            label: name,
            author,
            section: section.to_string(),
            dark: crate::controllers::theme_palette::is_dark(background, foreground),
            swatches,
            custom,
        }
    };

    let mut cards: Vec<ThemeCard> = crate::term_render::builtin_themes()
        .into_iter()
        // One of the user's own by the same name is the one that is used.
        .filter(|theme| prefs.custom_themes.iter().all(|own| own.name != theme.name))
        .map(|theme| {
            let name = theme.name.to_string();
            // A scheme whose name is in the collection *is* that scheme - the
            // terminal side is a direct copy of the published values.
            let published = crate::collection_schemes::scheme_by_name(&name);
            let section = match published {
                Some(_) => crate::ui_prefs::UiThemeGroup::Collection.label(),
                None => section_of(&name),
            };
            let ansi = theme.ansi.map(rgb);
            card(
                name,
                rgb(theme.background),
                rgb(theme.foreground),
                &ansi,
                published.map(|scheme| scheme.author.to_string()),
                section,
                false,
            )
        })
        .collect();
    cards.extend(prefs.custom_themes.iter().map(|cfg| {
        card(
            cfg.name.clone(),
            cfg.background,
            cfg.foreground,
            &cfg.ansi,
            None,
            "Your schemes",
            true,
        )
    }));
    cards
}

/// Apply an accent override to already-built visuals.
///
/// Applied here rather than inside each palette because the override has to
/// reach the three stock choices too, which have no palette to override. The
/// pressed-widget fill moves with it, for the reason
/// [`crate::controllers::theme_palette::ChromePalette::with_accent`] gives: an
/// accent that changed the selection and the links but not the button you just
/// pressed reads as a bug rather than a setting.
pub fn with_accent_override(
    mut visuals: eframe::egui::Visuals,
    accent: Option<[u8; 3]>,
) -> eframe::egui::Visuals {
    use eframe::egui::{Color32, Stroke};

    let Some([r, g, b]) = accent else {
        return visuals;
    };
    let accent = Color32::from_rgb(r, g, b);
    visuals.hyperlink_color = accent;
    visuals.selection.bg_fill = translucent(accent, 0.45);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent);
    let idle = visuals.widgets.inactive.weak_bg_fill;
    let pressed = Color32::from_rgb(
        lerp_channel(
            idle.r(),
            r,
            crate::controllers::theme_palette::SURFACE_ACTIVE,
        ),
        lerp_channel(
            idle.g(),
            g,
            crate::controllers::theme_palette::SURFACE_ACTIVE,
        ),
        lerp_channel(
            idle.b(),
            b,
            crate::controllers::theme_palette::SURFACE_ACTIVE,
        ),
    );
    visuals.widgets.active.bg_fill = pressed;
    visuals.widgets.active.weak_bg_fill = pressed;
    visuals
}

/// Build the egui visuals for a UI theme. `system_dark` only governs the
/// `System` choice (and the stock `Dark`/`Light`); the named palettes are
/// self-contained.
/// `visuals` with its text colors moved just far enough to meet WCAG AA on
/// the surfaces they sit on; see
/// [`crate::controllers::theme_palette::readable_chrome`]. Every built-in
/// theme goes through this, egui's own two included.
pub(super) fn readable_visuals(mut visuals: eframe::egui::Visuals) -> eframe::egui::Visuals {
    use crate::controllers::theme_palette::{over, readable_chrome, ChromeReading};
    use eframe::egui::Color32;

    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    let color = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    // The selection fill is often translucent; it is read as it shows.
    let selection_fill = over(
        visuals.selection.bg_fill.to_array(),
        rgb(visuals.panel_fill),
    );
    let fixed = readable_chrome(ChromeReading {
        window: rgb(visuals.window_fill),
        panel: rgb(visuals.panel_fill),
        field: rgb(visuals.extreme_bg_color),
        text: rgb(visuals.text_color()),
        button_text: rgb(visuals.widgets.inactive.fg_stroke.color),
        button_fill: rgb(visuals.widgets.inactive.weak_bg_fill),
        selection_text: rgb(visuals.selection.stroke.color),
        selection_fill,
        link: rgb(visuals.hyperlink_color),
        error: rgb(visuals.error_fg_color),
        warning: rgb(visuals.warn_fg_color),
        fade: rgb(visuals.widgets.noninteractive.weak_bg_fill),
    });
    match visuals.override_text_color.as_mut() {
        Some(text) => *text = color(fixed.text),
        None => visuals.widgets.noninteractive.fg_stroke.color = color(fixed.text),
    }
    visuals.widgets.inactive.fg_stroke.color = color(fixed.button_text);
    visuals.selection.stroke.color = color(fixed.selection_text);
    // Left translucent unless it had to change.
    if fixed.selection_fill != selection_fill {
        visuals.selection.bg_fill = color(fixed.selection_fill);
    }
    visuals.hyperlink_color = color(fixed.link);
    visuals.error_fg_color = color(fixed.error);
    visuals.warn_fg_color = color(fixed.warning);
    visuals.widgets.noninteractive.weak_bg_fill = color(fixed.fade);
    house_visuals(visuals)
}

/// `visuals` with the choices every scheme shares, the user's own included.
/// They are said outright because egui's defaults for them are its to change.
fn house_visuals(mut visuals: eframe::egui::Visuals) -> eframe::egui::Visuals {
    use eframe::egui::{epaint::AlphaFromCoverage, style::HandleShape, Color32};

    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    // egui would draw weak text see-through, and its contrast would depend on
    // what is behind it.
    let [r, g, b] = crate::controllers::theme_palette::weak_text(
        rgb(visuals.text_color()),
        rgb(visuals.widgets.noninteractive.weak_bg_fill),
    );
    visuals.weak_text_color = Some(Color32::from_rgb(r, g, b));
    // One text weight for light and dark. egui thins text in its light
    // visuals, which would thin the text of a dark terminal in a light window
    // too.
    visuals.text_alpha_from_coverage = AlphaFromCoverage::Gamma(0.55);
    visuals.handle_shape = HandleShape::Circle;
    visuals
}

pub fn visuals_for(theme: crate::ui_prefs::UiTheme, system_dark: bool) -> eframe::egui::Visuals {
    readable_visuals(built_in_visuals(theme, system_dark))
}

/// A built-in theme's visuals as designed, before [`readable_visuals`].
pub(super) fn built_in_visuals(
    theme: crate::ui_prefs::UiTheme,
    system_dark: bool,
) -> eframe::egui::Visuals {
    use crate::ui_prefs::UiTheme;

    match crate::controllers::theme_palette::palette_for(theme) {
        Some(palette) => visuals_from_palette(&palette),
        // The three stock choices are asked for rather than reconstructed:
        // round-tripping them through ten slots would quietly drop the shadows
        // and scrollbar colors a palette does not carry.
        None => match theme {
            UiTheme::Light => eframe::egui::Visuals::light(),
            UiTheme::Dark => eframe::egui::Visuals::dark(),
            _ if system_dark => eframe::egui::Visuals::dark(),
            _ => eframe::egui::Visuals::light(),
        },
    }
}

/// The effective UI scheme: a built-in preset or a user-defined custom one.
#[derive(Clone, Debug, PartialEq)]
pub enum ResolvedUiScheme {
    Builtin(crate::ui_prefs::UiTheme),
    Custom(crate::ui_prefs::CustomUiThemeConfig),
}

/// Resolve the UI scheme from prefs: a selected, still-present custom
/// scheme wins; otherwise the built-in preset (also the fallback when the
/// selected custom name no longer exists).
pub fn resolve_ui_scheme(prefs: &UiPrefs) -> ResolvedUiScheme {
    if let Some(name) = prefs.ui_theme_custom.as_deref() {
        if let Some(cfg) = prefs.custom_ui_themes.iter().find(|t| t.name == name) {
            return ResolvedUiScheme::Custom(cfg.clone());
        }
    }
    ResolvedUiScheme::Builtin(prefs.ui_theme)
}

/// Build the egui visuals for a resolved scheme. `system_dark` only
/// governs the built-in `System` choice.
pub fn visuals_for_scheme(scheme: &ResolvedUiScheme, system_dark: bool) -> eframe::egui::Visuals {
    match scheme {
        ResolvedUiScheme::Builtin(theme) => visuals_for(*theme, system_dark),
        ResolvedUiScheme::Custom(cfg) => {
            house_visuals(visuals_from_palette(&ChromePalette::from_config(cfg)))
        }
    }
}

/// Status-bar summary for the focused terminal pane.
pub fn terminal_status_summary(cols: usize, rows: usize, font_size: f32) -> String {
    format!("{cols}\u{d7}{rows} \u{b7} {font_size:.0}pt")
}

/// Status-bar label for the current UI scale.
pub fn ui_scale_percent_label(scale: f32) -> String {
    format!("UI {:.0}%", crate::ui_prefs::clamp_ui_scale(scale) * 100.0)
}

/// Outcome of the link-confirmation dialog, as `(open_url, warn_next_time)`.
/// The URL opens only when the user chooses Follow; "Don't ask again"
/// disables future warnings only when they actually proceed (a Cancel
/// leaves the preference unchanged).
pub fn link_dialog_outcome(follow: bool, dont_ask_again: bool) -> (bool, bool) {
    (follow, !(follow && dont_ask_again))
}
