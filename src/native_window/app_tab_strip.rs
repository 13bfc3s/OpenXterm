//! The tab strip: tabs, the new-tab launcher, the overflow list and each
//! tab's menu.

use super::app_central::TAB_HEIGHT;
use super::*;

/// What the tab strip's controls asked for this frame, applied once the
/// strip has released `self`.
pub(super) struct TabStripActions {
    pub(super) close_tab: Option<usize>,
    pub(super) close_sftp: bool,
    pub(super) select_tab: Option<TabView>,
    pub(super) rename_request: Option<(usize, String)>,
    pub(super) rename_commit: Option<(usize, Option<String>)>,
    pub(super) duplicate_tab: Option<usize>,
    /// Split this tab into a layout from its menu: (tab, layout).
    pub(super) split_tab: Option<(usize, crate::controllers::split_layout::SplitPreset)>,
    pub(super) close_others: Option<usize>,
    pub(super) move_tab: Option<(usize, usize)>,
    pub(super) launch_local: bool,
    pub(super) launch_session: Option<String>,
    pub(super) open_sessions_view: bool,
    pub(super) new_session: bool,
    pub(super) save_text: Option<usize>,
    pub(super) print_text: Option<usize>,
    pub(super) open_log: Option<std::path::PathBuf>,
    pub(super) find_in_terminal: bool,
    pub(super) toggle_broadcast: bool,
    pub(super) quit_requested: bool,
}

/// [`tab_strip_label`] as the modern look sets it: a smaller dot on a tab that
/// is only running, and a quieter title on one that is not open. The marks for
/// new output and for an ended program keep their size: they are told apart by
/// shape (see `controllers::status_cues`). `session` is the color
/// the tab is tinted with, which its marks have to be seen on.
fn modern_tab_label(
    skin: &Skin,
    mut label: eframe::egui::text::LayoutJob,
    session: Option<[u8; 3]>,
    selected: bool,
) -> eframe::egui::text::LayoutJob {
    let fill = tab_fill(skin, session, selected, false);
    if let Some((title, marks)) = label.sections.split_last_mut() {
        for mark in marks.iter_mut() {
            mark.format.valign = eframe::egui::Align::Center;
            mark.format.color = mark_on(fill, mark.format.color);
        }
        let running = tab_indicator_cue(TabIndicator::Running).glyph;
        if let Some(status) = marks.first_mut() {
            if label.text.starts_with(running) {
                status.format.font_id.size = 9.0;
            }
        }
        if !selected {
            title.format.color = skin.weak;
        }
    }
    label
}

impl NativeWorkstationApp {
    /// Draw the tab strip row and record what its controls asked for.
    pub(super) fn draw_tab_strip(
        &mut self,
        ui: &mut eframe::egui::Ui,
        gradients: bool,
        tab_indicators: &[TabIndicator],
    ) -> TabStripActions {
        use eframe::egui;
        let mut close_tab: Option<usize> = None;
        let mut close_sftp = false;
        let mut select_tab: Option<TabView> = None;
        let mut rename_request: Option<(usize, String)> = None;
        let mut rename_commit: Option<(usize, Option<String>)> = None;
        let mut duplicate_tab: Option<usize> = None;
        let mut split_tab: Option<(usize, crate::controllers::split_layout::SplitPreset)> = None;
        let mut close_others: Option<usize> = None;
        let mut move_tab: Option<(usize, usize)> = None;
        // New-tab launcher actions, applied after the strip is built
        // so the immutable borrow of `self` for the tab loop and the
        // `+` menu does not clash with the mutable launch calls.
        let mut launch_local = false;
        let mut launch_session: Option<String> = None;
        let mut open_sessions_view = false;
        let mut new_session = false;
        // Tab-menu actions, applied after the strip is built for the same
        // borrow reason as the launcher actions above.
        let mut save_text: Option<usize> = None;
        let mut print_text: Option<usize> = None;
        let mut open_log: Option<std::path::PathBuf> = None;
        let mut find_in_terminal = false;
        let mut toggle_broadcast = false;
        let mut quit_requested = false;
        ui.horizontal(|ui| {
            let available = ui.available_rect_before_wrap();
            let launcher_size = ui.spacing().interact_size;
            // The overflow list only takes room once the strip has
            // actually overflowed; the answer is a frame old, which is
            // when the tabs were last measured.
            let overflow_id = egui::Id::unique("terminal-tab-strip-overflowing");
            let strip_overflowed = ui
                .data(|data| data.get_temp::<bool>(overflow_id))
                .unwrap_or(false);
            let launcher_width = if strip_overflowed {
                launcher_size.x * 2.0 + ui.spacing().item_spacing.x
            } else {
                launcher_size.x
            };
            let strip_width = reserved_tab_strip_width(
                available.width(),
                launcher_width,
                ui.spacing().item_spacing.x,
            );
            let launcher_rect = egui::Rect::from_min_size(
                eframe::egui::pos2(
                    (available.right() - launcher_width).max(available.left()),
                    available.top(),
                ),
                egui::vec2(launcher_width, launcher_size.y),
            );
            let mut launcher_ui = pinned_new_tab_launcher_ui(ui, launcher_rect);
            quiet_controls(&mut launcher_ui);
            if strip_overflowed {
                menu_button(&mut launcher_ui, egui_phosphor::regular::CARET_DOWN, |ui| {
                    if ui
                        .selectable_label(self.active_tab == TabView::Home, "Home")
                        .clicked()
                    {
                        select_tab = Some(TabView::Home);
                        ui.close();
                    }
                    if self.sftp.tab_open
                        && ui
                            .selectable_label(self.active_tab == TabView::Sftp, "SFTP")
                            .clicked()
                    {
                        select_tab = Some(TabView::Sftp);
                        ui.close();
                    }
                    ui.separator();
                    for (index, tab) in self.terminal_tabs.iter().enumerate() {
                        let label = format!("{}. {}", index + 1, tab.tab_label(&self.terminals));
                        if ui
                            .selectable_label(self.active_tab == TabView::Terminal(index), label)
                            .clicked()
                        {
                            select_tab = Some(TabView::Terminal(index));
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("All open tabs");
            }
            let plus = match skin(launcher_ui.ctx()) {
                Some(_) => egui::RichText::new(egui_phosphor::regular::PLUS).size(15.0),
                None => egui::RichText::new("+"),
            };
            let launcher = menu_button(&mut launcher_ui, plus, |ui| {
                if ui.button("Local terminal  Ctrl+Shift+T").clicked() {
                    launch_local = true;
                    ui.close();
                }
                let names = self.model.session_names();
                if !names.is_empty() {
                    ui.separator();
                    ui.label("Saved sessions");
                    let (visible, overflow) = quick_launch_menu_sessions(&names, 8);
                    for name in visible {
                        if ui.button(name).clicked() {
                            launch_session = Some(name.clone());
                            ui.close();
                        }
                    }
                    if overflow && ui.button("More in Sessions\u{2026}").clicked() {
                        open_sessions_view = true;
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("New session\u{2026}").clicked() {
                    new_session = true;
                    ui.close();
                }
            })
            .response
            .on_hover_text("Open a new terminal or session");
            launcher.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    ui.is_enabled(),
                    NEW_TAB_LAUNCHER_ACCESSIBLE_NAME,
                )
            });
            // Keep tabs and the empty-strip gesture out of the launcher's
            // pinned trailing rectangle, even when tab labels overflow.
            // Horizontally only. `available` is the row's rect, one
            // interact-height tall, but a tab is taller than that — so
            // intersecting with its height sliced the bottom off every
            // tab, which is what left them hanging above the terminal.
            let tab_rect = egui::Rect::from_x_y_ranges(
                available.left()..=available.left() + strip_width,
                ui.clip_rect().y_range(),
            );
            ui.set_clip_rect(ui.clip_rect().intersect(tab_rect));
            // Bring the active tab into view when it changes or a tab is
            // opened or closed, so a newly opened tab is never hidden past
            // the end of a scrolled strip.
            let reveal_key = (
                match self.active_tab {
                    TabView::Home => (0_usize, 0_usize),
                    TabView::Sftp => (1, 0),
                    TabView::Terminal(index) => (2, index),
                },
                // The strip narrows when the overflow list appears, which
                // can push the tab just revealed back under it.
                (self.terminal_tabs.len(), strip_overflowed),
                // A new tab grows once its shell reports a title.
                match self.active_tab {
                    TabView::Terminal(index) => self
                        .terminal_tabs
                        .get(index)
                        .map(|tab| tab.tab_label(&self.terminals)),
                    TabView::Home | TabView::Sftp => None,
                },
            );
            let reveal_active = tab_strip_reveal_due(ui, reveal_key);
            let strip = tab_strip_scroll_area(ui, strip_width, |ui| {
                // Home is an icon-only tab: it is always first and always
                // present, so a label would just cost tab-strip width.
                let home_selected = self.active_tab == TabView::Home;
                let house = eframe::egui::RichText::new(egui_phosphor::regular::HOUSE).size(16.0);
                let home = match skin(ui.ctx()) {
                    // Filled as the other tabs are.
                    Some(skin) => {
                        // As high as the strip and no higher.
                        ui.spacing_mut().button_padding.y = 1.0;
                        let button = eframe::egui::Button::new(house);
                        ui.add(if home_selected {
                            button.fill(tab_fill(&skin, None, true, false))
                        } else {
                            button.frame_when_inactive(false)
                        })
                    }
                    None => ui.add(eframe::egui::Button::selectable(home_selected, house)),
                };
                let home = home.on_hover_text("Home: branding, quick actions, and recent sessions");
                // The glyph is the whole label, so name the tab explicitly -
                // otherwise assistive tech reads the private-use codepoint.
                home.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        ui.is_enabled(),
                        home_selected,
                        HOME_TAB_ACCESSIBLE_NAME,
                    )
                });
                if home.clicked() {
                    select_tab = Some(TabView::Home);
                }
                if home_selected && reveal_active {
                    home.scroll_to_me(None);
                }
                // The SFTP browser sits beside Home rather than among the
                // terminal tabs: it is a workspace, not a session, and it is
                // only ever one of it.
                //
                // It is on the strip only once something has opened it. Drawing
                // it unconditionally meant a Files tab existed before any SFTP
                // session was launched or the SFTP button pressed.
                //
                // It is drawn like a session tab — status dot, type glyph, then
                // the connection it is browsing — because that is what it is
                // showing. An anonymous folder icon left no way to tell which
                // machine's files were on the remote side.
                if self.sftp.tab_open {
                    let sftp_selected = self.active_tab == TabView::Sftp;
                    let sftp_session = self.transfers.browser.browser_session().map(str::to_string);
                    let sftp_host = sftp_session
                        .as_deref()
                        .and_then(|name| self.model.session(name))
                        .map(|profile| profile.host.clone());
                    let sftp_title = sftp_tab_title(sftp_session.as_deref(), sftp_host.as_deref());
                    let sftp_indicator = sftp_tab_indicator(
                        self.transfers.directory_load.is_loading(),
                        self.transfers.directory_load.failure().is_some(),
                    );
                    let sftp_label = tab_strip_label(
                        ui.style(),
                        sftp_indicator,
                        Some(tab_kind_badge(TabKind::Sftp)),
                        &sftp_title,
                    );
                    let sftp_button = match skin(ui.ctx()) {
                        Some(skin) => {
                            let label = modern_tab_label(&skin, sftp_label, None, sftp_selected);
                            let button = eframe::egui::Button::new(label);
                            if sftp_selected {
                                button.fill(tab_fill(&skin, None, true, false))
                            } else {
                                button.frame_when_inactive(false)
                            }
                        }
                        None => eframe::egui::Button::selectable(sftp_selected, sftp_label),
                    };
                    let sftp = ui.add(sftp_button).on_hover_text(format!(
                        "SFTP: browse and transfer files · {}",
                        tab_indicator_label(sftp_indicator)
                    ));
                    let sftp_accessibility =
                        sftp_tab_accessibility_label(sftp_indicator, &sftp_title);
                    sftp.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Button,
                            ui.is_enabled(),
                            sftp_selected,
                            &sftp_accessibility,
                        )
                    });
                    if sftp.clicked() {
                        select_tab = Some(TabView::Sftp);
                    }
                    if sftp_selected && reveal_active {
                        sftp.scroll_to_me(None);
                    }
                    // A real button rather than the terminal tabs' painted-in
                    // glyph: there is at most one of these, so the tab strip can
                    // afford a widget, and a widget is what a screen reader and
                    // the keyboard can both reach.
                    let close = ui
                        .add(
                            eframe::egui::Button::new(egui_phosphor::regular::X)
                                .small()
                                .frame(false),
                        )
                        .on_hover_text(format!("Close {sftp_title}"));
                    close.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            ui.is_enabled(),
                            format!("Close {sftp_title}"),
                        )
                    });
                    if close.clicked() {
                        close_sftp = true;
                    }
                }
                let tab_count = self.terminal_tabs.len();
                for (index, tab) in self.terminal_tabs.iter().enumerate() {
                    let renaming = self
                        .terminal_view
                        .tab_rename
                        .as_ref()
                        .is_some_and(|(rename_index, _)| *rename_index == index);
                    if renaming {
                        // Inline rename: Enter or clicking away commits
                        // (an empty name restores the pane's own title),
                        // Escape cancels.
                        let focus = std::mem::take(&mut self.terminal_view.focus_tab_rename);
                        let (_, draft) = self
                            .terminal_view
                            .tab_rename
                            .as_mut()
                            .expect("renaming state");
                        let edit = ui.add(
                            egui::TextEdit::singleline(draft)
                                .desired_width(140.0)
                                .hint_text("tab name"),
                        );
                        if focus {
                            edit.request_focus();
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                            self.terminal_view.tab_rename = None;
                        } else if edit.lost_focus() {
                            let (_, draft) = self
                                .terminal_view
                                .tab_rename
                                .take()
                                .expect("renaming state");
                            let trimmed = draft.trim().to_string();
                            rename_commit = Some((index, (!trimmed.is_empty()).then_some(trimmed)));
                        }
                    } else {
                        let selected = self.active_tab == TabView::Terminal(index);
                        // The whole tab is one click-and-drag interaction: a
                        // plain click selects (or closes, if it lands on the
                        // inline close glyph), a drag past the movement
                        // threshold reorders, and while dragging a copy floats
                        // at the pointer. A single interaction owns the tab so
                        // clicks are never swallowed by an overlaid drag sense
                        // (the bug with the old dnd_drag_source wrapper).
                        let indicator = tab_indicators
                            .get(index)
                            .copied()
                            .unwrap_or(TabIndicator::Running);
                        let title = numbered_tab_title(index, &tab.tab_label(&self.terminals));
                        let kind = tab
                            .active_terminal()
                            .map_or(TabKind::Terminal, |id| self.terminals.kind(id));
                        let mut label = tab_strip_label(
                            ui.style(),
                            indicator,
                            Some(tab_kind_badge(kind)),
                            &title,
                        );
                        let accessibility = tab_accessibility_label(kind, indicator, &title);
                        let drag_id = egui::Id::unique(("terminal-tab-drag", index));
                        let is_dragged = ui.ctx().is_being_dragged(drag_id);
                        // This tab's session accent color (its own, else its
                        // group's), matching the sidebar session button and the
                        // tab its active pane wears when the tab is split.
                        let tab_color = self.tab_accent_color(index);
                        let modern = skin(ui.ctx());
                        if let Some(skin) = &modern {
                            label = modern_tab_label(skin, label, tab_color, selected);
                        }
                        // Draw the tab body (selected highlight, label, and a
                        // reserved slot for the close glyph) and return the
                        // frame response plus that slot's rect. The glyph is
                        // painted afterwards so it adds no competing widget.
                        let render_tab = |ui: &mut egui::Ui,
                                          label: egui::text::LayoutJob|
                         -> (egui::Response, egui::Rect) {
                            // A colored session shows its color on the tab:
                            // strong when active, a subtle tint otherwise. Both
                            // fills are shared with the per-pane tabs below, so
                            // they are decided in one place.
                            let hovered = ui
                                .ctx()
                                .read_response(drag_id)
                                .is_some_and(|last| last.hovered());
                            let fill = match (&modern, selected) {
                                (Some(skin), _) => tab_fill(skin, tab_color, selected, hovered),
                                (None, true) => active_tab_fill(ui.visuals(), tab_color),
                                (None, false) => inactive_tab_fill(ui.visuals(), tab_color),
                            };
                            // Rounded top, flat bottom: a tab shape that
                            // terminates into the divider line below. The
                            // modern look's tabs float over that line.
                            let rounding = match &modern {
                                Some(_) => egui::CornerRadius::same(
                                    crate::controllers::look::CONTROL_RADIUS,
                                ),
                                None => egui::CornerRadius {
                                    nw: 5,
                                    ne: 5,
                                    sw: 0,
                                    se: 0,
                                },
                            };
                            let inner = egui::Frame::new()
                                .fill(fill)
                                .corner_radius(rounding)
                                .inner_margin(egui::Margin {
                                    left: 8,
                                    right: 8,
                                    top: 3,
                                    bottom: 3,
                                })
                                .show(ui, |ui| {
                                    if modern.is_some() {
                                        // The margins make up the rest.
                                        ui.spacing_mut().interact_size.y = TAB_HEIGHT - 6.0;
                                    }
                                    // Above the fill, below the label. The gloss
                                    // composites over whatever the fill is, so a
                                    // session's accent color and the deliberate
                                    // translucency of an inactive colored tab both
                                    // survive it.
                                    let gloss = gloss_slot(ui, gradients);
                                    let close = ui
                                        .horizontal(|ui| {
                                            ui.add(egui::Label::new(label).selectable(false));
                                            ui.add_space(4.0);
                                            ui.allocate_exact_size(
                                                egui::vec2(14.0, 14.0),
                                                egui::Sense::hover(),
                                            )
                                            .0
                                        })
                                        .inner;
                                    (gloss, close)
                                });
                            let (gloss, close_rect) = inner.inner;
                            paint_gloss(ui, gloss, inner.response.rect, rounding);
                            (inner.response, close_rect)
                        };
                        let response = if is_dragged {
                            egui::DragAndDrop::set_payload(ui.ctx(), TabDragPayload(index));
                            let layer_id = egui::LayerId::new(egui::Order::Tooltip, drag_id);
                            let (frame_resp, close_rect) = ui
                                .scope_builder(egui::UiBuilder::new().layer_id(layer_id), |ui| {
                                    render_tab(ui, label)
                                })
                                .inner;
                            ui.painter().text(
                                close_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                egui_phosphor::regular::X,
                                egui::FontId::proportional(13.0),
                                ui.visuals().weak_text_color(),
                            );
                            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                                let delta = pointer - frame_resp.rect.center();
                                ui.ctx().transform_layer_shapes(
                                    layer_id,
                                    egui::emath::TSTransform::from_translation(delta),
                                );
                            }
                            frame_resp
                        } else {
                            let (frame_resp, close_rect) = render_tab(ui, label);
                            let response = ui
                                .interact(frame_resp.rect, drag_id, egui::Sense::click_and_drag())
                                .on_hover_text(format!(
                                    "{} · {}",
                                    tab_kind_label(kind),
                                    tab_indicator_label(indicator),
                                ));
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::Button,
                                    ui.is_enabled(),
                                    selected,
                                    accessibility.clone(),
                                )
                            });
                            let on_close = ui
                                .input(|input| input.pointer.interact_pos())
                                .is_some_and(|pos| close_rect.contains(pos));
                            let close_color = if on_close && response.hovered() {
                                ui.visuals().strong_text_color()
                            } else {
                                ui.visuals().weak_text_color()
                            };
                            ui.painter().text(
                                close_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                egui_phosphor::regular::X,
                                egui::FontId::proportional(13.0),
                                close_color,
                            );
                            if response.clicked() {
                                if on_close {
                                    close_tab = Some(index);
                                } else {
                                    select_tab = Some(TabView::Terminal(index));
                                }
                            }
                            if response.middle_clicked() {
                                close_tab = Some(index);
                            }
                            if selected && reveal_active {
                                response.scroll_to_me(None);
                            }
                            response
                        };
                        // Drop target: another tab dragged over this one
                        // shows an insertion mark and reorders on release.
                        if let Some(source) = response
                            .dnd_hover_payload::<TabDragPayload>()
                            .filter(|payload| payload.0 != index)
                        {
                            let stroke = ui.visuals().selection.stroke;
                            let rect = response.rect;
                            let x = if source.0 < index {
                                rect.right()
                            } else {
                                rect.left()
                            };
                            ui.painter().vline(x, rect.y_range(), stroke);
                        }
                        if let Some(source) = response
                            .dnd_release_payload::<TabDragPayload>()
                            .filter(|payload| payload.0 != index)
                        {
                            move_tab = Some((source.0, index));
                        }
                        context_menu(&response, |ui| {
                            if ui.button("Open new tab  Ctrl+Shift+T").clicked() {
                                launch_local = true;
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Set tab title\u{2026}").clicked() {
                                let seed = tab.custom_title.clone().unwrap_or_else(|| {
                                    tab.active_terminal()
                                        .and_then(|id| self.terminals.get(id))
                                        .map_or_else(String::new, EmbeddedTerminal::display_title)
                                });
                                rename_request = Some((index, seed));
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    tab.active_terminal()
                                        .and_then(|id| self.terminals.origin(id))
                                        .is_some(),
                                    egui::Button::new("Duplicate"),
                                )
                                .on_disabled_hover_text(concat!(
                                    "Only local shells, saved sessions, and SFTP ",
                                    "terminals can be duplicated"
                                ))
                                .clicked()
                            {
                                duplicate_tab = Some(index);
                                ui.close();
                            }
                            // The toolbar's Split layouts, for this tab
                            // rather than whichever is selected.
                            menu_button(ui, "Split", |ui| {
                                for (label, preset) in
                                    crate::controllers::split_layout::SPLIT_PRESETS
                                {
                                    if ui.button(label).clicked() {
                                        split_tab = Some((index, preset));
                                        ui.close();
                                    }
                                }
                            });
                            ui.separator();
                            if ui
                                .button("Save terminal text\u{2026}")
                                .on_hover_text("Write this pane's scrollback and screen to a file")
                                .clicked()
                            {
                                save_text = Some(index);
                                ui.close();
                            }
                            let print_tools = available_print_tools();
                            if ui
                                .add_enabled(
                                    !print_tools.is_empty(),
                                    egui::Button::new("Print terminal text"),
                                )
                                .on_disabled_hover_text(
                                    "No printing command found: install lpr or lp (CUPS)",
                                )
                                .clicked()
                            {
                                print_text = Some(index);
                                ui.close();
                            }
                            let log = tab
                                .active_terminal()
                                .and_then(|id| self.terminals.origin(id))
                                .and_then(|origin| self.history_config_for_origin(Some(origin)))
                                .map(|target| target.path)
                                .filter(|path| path.is_file());
                            if ui
                                .add_enabled(log.is_some(), egui::Button::new("Open session log"))
                                .on_hover_text("Open this host's saved output")
                                .on_disabled_hover_text(
                                    "Nothing logged for this tab yet: turn on Settings \
                                     \u{203a} Session history on disk (remote sessions only)",
                                )
                                .clicked()
                            {
                                open_log = log;
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Find in terminal  Ctrl+Shift+F").clicked() {
                                find_in_terminal = true;
                                ui.close();
                            }
                            let broadcasting = match self.active_tab {
                                TabView::Terminal(index) => self.broadcast_is_on(index),
                                _ => false,
                            };
                            let broadcast_label = if broadcasting {
                                "Stop writing commands on this split's panes"
                            } else {
                                "Write commands on this split's panes"
                            };
                            if ui
                                .button(broadcast_label)
                                .on_hover_text(
                                    "Mirror typed input to every bound pane of the active split",
                                )
                                .clicked()
                            {
                                toggle_broadcast = true;
                                ui.close();
                            }
                            ui.separator();
                            let move_left = tab_move_target(index, true, tab_count);
                            if ui
                                .add_enabled(
                                    move_left.is_some(),
                                    egui::Button::new("Move left  Ctrl+Shift+PageUp"),
                                )
                                .clicked()
                            {
                                move_tab = move_left.map(|target| (index, target));
                                ui.close();
                            }
                            let move_right = tab_move_target(index, false, tab_count);
                            if ui
                                .add_enabled(
                                    move_right.is_some(),
                                    egui::Button::new("Move right  Ctrl+Shift+PageDown"),
                                )
                                .clicked()
                            {
                                move_tab = move_right.map(|target| (index, target));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Close current tab  Ctrl+Shift+W").clicked() {
                                close_tab = Some(index);
                                ui.close();
                            }
                            if tab_count > 1 && ui.button("Close other tabs").clicked() {
                                close_others = Some(index);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Quit OpenXterm").clicked() {
                                quit_requested = true;
                                ui.close();
                            }
                        });
                    }
                }
                // Double-clicking the empty part of the strip opens a
                // local terminal, matching common terminal emulators. Inside
                // the scrolling band the available width is unbounded, so the
                // filler is sized from what the tabs left of the strip.
                let remaining = strip_width - ui.min_rect().width() - ui.spacing().item_spacing.x;
                if remaining > 8.0 {
                    let (_, empty) = ui.allocate_exact_size(
                        eframe::egui::vec2(remaining, ui.spacing().interact_size.y),
                        egui::Sense::click(),
                    );
                    if empty.double_clicked() {
                        launch_local = true;
                    }
                    empty.on_hover_text("Double-click for a new local terminal");
                }
            });
            ui.data_mut(|data| data.insert_temp(overflow_id, strip.overflowing));
        });
        TabStripActions {
            close_tab,
            close_sftp,
            select_tab,
            rename_request,
            rename_commit,
            duplicate_tab,
            split_tab,
            close_others,
            move_tab,
            launch_local,
            launch_session,
            open_sessions_view,
            new_session,
            save_text,
            print_text,
            open_log,
            find_in_terminal,
            toggle_broadcast,
            quit_requested,
        }
    }
}
