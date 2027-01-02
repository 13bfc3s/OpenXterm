//! The modern look in egui's terms, and the switch between it and the Legacy
//! Look.
//!
//! Drawing code asks [`skin`] which look is on: `None` is the Legacy Look, and
//! the code after it draws what OpenXterm drew up to 0.6.0. What the modern
//! look's colors and sizes are is decided in [`crate::controllers::look`].

use super::*;
use crate::controllers::look::{self, Look, Surfaces};
use crate::controllers::theme_palette::ChromePalette;
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Visuals,
};

/// [`Surfaces`] as egui colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Skin {
    pub(super) base: Color32,
    pub(super) side: Color32,
    pub(super) raised: Color32,
    pub(super) hairline: Color32,
    pub(super) edge: Color32,
    pub(super) control: Color32,
    pub(super) control_hover: Color32,
    pub(super) control_press: Color32,
    pub(super) track: Color32,
    pub(super) selected: Color32,
    pub(super) accent: Color32,
    pub(super) link: Color32,
    pub(super) text: Color32,
    pub(super) weak: Color32,
}

fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl From<&Surfaces> for Skin {
    fn from(surfaces: &Surfaces) -> Self {
        Self {
            base: color(surfaces.base),
            side: color(surfaces.side),
            raised: color(surfaces.raised),
            hairline: color(surfaces.hairline),
            edge: color(surfaces.edge),
            control: color(surfaces.control),
            control_hover: color(surfaces.control_hover),
            control_press: color(surfaces.control_press),
            track: color(surfaces.track),
            selected: color(surfaces.selected),
            accent: color(surfaces.accent),
            link: color(surfaces.link),
            text: color(surfaces.text),
            weak: color(surfaces.weak),
        }
    }
}

const SKIN: &str = "openxterm-skin";

/// The modern look's colors, or `None` while the Legacy Look is on.
pub(super) fn skin(ctx: &Context) -> Option<Skin> {
    ctx.data(|data| data.get_temp::<Skin>(egui::Id::unique(SKIN)))
}

/// The modern look's surfaces for a resolved scheme.
///
/// Built-in schemes are kept readable. A scheme the user made is taken at its
/// word, as in the Legacy Look: every slot of it is used where it is drawn.
pub(super) fn surfaces_for_scheme(
    scheme: &ResolvedUiScheme,
    system_dark: bool,
    accent: Option<[u8; 3]>,
) -> Surfaces {
    let with_accent = |palette: ChromePalette| match accent {
        Some(accent) => palette.with_accent(accent),
        None => palette,
    };
    match scheme {
        ResolvedUiScheme::Builtin(theme) => {
            let palette = look::palette(*theme, system_dark);
            look::readable(look::surfaces(&with_accent(palette)))
        }
        ResolvedUiScheme::Custom(cfg) => {
            look::chosen_surfaces(&with_accent(ChromePalette::from_config(cfg)))
        }
    }
}

/// egui's visuals for the modern look.
pub(super) fn modern_visuals(surfaces: &Surfaces) -> Visuals {
    use eframe::egui::style::HandleShape;

    let skin = Skin::from(surfaces);
    let mut v = stock_visuals(surfaces.dark);
    // Not an override: that would also paint a field's hint, and every
    // selected label, in the color of ordinary text.
    v.override_text_color = None;
    v.weak_text_color = Some(skin.weak);
    v.hyperlink_color = skin.link;
    v.error_fg_color = color(surfaces.error);
    v.warn_fg_color = color(surfaces.warning);
    v.panel_fill = skin.base;
    v.window_fill = skin.raised;
    v.extreme_bg_color = color(surfaces.field);
    v.faint_bg_color = color(surfaces.stripe);
    v.code.bg_color = skin.control;
    v.window_stroke = Stroke::new(1.0_f32, skin.hairline);
    v.window_corner_radius = CornerRadius::same(look::CARD_RADIUS);
    v.menu_corner_radius = CornerRadius::same(look::MENU_RADIUS);
    // One soft shadow, and only under what floats.
    let shadow = |offset: i8, blur: u8| Shadow {
        offset: [0, offset],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(if surfaces.dark { 90 } else { 36 }),
    };
    v.window_shadow = shadow(6, 20);
    v.popup_shadow = shadow(3, 10);
    v.window_highlight_topmost = false;
    v.indent_has_left_vline = false;
    v.collapsing_header_frame = false;
    v.slider_trailing_fill = true;
    v.handle_shape = HandleShape::Circle;
    v.text_options = text_options();
    v.selection.bg_fill = skin.selected;
    // egui writes the label of what is selected in this color too.
    v.selection.stroke = Stroke::new(1.0_f32, skin.link);

    let radius = CornerRadius::same(look::CONTROL_RADIUS);
    let paint = |w: &mut egui::style::WidgetVisuals, fill: Color32, mark: Color32, edge| {
        // `bg_fill` is what a checkbox, a radio button and a slider fill with.
        w.weak_bg_fill = fill;
        w.bg_fill = mark;
        w.bg_stroke = Stroke::new(1.0_f32, edge);
        w.fg_stroke = Stroke::new(1.0_f32, skin.text);
        w.corner_radius = radius;
        // A control that grows under the pointer nudges what it touches.
        w.expansion = 0.0;
    };
    let widgets = &mut v.widgets;
    paint(
        &mut widgets.noninteractive,
        skin.base,
        skin.raised,
        skin.hairline,
    );
    paint(&mut widgets.inactive, skin.control, skin.track, skin.edge);
    paint(
        &mut widgets.hovered,
        skin.control_hover,
        skin.track,
        skin.edge,
    );
    // Also the control the keyboard is on, so this outline is a focus ring.
    paint(
        &mut widgets.active,
        skin.control_press,
        skin.track,
        skin.accent,
    );
    paint(&mut widgets.open, skin.control_hover, skin.track, skin.edge);
    v
}

/// The font the modern look sets headings in.
pub(super) fn medium(size: f32) -> FontId {
    FontId::new(
        size,
        FontFamily::Name(crate::terminal_fonts::INTERFACE_MEDIUM_FAMILY.into()),
    )
}

/// The id egui keeps the size of the panel `name` under, when the panel is
/// shown in `ui`.
pub(super) fn panel_id(ui: &egui::Ui, name: &str) -> egui::Id {
    ui.scope_id().with(name)
}

/// The id of the edge that resizes the panel `name` shown in `ui`.
pub(super) fn panel_edge_id(ui: &egui::Ui, name: &str) -> egui::Id {
    panel_id(ui, name).with("__resize")
}

/// Where the ids of the bars that were shown are kept.
const BARS: &str = "openxterm-bars";

/// A bar along the top of `ui`, as high as what is in it.
pub(super) fn top_bar(ui: &egui::Ui, name: &str) -> egui::Panel {
    remember_bar(ui, name);
    egui::Panel::top(name)
}

/// A bar along the bottom of `ui`, as high as what is in it.
pub(super) fn bottom_bar(ui: &egui::Ui, name: &str) -> egui::Panel {
    remember_bar(ui, name);
    egui::Panel::bottom(name)
}

/// egui remembers how high a bar was and never lets one shrink by itself, so
/// [`apply_look`] forgets them: the two looks' bars differ by a point or two.
fn remember_bar(ui: &egui::Ui, name: &str) {
    let bar = panel_id(ui, name);
    ui.data_mut(|data| {
        let bars = data.get_temp_mut_or_default::<Vec<egui::Id>>(egui::Id::unique(BARS));
        if !bars.contains(&bar) {
            bars.push(bar);
        }
    });
}

/// Dress `ctx` in `look`, for `scheme` as the desktop's mode resolves it.
///
/// Going back to the Legacy Look puts back every size egui started with, so
/// what is drawn does not depend on which look came before.
pub(super) fn apply_look(
    ctx: &Context,
    look: Look,
    scheme: &ResolvedUiScheme,
    dark: bool,
    accent: Option<[u8; 3]>,
) {
    use eframe::egui::TextStyle;

    // egui keeps a style for dark and one for light, and would switch to the
    // other by itself when the desktop does. Which one is shown is decided
    // here instead.
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let id = egui::Id::unique(SKIN);
    ctx.data_mut(|data| {
        let bars = data.remove_temp::<Vec<egui::Id>>(egui::Id::unique(BARS));
        for bar in bars.unwrap_or_default() {
            data.remove::<egui::containers::panel::PanelState>(bar);
        }
    });
    ctx.all_styles_mut(|style| {
        style.spacing = base_spacing();
        style.text_styles = egui::style::default_text_styles();
    });
    set_text_sizes(ctx);
    set_control_behavior(ctx);
    if look == Look::Legacy {
        ctx.data_mut(|data| data.remove::<Skin>(id));
        ctx.set_visuals(with_accent_override(
            visuals_for_scheme(scheme, dark),
            accent,
        ));
        return;
    }
    let surfaces = surfaces_for_scheme(scheme, dark, accent);
    ctx.data_mut(|data| data.insert_temp(id, Skin::from(&surfaces)));
    ctx.set_visuals(modern_visuals(&surfaces));
    ctx.all_styles_mut(|style| {
        for (text, font) in [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
            (TextStyle::Heading, medium(15.0)),
        ] {
            style.text_styles.insert(text, font);
        }
        let spacing = &mut style.spacing;
        spacing.item_spacing = egui::vec2(6.0, 4.0);
        spacing.button_padding = egui::vec2(8.0, 3.0);
        spacing.interact_size.y = 22.0;
        spacing.window_margin = Margin::same(12);
        spacing.menu_margin = Margin::same(4);
        spacing.icon_width = 16.0;
        spacing.icon_width_inner = 9.0;
        spacing.slider_rail_height = 4.0;
    });
}

impl NativeWorkstationApp {
    /// Put on the look, the color scheme and the fonts the preferences ask for,
    /// when they or (for System) the desktop's mode have changed. Before
    /// anything is drawn: egui takes new fonts at once only until then, and the
    /// bars keep the height they have in this frame.
    pub(super) fn follow_look(&mut self, ui: &mut egui::Ui) {
        // The global family, the families profiles name, or the look's own.
        if self.render.applied_font_family.as_ref() != Some(&self.terminal_font_key()) {
            self.apply_terminal_font(ui.ctx());
        }
        let desktop = ui.ctx().system_theme();
        self.render.system_dark = ui_theme_dark_mode(crate::ui_prefs::UiTheme::System, desktop);
        let wanted = (
            self.prefs.look(),
            resolve_ui_scheme(&self.prefs),
            ui_theme_dark_mode(self.prefs.ui_theme, desktop),
            self.prefs.ui_accent,
        );
        if self.render.applied_ui_theme.as_ref() == Some(&wanted) {
            return;
        }
        let (look, scheme, dark, accent) = &wanted;
        apply_look(ui.ctx(), *look, scheme, *dark, *accent);
        // `ui` was made in the style before.
        ui.reset_style();
        self.render.applied_ui_theme = Some(wanted);
    }
}

/// The frame of a bar or side panel: the toolbar, the sidebar, the status bar.
///
/// In the modern look they are one surface, a step behind the page, so the
/// window reads as a page with its controls around it and not as a stack of
/// boxes. `margin` is the modern look's; the Legacy Look keeps egui's.
pub(super) fn bar_frame(ctx: &Context, margin: Margin) -> egui::Frame {
    match skin(ctx) {
        Some(skin) => egui::Frame::new().fill(skin.side).inner_margin(margin),
        None => egui::Frame::side_top_panel(&ctx.global_style()),
    }
}

/// From here on in `ui`, a button shows its shape only under the pointer, as
/// in the toolbar and the tab strip. Does nothing in the Legacy Look.
pub(super) fn quiet_controls(ui: &mut egui::Ui) {
    if skin(ui.ctx()).is_none() {
        return;
    }
    quiet_widgets(&mut ui.visuals_mut().widgets);
}

fn quiet_widgets(widgets: &mut egui::style::Widgets) {
    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.open,
    ] {
        state.bg_stroke = Stroke::NONE;
    }
}

/// How the modern look draws what is in a menu.
pub(super) fn menu_items_style(style: &mut egui::Style) {
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    style.spacing.item_spacing.y = 1.0;
    style.spacing.interact_size.y = 24.0;
    quiet_widgets(&mut style.visuals.widgets);
    style.visuals.widgets.active.bg_stroke = Stroke::NONE;
}

/// How the modern look draws the menu bar's own titles.
pub(super) fn menu_titles_style(style: &mut egui::Style) {
    menu_items_style(style);
    style.spacing.button_padding = egui::vec2(7.0, 2.0);
    style.spacing.item_spacing.x = 0.0;
    style.spacing.interact_size.y = 22.0;
}

/// The one button on a page or dialog that does what the page is for. An
/// ordinary button in the Legacy Look.
pub(super) fn primary_button<'a>(ctx: &Context, text: impl Into<String>) -> egui::Button<'a> {
    let text = text.into();
    match skin(ctx) {
        Some(skin) => egui::Button::new(egui::RichText::new(text).color(on_accent(&skin)))
            .fill(skin.accent)
            .stroke(Stroke::NONE),
        None => egui::Button::new(text),
    }
}

/// Text or a mark on the accent color.
pub(super) fn on_accent(skin: &Skin) -> Color32 {
    let accent = [skin.accent.r(), skin.accent.g(), skin.accent.b()];
    color(look::text_on(accent))
}

/// One line of a list in the modern look: an icon, a name, and a quiet note
/// at the far end.
#[derive(Clone, Copy)]
pub(super) struct Row<'a> {
    pub(super) icon: &'a str,
    pub(super) icon_color: Color32,
    pub(super) text: &'a str,
    pub(super) note: &'a str,
    pub(super) selected: bool,
}

/// Paint `row` into `rect`. The caller owns what clicking it does.
pub(super) fn paint_row(ui: &egui::Ui, rect: egui::Rect, skin: &Skin, row: &Row, hovered: bool) {
    use eframe::egui::{Align2, TextStyle, TextWrapMode, WidgetText};

    if !ui.is_rect_visible(rect) {
        return;
    }
    let fill = if row.selected {
        skin.selected
    } else if hovered {
        skin.control
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(look::CONTROL_RADIUS), fill);
    let mut left = rect.left() + 8.0;
    if !row.icon.is_empty() {
        painter.text(
            egui::pos2(left + 8.0, rect.center().y),
            Align2::CENTER_CENTER,
            row.icon,
            FontId::proportional(15.0),
            row.icon_color,
        );
        left += 24.0;
    }
    let mut right = rect.right() - 8.0;
    if !row.note.is_empty() {
        let note = painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            row.note,
            TextStyle::Small.resolve(ui.style()),
            skin.weak,
        );
        right = note.left() - 8.0;
    }
    let text = WidgetText::from(row.text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        (right - left).max(0.0),
        TextStyle::Body,
    );
    let top = rect.center().y - text.size().y / 2.0;
    painter.galley(egui::pos2(left, top), text, skin.text);
}

/// A [`Row`] that is a button of its own.
pub(super) fn row_button(ui: &mut egui::Ui, skin: &Skin, row: &Row) -> egui::Response {
    let size = egui::vec2(ui.available_width(), look::ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    paint_row(ui, rect, skin, row, response.hovered());
    focus_ring(ui, &response, skin);
    let (name, selected, enabled) = (row.text, row.selected, ui.is_enabled());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, name));
    response
}

/// The outline of the control the keyboard is on, for controls painted here.
pub(super) fn focus_ring(ui: &egui::Ui, response: &egui::Response, skin: &Skin) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::same(look::CONTROL_RADIUS),
            Stroke::new(1.0_f32, skin.accent),
            egui::StrokeKind::Inside,
        );
    }
}

/// `combo` with the caret every other button here opens with. egui's own is a
/// solid triangle, which the Legacy Look keeps.
pub(super) fn with_caret<'a>(ctx: &Context, combo: egui::ComboBox<'a>) -> egui::ComboBox<'a> {
    if skin(ctx).is_none() {
        return combo;
    }
    combo.icon(paint_caret)
}

/// The caret of a drop-down, in its button's text color.
pub(super) fn paint_caret(
    ui: &egui::Ui,
    rect: egui::Rect,
    visuals: &egui::style::WidgetVisuals,
    _open: bool,
) {
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::CARET_DOWN,
        egui::TextStyle::Button.resolve(ui.style()),
        visuals.text_color(),
    );
}

/// A checkbox. egui rounds its box like a button, which on something this
/// small makes a radio button of it, and fills it alike on or off; in the
/// modern look it is square enough to read as a box, and filled when on.
pub(super) fn checkbox<'a>(
    ui: &mut egui::Ui,
    checked: &'a mut bool,
    text: impl egui::IntoAtoms<'a>,
) -> egui::Response {
    let Some(skin) = skin(ui.ctx()) else {
        return ui.checkbox(checked, text);
    };
    let before = ui.style().clone();
    let visuals = ui.visuals_mut();
    visuals.override_text_color.get_or_insert(skin.text);
    let field = visuals.extreme_bg_color;
    let on_accent = on_accent(&skin);
    let widgets = &mut visuals.widgets;
    for (state, edge) in [
        (&mut widgets.inactive, skin.track),
        (&mut widgets.hovered, skin.weak),
        (&mut widgets.active, skin.accent),
    ] {
        state.corner_radius = CornerRadius::same(4);
        state.bg_fill = if *checked { skin.accent } else { field };
        state.bg_stroke = Stroke::new(1.0_f32, if *checked { skin.accent } else { edge });
        state.fg_stroke = Stroke::new(1.5_f32, on_accent);
    }
    let response = ui.checkbox(checked, text);
    ui.set_style(before);
    response
}

/// The small heading over a part of a list.
pub(super) fn section_label(ui: &mut egui::Ui, skin: &Skin, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(text)
                .font(medium(11.5))
                .color(skin.weak),
        );
    });
}

/// What a tab is filled with, in the strip or over a pane: its session's color
/// as a tint, on a surface that steps forward for the active one.
pub(super) fn tab_fill(
    skin: &Skin,
    session: Option<[u8; 3]>,
    active: bool,
    hovered: bool,
) -> Color32 {
    let below = match (active, hovered) {
        (true, _) => skin.control_hover,
        (false, true) => skin.control,
        (false, false) => skin.side,
    };
    match session {
        Some(session) => {
            let title = if active { skin.text } else { skin.weak };
            color(look::session_tint(
                [below.r(), below.g(), below.b()],
                session,
                [title.r(), title.g(), title.b()],
                active,
            ))
        }
        None => below,
    }
}

/// A session's color for its icon on the sidebar.
pub(super) fn session_mark(skin: &Skin, session: [u8; 3]) -> Color32 {
    mark_on(skin.side, color(session))
}

/// `mark`, moved only as far as it takes to be seen on `below`.
pub(super) fn mark_on(below: Color32, mark: Color32) -> Color32 {
    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    color(look::session_mark(rgb(below), rgb(mark)))
}
