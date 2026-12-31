//! The activity rail: one vertical tab per sidebar mode, edge to edge.
//!
//! Drawn as tabs rather than buttons: each spans the rail's
//! full width, names its mode in rotated text under its icon, and the selected
//! one is painted in the sidebar's own colour so it runs into the pane it
//! opened. The rail behind the others is a shade darker, which is what makes
//! the selected tab read as attached.

use super::*;

/// The rail's width: an icon and one line of rotated text.
pub(super) const RAIL_WIDTH: f32 = 30.0;

/// The rail's background: the panel colour, a shade darker.
pub(super) fn rail_fill(visuals: &eframe::egui::Visuals) -> eframe::egui::Color32 {
    let base = visuals.panel_fill;
    let keep = if visuals.dark_mode { 0.72 } else { 0.90 };
    let shade = |channel: u8| (f32::from(channel) * keep) as u8;
    eframe::egui::Color32::from_rgb(shade(base.r()), shade(base.g()), shade(base.b()))
}

/// The rail's width in the look that is on.
pub(super) fn rail_width(ctx: &eframe::egui::Context) -> f32 {
    match skin(ctx) {
        Some(_) => crate::controllers::look::RAIL_WIDTH,
        None => RAIL_WIDTH,
    }
}

/// A rail tab in the modern look: the mode's icon on a square, which steps
/// forward for the one that is open. The mode's name is its tooltip.
fn rail_button(
    ui: &mut eframe::egui::Ui,
    skin: &Skin,
    mode: SidebarMode,
    selected: bool,
) -> eframe::egui::Response {
    use crate::controllers::look::{CONTROL_RADIUS, RAIL_BUTTON};
    use eframe::egui::{vec2, Align2, Color32, FontId, Rect, Sense};

    let size = vec2(ui.available_width(), RAIL_BUTTON);
    let (row, response) = ui.allocate_exact_size(size, Sense::click());
    let rect = Rect::from_center_size(row.center(), vec2(RAIL_BUTTON, RAIL_BUTTON));
    let (fill, icon) = if selected {
        (skin.control_hover, skin.text)
    } else if response.hovered() {
        (skin.control, skin.text)
    } else {
        (Color32::TRANSPARENT, skin.weak)
    };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        mode.rail_icon(),
        FontId::proportional(18.0),
        icon,
    );
    focus_ring(ui, &response.clone().with_new_rect(rect), skin);
    response
}

/// Draw one rail tab and return its response.
///
/// Where gradients are on, the selected tab samples the sidebar's gradient
/// over the panel's height, so the two meet without a seam.
pub(super) fn rail_tab(
    ui: &mut eframe::egui::Ui,
    mode: SidebarMode,
    selected: bool,
    gradients: bool,
) -> eframe::egui::Response {
    use eframe::egui::{Color32, FontId, Sense, Stroke, Vec2};

    if let Some(skin) = skin(ui.ctx()) {
        return rail_button(ui, &skin, mode, selected);
    }
    let width = ui.available_width();
    let (icon, label) = ui.fonts_mut(|fonts| {
        (
            fonts.layout_no_wrap(
                mode.rail_icon().to_string(),
                FontId::proportional(16.0),
                Color32::PLACEHOLDER,
            ),
            fonts.layout_no_wrap(
                mode.label().to_string(),
                FontId::proportional(12.5),
                Color32::PLACEHOLDER,
            ),
        )
    });
    let (pad, gap) = (9.0, 6.0);
    let height = pad + icon.size().y + gap + label.size().x + pad;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals().clone();
    let painter = ui.painter();
    if selected {
        if gradients {
            // The sidebar's gradient spans the window's panel height; sample
            // it at this tab's top and bottom so the seam disappears.
            let span = ui.max_rect().expand2(PANEL_INNER_MARGIN);
            let (top, bottom) =
                gradient_stops(visuals.panel_fill, visuals.dark_mode, GRADIENT_STRENGTH);
            let at = |y: f32| {
                let t = ((y - span.top()) / span.height().max(1.0)).clamp(0.0, 1.0);
                lerp_color(top, bottom, t)
            };
            paint_vertical_gradient(painter, rect, at(rect.top()), at(rect.bottom()));
        } else {
            painter.rect_filled(rect, 0.0, visuals.panel_fill);
        }
        // A thin accent on the outer edge says which one, as the toolbar's
        // selected buttons do.
        painter.vline(
            rect.left() + 1.0,
            rect.y_range(),
            Stroke::new(2.0_f32, visuals.selection.bg_fill),
        );
    } else if response.hovered() {
        painter.rect_filled(
            rect,
            0.0,
            visuals.widgets.hovered.weak_bg_fill.gamma_multiply(0.6),
        );
    }
    let color = if selected {
        visuals.strong_text_color()
    } else if response.hovered() {
        visuals.text_color()
    } else {
        visuals.text_color().gamma_multiply(0.7)
    };
    let icon_pos = eframe::egui::pos2(rect.center().x - icon.size().x / 2.0, rect.top() + pad);
    painter.galley(icon_pos, icon.clone(), color);
    // Rotated a quarter turn clockwise, so it reads top to bottom. The
    // rotation turns about the galley's top-left corner, which then sits on
    // the right edge of the text column.
    let label_top = icon_pos.y + icon.size().y + gap;
    let label_pos = eframe::egui::pos2(rect.center().x + label.size().y / 2.0, label_top);
    painter.add(
        eframe::egui::epaint::TextShape::new(label_pos, label, color)
            .with_angle(std::f32::consts::FRAC_PI_2),
    );
    response
}

fn lerp_color(a: eframe::egui::Color32, b: eframe::egui::Color32, t: f32) -> eframe::egui::Color32 {
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    eframe::egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
