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

/// The sizes and gaps both looks start from, said outright for the three that
/// egui has changed: its newer buttons are wider and everything is further
/// apart.
pub(super) fn base_spacing() -> eframe::egui::style::Spacing {
    use eframe::egui::vec2;

    eframe::egui::style::Spacing {
        item_spacing: vec2(8.0, 3.0),
        button_padding: vec2(4.0, 1.0),
        interact_size: vec2(40.0, 18.0),
        ..Default::default()
    }
}

/// The room between a text field's edge and its text. egui takes a button's
/// padding for it, which in most places here is wider and less high.
const TEXT_FIELD_PADDING: eframe::egui::Margin = eframe::egui::Margin::symmetric(4, 2);

/// How text fields and small buttons are drawn: as egui does, in the sizes they
/// had when the two looks were laid out.
pub(super) struct HouseStyle;

impl eframe::egui::theme::StyleProvider<eframe::egui::widget_style::TextEditStyle> for HouseStyle {
    fn style(
        &mut self,
        args: &eframe::egui::widget_style::StyleArgs<'_>,
    ) -> eframe::egui::widget_style::TextEditStyle {
        use eframe::egui::{theme::DefaultStyle, widget_style::TextEditStyle, Margin};

        let mut style: TextEditStyle = DefaultStyle.style(args);
        let margin = &mut style.atom_layout.frame.inner_margin;
        *margin = *margin + TEXT_FIELD_PADDING - Margin::from(args.style.spacing.button_padding);
        // As high as its text, not as a button.
        style.atom_layout.min_size = eframe::egui::Vec2::ZERO;
        style
    }
}

impl eframe::egui::theme::StyleProvider<eframe::egui::widget_style::ButtonStyle> for HouseStyle {
    fn style(
        &mut self,
        args: &eframe::egui::widget_style::StyleArgs<'_>,
    ) -> eframe::egui::widget_style::ButtonStyle {
        use eframe::egui::{
            class::HasClasses, theme::DefaultStyle, widget_style::ButtonStyle, Button,
        };

        let mut style: ButtonStyle = DefaultStyle.style(args);
        // A small button's outline is around its text, not over it.
        if args.classes.has_class(&Button::CLASS_SMALL) {
            let frame = &mut style.atom_layout.frame;
            let outline = frame.stroke.width.round() as i8;
            frame.inner_margin.top += outline;
            frame.inner_margin.bottom += outline;
        }
        style
    }
}

/// egui's own dark or light visuals, which the stock schemes are and every
/// other scheme starts from, with the corners and grays they had when the
/// Legacy Look was drawn: egui's newer ones are rounder, and its dark ones have
/// more contrast.
pub fn stock_visuals(dark: bool) -> eframe::egui::Visuals {
    use eframe::egui::{Color32, CornerRadius, Visuals};

    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let widgets = &mut v.widgets;
    for (state, radius) in [
        (&mut widgets.noninteractive, 2),
        (&mut widgets.inactive, 2),
        (&mut widgets.hovered, 3),
        (&mut widgets.active, 2),
        (&mut widgets.open, 2),
    ] {
        state.corner_radius = CornerRadius::same(radius);
    }
    if dark {
        widgets.inactive.weak_bg_fill = Color32::from_gray(60);
        widgets.inactive.fg_stroke.color = Color32::from_gray(180);
        widgets.hovered.weak_bg_fill = Color32::from_gray(70);
        widgets.hovered.fg_stroke.color = Color32::from_gray(240);
        widgets.active.weak_bg_fill = Color32::from_gray(55);
    }
    v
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
    use eframe::egui::{Color32, Stroke};

    let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let text = rgb(palette.text);
    let accent = rgb(palette.accent);
    let outline = rgb(palette.outline);

    let mut v = stock_visuals(palette.dark);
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
    palette_from_visuals(&stock_visuals(dark))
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
/// clashing with a built-in's *label* (`Slate Dark`), which leaves its
/// on-disk name (`SlateDark`) free to be taken. Without a prefix, that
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
                formerly: crate::color_schemes::formerly(theme)
                    .map(str::to_string)
                    .collect(),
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
            formerly: Vec::new(),
            section: "Your schemes".to_string(),
            dark: cfg.dark,
            swatches: palette.swatches().to_vec(),
            custom: true,
        }
    }));
    cards
}

/// The cards the terminal scheme gallery shows: OpenXterm's, in the sections
/// their window schemes are in, then the user's own.
///
/// See [`TERMINAL_CARD_BACKGROUND`] for the swatch layout.
pub fn terminal_scheme_cards(prefs: &UiPrefs) -> Vec<crate::controllers::theme_gallery::ThemeCard> {
    use crate::color_schemes::{formerly, COLOR_SCHEMES};
    use crate::controllers::theme_gallery::ThemeCard;
    use crate::controllers::theme_palette::is_dark;

    let swatches = |background: [u8; 3], foreground: [u8; 3], ansi: &[[u8; 3]; 16]| {
        let mut swatches = vec![background, foreground];
        swatches.extend_from_slice(ansi);
        swatches
    };
    let mut cards: Vec<ThemeCard> = COLOR_SCHEMES
        .iter()
        // One of the user's own by the same name is the one that is used.
        .filter(|scheme| {
            prefs
                .custom_themes
                .iter()
                .all(|own| own.name != scheme.name())
        })
        .map(|scheme| ThemeCard {
            key: scheme.name().to_string(),
            label: scheme.name().to_string(),
            formerly: formerly(scheme.theme).map(str::to_string).collect(),
            section: scheme.theme.group().label().to_string(),
            dark: is_dark(scheme.page, scheme.text),
            swatches: swatches(scheme.page, scheme.text, &scheme.ansi),
            custom: false,
        })
        .collect();
    cards.extend(prefs.custom_themes.iter().map(|cfg| ThemeCard {
        key: cfg.name.clone(),
        label: cfg.name.clone(),
        formerly: Vec::new(),
        section: "Your schemes".to_string(),
        dark: is_dark(cfg.background, cfg.foreground),
        swatches: swatches(cfg.background, cfg.foreground, &cfg.ansi),
        custom: true,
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
    use eframe::egui::{style::HandleShape, Color32};

    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    // egui would draw weak text see-through, and its contrast would depend on
    // what is behind it.
    let [r, g, b] = crate::controllers::theme_palette::weak_text(
        rgb(visuals.text_color()),
        rgb(visuals.widgets.noninteractive.weak_bg_fill),
    );
    visuals.weak_text_color = Some(Color32::from_rgb(r, g, b));
    visuals.text_options = text_options();
    visuals.handle_shape = HandleShape::Circle;
    // The Legacy Look's controls grow a point under the pointer.
    visuals.widgets.hovered.expansion = 1.0;
    visuals.widgets.active.expansion = 1.0;
    visuals
}

/// How every scheme of both looks draws its letters.
pub(super) fn text_options() -> eframe::egui::epaint::TextOptions {
    use eframe::egui::epaint::{FontColorTransferFunction, TextOptions};

    TextOptions {
        // One text weight for light and dark. egui thins text in its light
        // visuals, which would thin the text of a dark terminal in a light
        // window too.
        color_transfer_function: FontColorTransferFunction::Gamma(0.55),
        // The fonts' own shapes, not fitted to the pixel grid.
        font_hinting: false,
        ..Default::default()
    }
}

/// How long egui's own animations take, in seconds.
pub(super) const ANIMATION_TIME: f32 = 0.1;

/// What both looks keep of how egui's controls behave, said outright because
/// egui's defaults for them are its to change. After a reset of the spacing.
pub(super) fn set_control_behavior(ctx: &eframe::egui::Context) {
    ctx.all_styles_mut(|style| {
        // No shade over the first and last rows of a list that scrolls.
        style.spacing.scroll.fade.strength = 0.0;
        // A list stops at its ends. egui would pull it past them and let it
        // spring back.
        style.spacing.scroll.kinetic.rubber_band = false;
        // How near the pointer must be to take hold of a divider.
        style.interaction.resize_grab_radius_side = 5.0;
    });
    ctx.replace_widget_theme::<eframe::egui::widget_style::TextEditStyle>(HouseStyle);
    ctx.replace_widget_theme::<eframe::egui::widget_style::ButtonStyle>(HouseStyle);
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
            UiTheme::Light => stock_visuals(false),
            UiTheme::Dark => stock_visuals(true),
            _ => stock_visuals(system_dark),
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
