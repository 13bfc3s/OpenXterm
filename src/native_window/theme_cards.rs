//! Theme gallery cards.

use super::*;

/// The picture's height on a theme gallery card. The card is as wide as the
/// gallery's columns make it.
const CARD_PREVIEW_HEIGHT: f32 = 50.0;

/// How a card previews its scheme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeCardKind {
    /// Five chrome surfaces, drawn as a miniature of the window: a panel band,
    /// a widget, the accent, and text.
    Chrome,
    /// A terminal background carrying its sixteen ANSI slots and a line of
    /// sample text in the scheme's foreground.
    Terminal,
}

/// Paint one gallery card and return its response.
///
/// Painted rather than composed from widgets: the card is a picture of a
/// palette, and every pixel in it has to be one of the scheme's own colors
/// rather than the current theme's. A `Frame` full of `Label`s would inherit
/// the running theme's text color, which is the one thing a preview must not
/// do.
pub(super) fn theme_card_ui(
    ui: &mut eframe::egui::Ui,
    card: &crate::controllers::theme_gallery::ThemeCard,
    selected: bool,
    kind: ThemeCardKind,
    [width, height]: [f32; 2],
) -> eframe::egui::Response {
    use eframe::egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke};

    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let at = |index: usize| card.swatches.get(index).copied().unwrap_or([0, 0, 0]);
    let painter = ui.painter().with_clip_rect(rect);
    let rounding = CornerRadius::same(6);
    let preview = Rect::from_min_size(rect.min, vec2(width, CARD_PREVIEW_HEIGHT));

    painter.rect_filled(preview, rounding, color(at(0)));
    match kind {
        ThemeCardKind::Chrome => {
            // A panel band across the top, a widget pill, the accent, and the
            // text color - in the same arrangement the real window has them.
            let band = Rect::from_min_size(preview.min, vec2(width, 13.0));
            painter.rect_filled(band, rounding, color(at(1)));
            let widget = Rect::from_min_size(
                pos2(preview.min.x + 9.0, band.max.y + 9.0),
                vec2(52.0, 15.0),
            );
            painter.rect_filled(widget, CornerRadius::same(4), color(at(2)));
            painter.circle_filled(
                pos2(widget.max.x + 16.0, widget.center().y),
                6.0,
                color(at(3)),
            );
            painter.text(
                pos2(widget.max.x + 30.0, widget.center().y),
                Align2::LEFT_CENTER,
                "Aa",
                FontId::proportional(13.0),
                color(at(4)),
            );
        }
        ThemeCardKind::Terminal => {
            // The sixteen slots, because the palette is what an application
            // will actually pick its colors out of.
            let cell = 8.0_f32;
            let gap = 1.5_f32;
            for slot in 0..16 {
                let row = (slot / 8) as f32;
                let column = (slot % 8) as f32;
                let min = pos2(
                    preview.min.x + 9.0 + column * (cell + gap),
                    preview.min.y + 8.0 + row * (cell + gap),
                );
                painter.rect_filled(
                    Rect::from_min_size(min, vec2(cell, cell)),
                    CornerRadius::same(2),
                    color(at(TERMINAL_CARD_ANSI + slot)),
                );
            }
            painter.text(
                pos2(preview.min.x + 9.0, preview.max.y - 11.0),
                Align2::LEFT_CENTER,
                "user@host:~$",
                FontId::monospace(10.0),
                color(at(TERMINAL_CARD_FOREGROUND)),
            );
        }
    }

    // The name is drawn in the *running* theme's text color, not the card's:
    // it is a label in this window, and a scheme whose foreground happens to
    // match the gallery background must still be selectable by name.
    let text_color = ui.visuals().text_color();
    let weak_color = ui.visuals().weak_text_color();
    painter.text(
        pos2(rect.min.x + 2.0, preview.max.y + 4.0),
        Align2::LEFT_TOP,
        &card.label,
        FontId::proportional(12.5),
        text_color,
    );
    if let Some(author) = &card.author {
        painter.text(
            pos2(rect.min.x + 2.0, preview.max.y + 19.0),
            Align2::LEFT_TOP,
            format!("by {author}"),
            FontId::proportional(11.0),
            weak_color,
        );
    } else if card.custom {
        painter.text(
            pos2(rect.min.x + 2.0, preview.max.y + 19.0),
            Align2::LEFT_TOP,
            "yours",
            FontId::proportional(11.0),
            weak_color,
        );
    }

    let stroke = if selected {
        Stroke::new(2.0_f32, ui.visuals().selection.stroke.color)
    } else if response.hovered() {
        Stroke::new(1.0_f32, ui.visuals().widgets.hovered.bg_stroke.color)
    } else {
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color)
    };
    painter.rect_stroke(preview, rounding, stroke, eframe::egui::StrokeKind::Middle);
    if response.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    // The picture is decorative; the name and the author are the label.
    let accessible = match (&card.author, card.custom) {
        (Some(author), _) => format!("{} by {author}", card.label),
        (None, true) => format!("{}, your scheme", card.label),
        (None, false) => card.label.clone(),
    };
    response.widget_info(|| {
        eframe::egui::WidgetInfo::selected(
            eframe::egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            accessible.clone(),
        )
    });
    response
}

/// A filterable gallery of scheme cards. Returns the key of a card that was
/// clicked this frame.
///
/// This replaced a combo box listing thirty-odd names. A name is not a preview,
/// and a flat list of thirty is not a menu: `Dawn` and `Mostly Bright` sound
/// alike and only one of them is light, and nothing short of selecting a scheme
/// and looking at the window told you which. The filter box and the lightness
/// filter are what make the set navigable; the summary line under them is what
/// makes an empty result legible rather than looking like a failure.
pub(super) fn theme_gallery_ui(
    ui: &mut eframe::egui::Ui,
    cards: &[crate::controllers::theme_gallery::ThemeCard],
    selected_key: Option<&str>,
    query: &mut String,
    tone: &mut crate::controllers::theme_gallery::Tone,
    noun: &str,
    kind: ThemeCardKind,
) -> Option<String> {
    use crate::controllers::settings_layout::{card_columns, CARD_GAP};
    use crate::controllers::theme_gallery::{filter, result_summary, sections, Tone};
    use eframe::egui::{vec2, RichText};

    ui.horizontal_wrapped(|ui| {
        ui.add(
            eframe::egui::TextEdit::singleline(query)
                .hint_text(format!(
                    "{}  Name or author",
                    egui_phosphor::regular::MAGNIFYING_GLASS
                ))
                .margin(vec2(8.0, 5.0))
                .desired_width(170.0),
        );
        for option in Tone::ALL {
            if ui
                .selectable_label(*tone == option, option.label())
                .on_hover_text(match option {
                    Tone::Any => "Every scheme",
                    Tone::Dark => "Light text on a dark background",
                    Tone::Light => "Dark text on a light background",
                })
                .clicked()
            {
                *tone = option;
            }
        }
        if !query.is_empty() && ui.button("Clear").clicked() {
            query.clear();
        }
    });
    let shown = filter(cards, query, *tone);
    ui.label(
        RichText::new(result_summary(cards.len(), shown.len(), query, *tone, noun))
            .small()
            .weak(),
    );
    ui.add_space(4.0);

    // Laid out in full, scrolled by the page. The gallery used to scroll on
    // its own inside the page, so the wheel moved one or the other depending
    // on where the pointer happened to be.
    let (columns, card_width) = card_columns(ui.available_width());
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(CARD_GAP, 8.0);
        for (section, bucket) in sections(&shown) {
            ui.label(RichText::new(section).small().strong());
            // Room for a second line only where a card has one.
            let two_lines = bucket
                .iter()
                .any(|card| card.author.is_some() || card.custom);
            let height = CARD_PREVIEW_HEIGHT + if two_lines { 36.0 } else { 21.0 };
            for line in bucket.chunks(columns) {
                ui.horizontal(|ui| {
                    for card in line {
                        let selected = selected_key == Some(card.key.as_str());
                        let size = [card_width, height];
                        if theme_card_ui(ui, card, selected, kind, size).clicked() {
                            picked = Some(card.key.clone());
                        }
                    }
                });
            }
            ui.add_space(4.0);
        }
    });
    picked
}

/// A contrast reading, colored by its verdict.
///
/// The color is the point: a number alone leaves the user to know that 4.5 is
/// the threshold and 4.4 is not. Anything below AA is drawn in the warning
/// amber this codebase already uses for a bad settings value.
pub(super) fn contrast_reading_ui(
    ui: &mut eframe::egui::Ui,
    reading: &crate::controllers::theme_palette::ContrastReading,
) {
    let color = if reading.grade.passes_body_text() {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().warn_fg_color
    };
    ui.colored_label(color, reading.summary())
        .on_hover_text(reading.grade.advice());
}

/// How readable a window scheme is, surface by surface, and what to make of
/// the weakest one when it falls short.
pub(super) fn chrome_contrast_ui(
    ui: &mut eframe::egui::Ui,
    title: &str,
    palette: &crate::controllers::theme_palette::ChromePalette,
) {
    use crate::controllers::theme_palette::{chrome_contrast, weakest};
    use eframe::egui::RichText;

    let readings = chrome_contrast(palette);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(title).strong());
        for reading in &readings {
            contrast_reading_ui(ui, reading);
        }
    });
    if let Some(worst) = weakest(&readings).filter(|worst| !worst.grade.passes_body_text()) {
        ui.label(RichText::new(worst.grade.advice()).small().weak());
    }
}

/// How readable a terminal scheme is, after `lead`.
pub(super) fn terminal_contrast_ui(
    ui: &mut eframe::egui::Ui,
    report: &crate::controllers::theme_palette::TerminalContrast,
    lead: &str,
) {
    let color = if report.text_grade.passes_body_text() {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().warn_fg_color
    };
    ui.colored_label(color, format!("{lead}{}", report.summary()))
        .on_hover_text(format!(
            "{} A slot listed as low contrast is under 3:1 against this scheme's \
             background - slot 0 usually is, by design.",
            report.text_grade.advice()
        ));
}
