//! A split pane's own tab: its number, title, menu, unbind button and the
//! "muted" mark, worn on top of the pane's border.

use super::*;

/// A request from a pane tab's controls, for the pane it is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PaneTabRequest {
    /// Show this tab (by index in the tab strip) in the pane.
    Bind(usize),
    /// Start a local shell in the pane.
    Spawn,
    /// Exclude the pane from the broadcast (`true`) or include it again.
    Exclude(bool),
    /// Zoom the pane, or restore the layout.
    Maximize,
    /// Stop showing the pane's terminal here; the session goes on as a tab.
    Unbind,
    /// End the session running in the pane.
    Close,
}

/// What a pane tab shows.
pub(super) struct PaneTabInput<'a> {
    pub(super) pane_index: usize,
    pub(super) pane_title: &'a str,
    pub(super) chrome: eframe::egui::Color32,
    pub(super) is_split: bool,
    /// Every other single-pane tab, as `(tab index, label)`.
    pub(super) pickable: &'a [(usize, String)],
    pub(super) tab_broadcast: bool,
    /// The pane shows a terminal rather than standing blank.
    pub(super) has_slot: bool,
    pub(super) broadcast_excluded: bool,
    pub(super) pane_count: usize,
    pub(super) maximize_active: bool,
}

/// Draw the pane tab; return its response and what its controls asked for.
pub(super) fn pane_tab(
    ui: &mut eframe::egui::Ui,
    input: PaneTabInput<'_>,
) -> (eframe::egui::Response, Vec<PaneTabRequest>) {
    let PaneTabInput {
        pane_index,
        pane_title,
        chrome,
        is_split,
        pickable,
        tab_broadcast,
        has_slot,
        broadcast_excluded,
        pane_count,
        maximize_active,
    } = input;
    let mut requests = Vec::new();
    // The modern look's panes meet the strip and each other squarely.
    let rounded = if skin(ui.ctx()).is_some() { 0 } else { 5 };
    let rounding = eframe::egui::CornerRadius {
        nw: rounded,
        ne: rounded,
        sw: 0,
        se: 0,
    };
    let response = eframe::egui::Frame::new()
        .fill(chrome)
        .corner_radius(rounding)
        .inner_margin(eframe::egui::Margin {
            left: 8,
            right: 8,
            top: 1,
            bottom: 1,
        })
        .show(ui, |ui| {
            // The full width of the pane, so the tab and the border under it
            // read as one framed document.
            ui.set_min_width(ui.available_width());
            if skin(ui.ctx()).is_some() {
                quiet_controls(ui);
                ui.spacing_mut().interact_size.y = 16.0;
                ui.spacing_mut().button_padding = eframe::egui::vec2(4.0, 0.0);
            }
            ui.horizontal(|ui| {
                if is_split {
                    // The pane's number, the same one the
                    // broadcast Targets menu calls it by. Without
                    // it "pane 3" in that menu is a puzzle: a
                    // reader has to work out the draw order of a
                    // grid to answer which pane they are about to
                    // exclude.
                    ui.label(
                        eframe::egui::RichText::new(format!("{}", pane_index + 1))
                            .size(10.0)
                            .weak(),
                    );
                    // Everything this pane can do, on one control.
                    // It used to be a picker plus an X plus, while
                    // broadcasting, a third icon — and at 10 points
                    // in a pane tab those icons are the same size
                    // and the same weight as each other, so the
                    // broadcast toggle read as a second close
                    // button sitting next to the first. One menu
                    // with named entries cannot be misread that
                    // way, and it has room to say what each entry
                    // does.
                    let menu = menu_button(
                        ui,
                        eframe::egui::RichText::new(pane_title).size(11.0),
                        |ui| {
                            ui.label("Show in this pane");
                            if pickable.is_empty() {
                                ui.label("No other tabs to show here.");
                            }
                            for (tab_index, label) in pickable {
                                if ui.button(label).clicked() {
                                    requests.push(PaneTabRequest::Bind(*tab_index));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            // The way out of an empty split for a
                            // user with nothing else open, which
                            // the picker alone could only tell
                            // them it had nothing to offer.
                            if ui
                                .button(format!("{} New local shell", egui_phosphor::regular::PLUS))
                                .on_hover_text("Start a local shell in this pane")
                                .clicked()
                            {
                                requests.push(PaneTabRequest::Spawn);
                                ui.close();
                            }
                            // Exclusion is offered only while the
                            // tab is broadcasting. Off a broadcast
                            // it is a setting about nothing.
                            if tab_broadcast && has_slot {
                                ui.separator();
                                let mut included = !broadcast_excluded;
                                if checkbox(ui, &mut included, "Receives broadcast").changed() {
                                    requests.push(PaneTabRequest::Exclude(!included));
                                }
                            }
                            if pane_count > 1 {
                                ui.separator();
                                let zoom = if maximize_active {
                                    "Restore the layout  Ctrl+Shift+Z"
                                } else {
                                    "Zoom this pane  Ctrl+Shift+Z"
                                };
                                if ui.button(zoom).clicked() {
                                    requests.push(PaneTabRequest::Maximize);
                                    ui.close();
                                }
                            }
                            if has_slot {
                                ui.separator();
                                if ui
                                    .button("Stop showing this tab here")
                                    .on_hover_text(concat!(
                                        "The session goes back to being a tab ",
                                        "of its own; it is not ended"
                                    ))
                                    .clicked()
                                {
                                    requests.push(PaneTabRequest::Unbind);
                                    ui.close();
                                }
                                if ui
                                    .button("End this session")
                                    .on_hover_text("Close the terminal running in this pane")
                                    .clicked()
                                {
                                    requests.push(PaneTabRequest::Close);
                                    ui.close();
                                }
                            }
                        },
                    );
                    menu.response.on_hover_text(if has_slot {
                        "What this pane shows, and what to do with it"
                    } else {
                        "Pick a session to show in this pane"
                    });
                } else {
                    ui.label(eframe::egui::RichText::new(pane_title).size(11.0));
                }
                // Pinned to the right-hand end of the bar, X outermost.
                ui.with_layout(
                    eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                    |ui| {
                        // Unbind, never close: the terminal goes back
                        // to being a tab of its own. The one icon left on
                        // a pane tab, so there is nothing for it to be
                        // confused with.
                        if is_split && has_slot {
                            let unbind = ui
                                .add(
                                    eframe::egui::Button::new(
                                        eframe::egui::RichText::new(egui_phosphor::regular::X)
                                            .size(10.0),
                                    )
                                    .small()
                                    .frame(false),
                                )
                                .on_hover_text("Stop showing this tab here");
                            accessible_name(&unbind, "Stop showing this tab in the split");
                            if unbind.clicked() {
                                requests.push(PaneTabRequest::Unbind);
                            }
                        }
                        // Excluded panes say so in words. A glyph here is
                        // what put a second icon on the tab in the first
                        // place, and "muted" is unambiguous at a size an
                        // icon is not: the broadcast is on, and this pane
                        // is not in it.
                        if tab_broadcast && has_slot && broadcast_excluded {
                            ui.label(
                                eframe::egui::RichText::new("muted")
                                    .size(10.0)
                                    .italics()
                                    .weak(),
                            )
                            .on_hover_text("Excluded from this split's broadcast");
                        }
                    },
                );
            });
        })
        .response;
    (response, requests)
}
