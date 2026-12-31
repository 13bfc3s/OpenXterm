//! What a Settings page is built from: groups, rows, and their controls.
//!
//! A group is a heading, a sentence, and a card of rows. A row is one setting:
//! its title and its sentence on the left, its control on the right. Both take
//! their words from [`crate::controllers::settings_catalog`], so the page and
//! the search that leads to it cannot disagree, and both take their shape from
//! [`crate::controllers::settings_layout`].

use super::*;
use crate::controllers::look;
use crate::controllers::settings_layout::{row_shape, RowShape};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, Id, Layout, Rect, Response, RichText, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
};

/// Space between a card's edge and what is in it.
const CARD_PADDING: Vec2 = vec2(14.0, 10.0);

/// Room for a row's words before their height is known: more than any row
/// uses, and finite, which egui requires of a rectangle to lay out in.
const MAX_ROW_TEXT_HEIGHT: f32 = 2000.0;

/// What a settings page needs to know about itself while it draws.
///
/// Copied out of the app struct before the page body runs, because every group
/// on the page takes a closure that borrows the app mutably - so the page's own
/// identity cannot be read from `self` inside one.
#[derive(Clone, Copy)]
pub(super) struct SettingsPageContext {
    pub(super) page: crate::controllers::settings_catalog::SettingsPage,
    /// The setting the search has just jumped to, marked for this visit.
    pub(super) focus: Option<&'static str>,
}

/// The Settings window's own spacing and text sizes: roomier than the toolbar
/// and lists of the main window, which have to be dense and this does not.
pub(super) fn settings_style(ui: &mut Ui) {
    let style = ui.style_mut();
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 4.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.combo_width = 120.0;
    style.spacing.slider_width = 150.0;
    // Descriptions are read, not glanced at.
    if let Some(small) = style.text_styles.get_mut(&egui::TextStyle::Small) {
        small.size = 11.5;
    }
    // A row's words are part of its switch: a click on them is a click, not
    // the start of a text selection.
    style.interaction.selectable_labels = false;
    let modern = skin(ui.ctx()).is_some();
    let style = ui.style_mut();
    let rounding = CornerRadius::same(if modern { look::CONTROL_RADIUS } else { 5 });
    let widgets = &mut style.visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = rounding;
    }
    // A scroll bar of its own beside the content, not one floating over it:
    // the cards span the page, and their right-hand edge would sit under it.
    style.spacing.scroll = egui::style::ScrollStyle::solid();
}

/// A card's fill: a step from the panel toward a button, so it reads as a
/// surface in every scheme, light or dark.
fn card_fill(visuals: &egui::Visuals) -> Color32 {
    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    let [r, g, b] = crate::controllers::theme_palette::mix(
        rgb(visuals.panel_fill),
        rgb(visuals.widgets.inactive.weak_bg_fill),
        0.28,
    );
    Color32::from_rgb(r, g, b)
}

fn card_frame(ui: &Ui) -> egui::Frame {
    let visuals = ui.visuals();
    if let Some(skin) = skin(ui.ctx()) {
        return egui::Frame::new()
            .fill(skin.raised)
            .corner_radius(CornerRadius::same(look::CARD_RADIUS))
            .stroke(Stroke::new(1.0_f32, skin.hairline));
    }
    egui::Frame::new()
        .fill(card_fill(visuals))
        .corner_radius(8.0)
        .stroke(Stroke::new(
            1.0_f32,
            visuals
                .widgets
                .noninteractive
                .bg_stroke
                .color
                .gamma_multiply(0.6),
        ))
}

/// A heading, a sentence, and a card holding `add`'s rows.
///
/// The sentence is looked up in
/// [`crate::controllers::settings_catalog::GROUPS`] by title, and every page is
/// drawn by a test, so a title missing there fails that test rather than
/// drawing a group with nothing to introduce it.
pub(super) fn settings_group<R>(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let blurb = crate::controllers::settings_catalog::group_blurb(ctx.page, title);
    debug_assert!(blurb.is_some(), "{title} is not a group on {:?}", ctx.page);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(match skin(ui.ctx()) {
            Some(_) => RichText::new(title).font(medium(14.0)),
            None => RichText::new(title).size(14.0).strong(),
        });
        if let Some(blurb) = blurb {
            ui.label(RichText::new(blurb).small().weak());
        }
    });
    ui.add_space(6.0);
    let inner = card_frame(ui)
        .show(ui, |ui| {
            // Full width, so every card ends where the page does rather than
            // where its longest row happens to.
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner;
    ui.add_space(20.0);
    inner
}

/// The line between two rows of a card; none above the first.
fn row_divider(ui: &Ui) {
    if ui.min_rect().height() < 1.0 {
        return;
    }
    let y = ui.cursor().top();
    let edge = ui.max_rect().x_range().shrink(CARD_PADDING.x);
    let color = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.painter()
        .hline(edge, y, Stroke::new(1.0_f32, color.gamma_multiply(0.5)));
}

/// What a row says under its title, when that is not the catalog's sentence.
#[derive(Clone, Copy)]
pub(super) enum RowDetail<'a> {
    Text(&'a str),
    /// Where something is on disk. Cut to the row, with the whole of it on
    /// hover: a path has no spaces to wrap at, and a long one used to widen
    /// the window past the screen's edges.
    Path(&'a str),
    /// What is wrong with the value, in the warning color.
    Problem(&'a str),
}

/// How a row differs from the plain one.
#[derive(Clone, Copy, Default)]
pub(super) struct RowOptions<'a> {
    pub(super) detail: Option<RowDetail<'a>>,
    /// Drawn faded, and not usable.
    pub(super) disabled: bool,
}

/// One setting: its title and sentence, and the control `add` draws.
pub(super) fn setting_row<R>(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row(ui, ctx, label, RowOptions::default(), false, add).1
}

/// [`setting_row`], with something about it changed.
pub(super) fn setting_row_with<R>(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    options: RowOptions<'_>,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row(ui, ctx, label, options, false, add).1
}

/// A setting that is on or off. A click anywhere on the row flips it. Returns
/// whether it changed.
pub(super) fn toggle_row(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    on: &mut bool,
) -> bool {
    toggle_row_with(ui, ctx, label, RowOptions::default(), on)
}

/// [`toggle_row`], with something about it changed.
pub(super) fn toggle_row_with(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    options: RowOptions<'_>,
    on: &mut bool,
) -> bool {
    let mut value = *on;
    let (clicked, switched) = row(ui, ctx, label, options, true, |ui| {
        toggle_ui(ui, &mut value, label).changed()
    });
    if clicked && !switched {
        value = !value;
    }
    let changed = value != *on;
    *on = value;
    changed
}

/// A setting picked from a short list. Returns whether it changed.
pub(super) fn choice_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    value: &mut T,
    all: &[T],
    name: impl Fn(T) -> &'static str,
) -> bool {
    setting_row(ui, ctx, label, |ui| choice_ui(ui, label, value, all, name))
}

/// A row's place on the page, and the widgets in it.
fn row<R>(
    ui: &mut Ui,
    ctx: SettingsPageContext,
    label: &'static str,
    options: RowOptions<'_>,
    clickable: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let entry = crate::controllers::settings_catalog::entry(ctx.page, label);
    debug_assert!(
        entry.is_some(),
        "{label} is not a setting on {:?}",
        ctx.page
    );
    row_divider(ui);
    let id = Id::new(("setting-row", ctx.page, label));
    // Marked by the search, and taken once per jump: only that frame scrolls
    // to the row and gives it the keyboard, so the page can still be scrolled
    // away from it while the mark stays.
    let found = ctx.focus == Some(label);
    let jumped = found
        && ui
            .ctx()
            .data_mut(|data| data.remove_temp::<bool>(SETTINGS_JUMP_PENDING.into()))
            == Some(true);
    let mark = ui.painter().add(Shape::Noop);

    let outer = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 0.0));
    let inner_width = (outer.width() - 2.0 * CARD_PADDING.x).max(1.0);
    let top = outer.top() + CARD_PADDING.y;
    let left = outer.left() + CARD_PADDING.x;
    // A control's size is known only once it is drawn, so the row is laid out
    // from the size it had last frame. The first frame is a guess, drawn
    // invisibly and corrected on the next.
    let size_id = id.with("control-size");
    let known: Option<Vec2> = ui.data(|data| data.get_temp(size_id));
    let control_size = known.unwrap_or(vec2(120.0, 26.0));
    let shape = row_shape(inner_width, control_size.x);
    let text_width = match shape {
        RowShape::Beside { text_width } => text_width,
        RowShape::Below => inner_width,
    };

    let mut text = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id.with("text"))
            .max_rect(Rect::from_min_size(
                pos2(left, top),
                vec2(text_width, MAX_ROW_TEXT_HEIGHT),
            ))
            .layout(Layout::top_down(Align::Min)),
    );
    if options.disabled {
        text.disable();
    }
    text.spacing_mut().item_spacing.y = 2.0;
    // Only words here: the title's line is as tall as they are, not as tall
    // as a button.
    text.spacing_mut().interact_size.y = 0.0;
    text.horizontal_wrapped(|ui| {
        let title = ui.label(RichText::new(label).strong());
        // The found row's title takes the keyboard, so the next Tab is its
        // control. Only that one title is a Tab stop, and only while marked.
        let heading = ui.interact(
            title.rect,
            id.with("title"),
            if found {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            },
        );
        heading.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label));
        if jumped {
            heading.request_focus();
        }
        if let Some(shortcut) = entry.and_then(|entry| entry.shortcut) {
            ui.label(RichText::new(shortcut).small().weak());
        }
    });
    match options.detail {
        Some(RowDetail::Text(detail)) => {
            text.label(RichText::new(detail).small().weak());
        }
        Some(RowDetail::Path(path)) => {
            text.add(egui::Label::new(RichText::new(path).small().monospace().weak()).truncate())
                .on_hover_text(path);
        }
        Some(RowDetail::Problem(problem)) => {
            let color = text.visuals().warn_fg_color;
            text.label(RichText::new(problem).small().color(color));
        }
        None => {
            if let Some(entry) = entry {
                text.label(RichText::new(entry.blurb).small().weak());
            }
        }
    }
    let text_height = text.min_rect().height();

    // Given the row's whole width whichever shape it is, so that a control
    // which fills the room it is offered measures its own size, not the
    // size it was guessed at.
    let (control_rect, bottom) = match shape {
        RowShape::Beside { .. } => {
            let height = text_height.max(control_size.y);
            (
                Rect::from_min_size(
                    pos2(
                        left + inner_width - control_size.x,
                        top + (height - control_size.y) / 2.0,
                    ),
                    vec2(inner_width, control_size.y),
                ),
                top + height,
            )
        }
        RowShape::Below => (
            Rect::from_min_size(
                pos2(left, top + text_height + 8.0),
                vec2(inner_width, control_size.y),
            ),
            top + text_height + 8.0 + control_size.y,
        ),
    };
    let row_rect = Rect::from_min_max(outer.min, pos2(outer.right(), bottom + CARD_PADDING.y));

    // Under the control, so the control keeps its own clicks; never a Tab
    // stop, since the control is one already.
    let clicked = clickable && !options.disabled && {
        let response = ui.interact(row_rect, id.with("row"), Sense::CLICK);
        if response.hovered() {
            let fill = ui.visuals().widgets.hovered.weak_bg_fill;
            ui.painter().set(
                mark,
                Shape::rect_filled(row_rect.shrink(1.0), 7.0, fill.gamma_multiply(0.25)),
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        response.clicked()
    };

    let mut control = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id.with("control"))
            .max_rect(control_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    control.spacing_mut().item_spacing = vec2(8.0, 6.0);
    if options.disabled {
        control.disable();
    }
    if known.is_none() {
        control.set_invisible();
    }
    let result = add(&mut control);
    let drawn = control.min_rect().size();
    if known.is_none_or(|size| (size - drawn).abs().max_elem() > 0.5) {
        ui.data_mut(|data| data.insert_temp(size_id, drawn));
        ui.ctx().request_repaint();
    }

    if found {
        let accent = ui.visuals().selection.stroke.color;
        ui.painter().set(
            mark,
            Shape::rect_stroke(
                row_rect.shrink(2.0),
                6.0,
                Stroke::new(1.5_f32, accent),
                StrokeKind::Middle,
            ),
        );
    }
    let placed = ui.allocate_rect(row_rect, Sense::hover());
    if jumped {
        placed.scroll_to_me(Some(Align::Center));
    }
    (clicked, result)
}

/// More of the setting above it: a gallery or a form, in the same card.
pub(super) fn setting_body<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: CARD_PADDING.x as i8,
            right: CARD_PADDING.x as i8,
            top: 2,
            bottom: 14,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            add(ui)
        })
        .inner
}

/// An item in a card that is not a setting - one snippet, one profile, one
/// scheme: its name, what it is, and what can be done with it.
pub(super) fn item_row<R>(
    ui: &mut Ui,
    name: &str,
    detail: impl FnOnce(&mut Ui),
    actions: impl FnOnce(&mut Ui) -> R,
) -> R {
    row_divider(ui);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(CARD_PADDING.x as i8, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
            // The buttons first, from the right, so a long name is what gives
            // way and never pushes them off the card.
            let size = vec2(ui.available_width(), 34.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                let result = actions(ui);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                    detail(ui);
                });
                result
            })
            .inner
        })
        .inner
}

/// A scheme's main colors in a row, as a preview small enough for a list.
pub(super) fn swatches_ui(ui: &mut Ui, colors: &[[u8; 3]]) {
    let side = 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(side * colors.len() as f32, side), Sense::hover());
    for (index, [r, g, b]) in colors.iter().enumerate() {
        let at = Rect::from_min_size(rect.min + vec2(side * index as f32, 0.0), vec2(side, side));
        ui.painter()
            .rect_filled(at, 0.0, Color32::from_rgb(*r, *g, *b));
    }
    let outline = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter()
        .rect_stroke(rect, 2.0, outline, StrokeKind::Middle);
}

/// The button that opens and closes a gallery or a form under its row.
/// One is open at a time, so opening the next one puts the last away. Returns
/// whether it was opened just now.
pub(super) fn drawer_button(
    ui: &mut Ui,
    open: &mut Option<SettingsDrawer>,
    drawer: SettingsDrawer,
    text: &str,
) -> bool {
    let is_open = *open == Some(drawer);
    let caret = if is_open {
        egui_phosphor::regular::CARET_UP
    } else {
        egui_phosphor::regular::CARET_DOWN
    };
    let clicked = ui.button(format!("{text}  {caret}")).clicked();
    if clicked {
        *open = (!is_open).then_some(drawer);
    }
    clicked && !is_open
}

/// One page in the list down the window's left-hand side.
pub(super) fn nav_item(
    ui: &mut Ui,
    icon: &str,
    label: &str,
    selected: bool,
    named: bool,
) -> Response {
    let size = vec2(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // The glyph is decorative; the name is the accessible label.
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let painter = ui.painter();
        let color = if let Some(skin) = skin(ui.ctx()) {
            let (fill, color) = match (selected, response.hovered()) {
                (true, _) => (skin.control_hover, skin.text),
                (false, true) => (skin.control, skin.text),
                (false, false) => (Color32::TRANSPARENT, skin.weak),
            };
            painter.rect_filled(rect, 6.0, fill);
            color
        } else if selected {
            painter.rect_filled(rect, 6.0, visuals.selection.bg_fill);
            visuals.selection.stroke.color
        } else {
            if response.hovered() {
                let fill = visuals.widgets.hovered.weak_bg_fill.gamma_multiply(0.6);
                painter.rect_filled(rect, 6.0, fill);
            }
            visuals.text_color()
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        if named {
            painter.text(
                pos2(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                icon,
                egui::FontId::proportional(16.0),
                color,
            );
            painter.text(
                pos2(rect.left() + 38.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font,
                color,
            );
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(17.0),
                color,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.shrink(1.0),
                6.0,
                Stroke::new(1.5_f32, visuals.selection.stroke.color),
                StrokeKind::Middle,
            );
        }
    }
    if named {
        response
    } else {
        response.on_hover_text(label)
    }
}

/// The page list's own shade, a step from the panel toward a text field.
pub(super) fn nav_fill(ctx: &egui::Context, visuals: &egui::Visuals) -> Color32 {
    if let Some(skin) = skin(ctx) {
        return skin.side;
    }
    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    let [r, g, b] = crate::controllers::theme_palette::mix(
        rgb(visuals.panel_fill),
        rgb(visuals.extreme_bg_color),
        0.4,
    );
    Color32::from_rgb(r, g, b)
}

/// An on/off switch. Drawn from the knob's side as well as the fill, so its
/// state does not rest on telling two colors apart.
pub(super) fn toggle_ui(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *on, label));
    if ui.is_rect_visible(rect) {
        let slide = ui.ctx().animate_bool(response.id, *on);
        let visuals = ui.visuals();
        let radius = rect.height() / 2.0;
        let (fill, knob, edge) = if let Some(skin) = skin(ui.ctx()) {
            let fill = if *on { skin.accent } else { skin.track };
            let knob = match (*on, visuals.dark_mode) {
                (true, _) => on_accent(&skin),
                (false, true) => skin.text,
                (false, false) => skin.base,
            };
            (fill, knob, fill)
        } else if *on {
            (
                visuals.selection.bg_fill,
                visuals.selection.stroke.color,
                visuals.selection.stroke.color,
            )
        } else {
            (
                visuals.extreme_bg_color,
                visuals.text_color(),
                visuals.weak_text_color(),
            )
        };
        let painter = ui.painter();
        painter.rect(
            rect.shrink(0.5),
            radius,
            fill,
            Stroke::new(1.0_f32, edge),
            StrokeKind::Middle,
        );
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), slide);
        painter.circle_filled(pos2(x, rect.center().y), radius - 4.5, knob);
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.5),
                radius + 2.5,
                Stroke::new(1.5_f32, visuals.selection.stroke.color),
                StrokeKind::Middle,
            );
        }
    }
    response
}

/// A dropdown over `all`, which Up and Down also step while it has the
/// keyboard. Returns whether the choice changed.
pub(super) fn choice_ui<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    all: &[T],
    name: impl Fn(T) -> &'static str,
) -> bool {
    let names: Vec<&str> = all.iter().map(|option| name(*option)).collect();
    let at = all.iter().position(|option| option == value);
    match pick_ui(ui, label, name(*value), &names, at) {
        Some(picked) => {
            *value = all[picked];
            true
        }
        None => false,
    }
}

/// The dropdown under [`choice_ui`], for a list known only at run time.
/// Returns the index picked, when that is a change.
pub(super) fn pick_ui(
    ui: &mut Ui,
    label: &str,
    shown: &str,
    names: &[impl AsRef<str>],
    at: Option<usize>,
) -> Option<usize> {
    let mut picked = None;
    let combo = egui::ComboBox::from_id_salt(("settings-choice", label))
        .selected_text(shown)
        // The caret every other button here opens with. egui's own is a solid
        // triangle that also points up where the list opens upward, which
        // from one row to the next reads as a different control.
        .icon(|ui, rect, visuals, _| {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::CARET_DOWN,
                egui::TextStyle::Button.resolve(ui.style()),
                visuals.text_color(),
            );
        })
        .show_ui(ui, |ui| {
            for (index, name) in names.iter().enumerate() {
                if ui
                    .selectable_label(at == Some(index), name.as_ref())
                    .clicked()
                {
                    picked = Some(index);
                }
            }
        });
    // The setting's name first: "Bell, Visual flash" rather than a bare value.
    combo.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(WidgetType::ComboBox, true, label);
        info.current_text_value = Some(shown.to_string());
        info
    });
    combo_arrow_keys(&combo.response, at, names.len())
        .or(picked)
        .filter(|index| Some(*index) != at)
}

/// A number with a button on each side of it. It can also be dragged, or
/// clicked and typed. Returns whether it changed.
pub(super) fn stepper_ui<N: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    step: f64,
    suffix: &str,
) -> bool {
    let (low, high) = (range.start().to_f64(), range.end().to_f64());
    let before = value.to_f64();
    let mut after = before;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut button = |ui: &mut Ui, sign: &str, name: &str, to: f64, usable: bool| {
            let response =
                ui.add_enabled(usable, egui::Button::new(sign).min_size(vec2(26.0, 26.0)));
            response.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, usable, format!("{label}: {name}"))
            });
            if response.clicked() {
                after = to;
            }
        };
        button(
            ui,
            "\u{2212}",
            "less",
            (before - step).max(low),
            before > low,
        );
        let mut typed = *value;
        let field = ui.add(
            egui::DragValue::new(&mut typed)
                .speed(step / 10.0)
                .range(range)
                .max_decimals(0)
                .suffix(suffix),
        );
        button(ui, "+", "more", (before + step).min(high), before < high);
        if field.changed() {
            after = typed.to_f64();
        }
    });
    if after != before {
        *value = N::from_f64(after);
    }
    after != before
}

/// One search result: the setting, where it is, and what it does. `reached`
/// marks the one Enter opens.
pub(super) fn settings_result_ui(
    ui: &mut Ui,
    entry: &crate::controllers::settings_catalog::SettingEntry,
    reached: bool,
) -> Response {
    let shown = card_frame(ui)
        .inner_margin(egui::Margin::symmetric(CARD_PADDING.x as i8, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(entry.label).strong());
                let place = crate::controllers::settings_catalog::location(entry);
                ui.label(RichText::new(place).small().weak());
            });
            ui.label(RichText::new(entry.blurb).small().weak());
        });
    let response = shown.response.interact(Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, reached, entry.label)
    });
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if reached || response.has_focus() || response.hovered() {
        let stroke = if reached || response.has_focus() {
            Stroke::new(1.5_f32, ui.visuals().selection.stroke.color)
        } else {
            ui.visuals().widgets.hovered.bg_stroke
        };
        ui.painter()
            .rect_stroke(response.rect, 8.0, stroke, StrokeKind::Middle);
    }
    if reached {
        response.scroll_to_me(None);
    }
    ui.add_space(2.0);
    response
}

/// A form's labels and fields, in two columns.
pub(super) fn settings_form(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([14.0, 8.0])
        .show(ui, add);
}

/// A form's text field, all of one width.
pub(super) fn form_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(vec2(8.0, 5.0))
            .desired_width(260.0),
    )
}
