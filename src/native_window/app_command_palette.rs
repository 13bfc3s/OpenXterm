//! The command palette.

use super::*;

impl NativeWorkstationApp {
    /// Render the command palette overlay when open: a filtered list of
    /// actions, sessions, and snippets driven by the query, navigable by
    /// arrows and chosen with Enter or click. The chosen command is stashed
    /// in `palette.pending_command` and dispatched on the next frame.
    pub(super) fn show_command_palette(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{
            Align, Align2, Color32, FontId, Key, RichText, ScrollArea, Sense, TextEdit, Window,
        };

        if !self.palette.open {
            return;
        }
        let has_terminal = matches!(self.active_tab, TabView::Terminal(_));
        let sessions = self.model.session_names();
        let snippets: Vec<String> = self
            .prefs
            .snippets
            .iter()
            .map(|snippet| snippet.name.clone())
            .collect();
        let mut entries = build_palette_entries(has_terminal, &sessions, &snippets);
        let shown_bar = self
            .sidebar
            .remote_files_bar
            .as_ref()
            .filter(|(frame, _)| *frame + 1 >= ctx.cumulative_pass_nr())
            .map(|(_, bar)| bar);
        let open_edits: Vec<OpenEditEntry> = self
            .transfers
            .browser
            .active_edits()
            .iter()
            .map(|edit| OpenEditEntry {
                session: edit.session_name.clone(),
                remote_path: edit.remote_path.clone(),
                unsent: self.remote_edit.saves.unsent(&edit.local_path),
            })
            .collect();
        entries.extend(remote_files_entries(
            shown_bar,
            shown_bar.map(|_| self.prefs.sftp_auto_follow),
            &open_edits,
        ));
        let filtered = filter_palette(&entries, &self.palette.query);
        if self.palette.selected >= filtered.len() {
            self.palette.selected = filtered.len().saturating_sub(1);
        }

        // Read navigation keys before the text field runs this frame so a
        // singleline edit does not swallow Enter/arrows first.
        let mut close = false;
        let mut chosen: Option<usize> = None;
        ctx.input_mut(|input| {
            // Taken, so a window under the palette (the session editor) does
            // not close on the same Escape.
            if input.consume_key(eframe::egui::Modifiers::NONE, Key::Escape) {
                close = true;
            }
            if !filtered.is_empty() {
                if input.key_pressed(Key::ArrowDown) {
                    self.palette.selected = (self.palette.selected + 1) % filtered.len();
                }
                if input.key_pressed(Key::ArrowUp) {
                    self.palette.selected =
                        (self.palette.selected + filtered.len() - 1) % filtered.len();
                }
                if input.key_pressed(Key::Enter) {
                    chosen = filtered.get(self.palette.selected).copied();
                }
            }
        });

        // The modern look's palette is its field and its list: what it is and
        // how it is worked shows from those.
        let modern = skin(ctx);
        Window::new("Command palette")
            .title_bar(modern.is_none())
            .collapsible(false)
            .resizable(modern.is_none())
            .movable(true)
            .default_pos(eframe::egui::pos2(
                ctx.content_rect().center().x,
                ctx.content_rect().top() + 80.0,
            ))
            .pivot(Align2::CENTER_TOP)
            .default_width(480.0)
            .min_width(480.0)
            .show(ctx, |ui| {
                let edit = ui.add(
                    TextEdit::singleline(&mut self.palette.query)
                        .hint_text("Type a command, session, or snippet\u{2026}")
                        .margin(if modern.is_some() {
                            eframe::egui::Margin::symmetric(8, 6)
                        } else {
                            eframe::egui::Margin::symmetric(4, 2)
                        })
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.palette.focus) {
                    edit.request_focus();
                }
                if edit.changed() {
                    self.palette.selected = 0;
                }
                if modern.is_some() {
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                } else {
                    ui.separator();
                }
                ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.weak("No matching commands.");
                    }
                    let text_color = ui.visuals().text_color();
                    let weak_color = ui.visuals().weak_text_color();
                    for (row, &index) in filtered.iter().enumerate() {
                        let entry = &entries[index];
                        let selected = row == self.palette.selected;
                        let (rect, response) = ui.allocate_exact_size(
                            eframe::egui::vec2(ui.available_width(), 22.0),
                            Sense::click(),
                        );
                        if let Some(skin) = &modern {
                            let row = Row {
                                icon: "",
                                icon_color: skin.weak,
                                text: &entry.title,
                                note: &entry.hint,
                                selected,
                            };
                            paint_row(ui, rect, skin, &row, response.hovered());
                        } else if selected {
                            ui.painter()
                                .rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                3.0,
                                ui.visuals().widgets.hovered.bg_fill,
                            );
                        }
                        if modern.is_none() {
                            ui.painter().text(
                                rect.left_center() + eframe::egui::vec2(8.0, 0.0),
                                Align2::LEFT_CENTER,
                                &entry.title,
                                FontId::proportional(14.0),
                                if selected { Color32::WHITE } else { text_color },
                            );
                            if !entry.hint.is_empty() {
                                ui.painter().text(
                                    rect.right_center() - eframe::egui::vec2(8.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    &entry.hint,
                                    FontId::proportional(11.0),
                                    weak_color,
                                );
                            }
                        }
                        if response.clicked() {
                            chosen = Some(index);
                        }
                        if selected {
                            response.scroll_to_me(Some(Align::Center));
                        }
                    }
                });
                if modern.is_none() {
                    ui.separator();
                    ui.weak(
                        RichText::new(
                            "\u{2191}\u{2193} navigate \u{b7} Enter run \u{b7} Esc close",
                        )
                        .size(11.0),
                    );
                }
            });

        if let Some(index) = chosen {
            self.palette.pending_command = Some(entries[index].command.clone());
            close = true;
        }
        if close {
            self.palette.open = false;
            self.palette.query.clear();
            self.palette.selected = 0;
        }
    }
}
