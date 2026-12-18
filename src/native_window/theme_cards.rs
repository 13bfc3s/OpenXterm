//! Theme gallery cards and settings groups.

use super::*;

/// A theme gallery card's footprint. Wide enough for a two-word scheme name at
/// the default text size, short enough that four fit across the Settings
/// pop-over.
pub const THEME_CARD_SIZE: [f32; 2] = [166.0, 84.0];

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
) -> eframe::egui::Response {
    use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Rect, Rounding, Sense, Stroke};

    let [width, height] = THEME_CARD_SIZE;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let at = |index: usize| card.swatches.get(index).copied().unwrap_or([0, 0, 0]);
    let painter = ui.painter().with_clip_rect(rect);
    let rounding = Rounding::same(6.0_f32);
    let preview = Rect::from_min_size(rect.min, vec2(width, 50.0));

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
            painter.rect_filled(widget, Rounding::same(4.0_f32), color(at(2)));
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
                    Rounding::same(1.5_f32),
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
        FontId::proportional(12.0),
        text_color,
    );
    if let Some(author) = &card.author {
        painter.text(
            pos2(rect.min.x + 2.0, preview.max.y + 19.0),
            Align2::LEFT_TOP,
            format!("by {author}"),
            FontId::proportional(10.0),
            weak_color,
        );
    } else if card.custom {
        painter.text(
            pos2(rect.min.x + 2.0, preview.max.y + 19.0),
            Align2::LEFT_TOP,
            "yours",
            FontId::proportional(10.0),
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
    painter.rect_stroke(preview, rounding, stroke);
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
    use crate::controllers::theme_gallery::{filter, result_summary, sections, Tone};
    use eframe::egui::RichText;

    ui.horizontal(|ui| {
        ui.label(egui_phosphor::regular::MAGNIFYING_GLASS);
        ui.add(
            eframe::egui::TextEdit::singleline(query)
                .hint_text("name or author\u{2026}")
                .desired_width(150.0),
        );
        if !query.is_empty() && ui.small_button("Clear").clicked() {
            query.clear();
        }
        ui.separator();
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
    });
    let shown = filter(cards, query, *tone);
    ui.label(
        RichText::new(result_summary(cards.len(), shown.len(), query, *tone, noun))
            .small()
            .weak(),
    );
    ui.add_space(4.0);

    let mut picked = None;
    eframe::egui::ScrollArea::vertical()
        .max_height(250.0)
        .auto_shrink([false, true])
        // Keyed by which gallery this is, not by its noun: two galleries with
        // the same id would share a scroll position, and egui resolves an id
        // clash silently.
        .id_source(match kind {
            ThemeCardKind::Chrome => "theme-gallery-chrome",
            ThemeCardKind::Terminal => "theme-gallery-terminal",
        })
        .show(ui, |ui| {
            for (section, bucket) in sections(&shown) {
                ui.label(RichText::new(section).small().strong().weak());
                ui.horizontal_wrapped(|ui| {
                    for card in bucket {
                        let selected = selected_key == Some(card.key.as_str());
                        if theme_card_ui(ui, card, selected, kind).clicked() {
                            picked = Some(card.key.clone());
                        }
                    }
                });
                ui.add_space(6.0);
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
    use eframe::egui::Color32;

    let color = if reading.grade.passes_body_text() {
        ui.visuals().weak_text_color()
    } else {
        Color32::from_rgb(230, 160, 60)
    };
    ui.colored_label(color, reading.summary())
        .on_hover_text(reading.grade.advice());
}

/// What a settings page needs to know about itself while it draws.
///
/// Copied out of the app struct before the page body runs, because every group
/// on the page takes a closure that borrows the app mutably - so the page's own
/// identity cannot be read from `self` inside one.
#[derive(Clone, Copy)]
pub(super) struct SettingsPageContext {
    pub(super) page: crate::controllers::settings_catalog::SettingsPage,
    /// A group the search has just jumped to, outlined for this visit.
    pub(super) focus: Option<&'static str>,
}

/// A labeled group of related settings: a caption, a line of context, and a
/// bordered frame.
///
/// This is the unit each settings page is built from, so a page reads as a few
/// introduced groups rather than one undifferentiated column of rows.
///
/// The caption's sentence is looked up in
/// [`crate::controllers::settings_catalog::GROUPS`] by title. A title with no
/// entry there draws no sentence at all rather than a blank line that would
/// read as a rendering fault - which is also the failure mode of a typo, so the
/// two lists are worth diffing after renaming a group:
///
/// ```sh
/// grep -o 'settings_group(ui, ctx, "[^"]*"' -r src/native_window/ | sed 's/.*"\(.*\)"/\1/' | sort
/// grep -o 'title: "[^"]*"' src/controllers/settings_catalog.rs | sed 's/title: "\(.*\)"/\1/' | sort
/// ```
///
/// The catalog side is held together by tests (every setting's group exists,
/// every group has a setting); this last hop cannot be, because the titles the
/// shell draws are literals in a draw path no test can enter.
pub(super) fn settings_group<R>(
    ui: &mut eframe::egui::Ui,
    ctx: SettingsPageContext,
    title: &str,
    add: impl FnOnce(&mut eframe::egui::Ui) -> R,
) -> R {
    use eframe::egui::{Frame, RichText, Stroke};

    let focused = ctx.focus == Some(title);
    // Taken once per jump from the search: the group is scrolled to and
    // given the keyboard on that frame only.
    let jumped = focused
        && ui
            .ctx()
            .data_mut(|data| data.remove_temp::<bool>(SETTINGS_JUMP_PENDING.into()))
            == Some(true);
    ui.horizontal(|ui| {
        // The found group's heading takes the keyboard, so the next Tab is
        // its first setting; the jump used to leave focus on the cleared
        // search field's old place, and Tab went somewhere off screen. Only
        // that one heading is a Tab stop, and only while it is outlined.
        let label = ui.label(RichText::new(title).strong());
        // By the title, not egui's running count: the jump frame also draws
        // the search results, so a counted id changes on the next frame and
        // the focus pointed at a widget that was no longer there.
        let heading = ui.interact(
            label.rect,
            eframe::egui::Id::new(("settings-group-heading", title)),
            if focused {
                eframe::egui::Sense::focusable_noninteractive()
            } else {
                eframe::egui::Sense::hover()
            },
        );
        heading.widget_info(|| {
            eframe::egui::WidgetInfo::labeled(eframe::egui::WidgetType::Label, true, title)
        });
        if jumped {
            heading.request_focus();
        }
        if heading.has_focus() {
            ui.painter()
                .rect_stroke(heading.rect.expand(2.0), 2.0, ui.visuals().selection.stroke);
        }
        if focused {
            // Names why this one group is outlined, so the highlight reads as
            // an answer to the search rather than as a selection the user made.
            ui.label(RichText::new("\u{25c0} from search").small().weak());
        }
    });
    if let Some(blurb) = crate::controllers::settings_catalog::group_blurb(ctx.page, title) {
        ui.label(RichText::new(blurb).small().weak());
    }
    let mut frame = Frame::group(ui.style());
    if focused {
        frame = frame.stroke(Stroke::new(1.5_f32, ui.visuals().selection.stroke.color));
    }
    // Full width, so every group lines up with the page rather than ending
    // where its widest line of text does.
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    // Brought into view once per jump from the search, not every frame, so
    // the page can still be scrolled away from it while the outline stays.
    if jumped {
        shown.response.scroll_to_me(Some(eframe::egui::Align::TOP));
    }
    ui.add_space(10.0);
    shown.inner
}
