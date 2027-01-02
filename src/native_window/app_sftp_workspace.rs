//! SFTP workspace: dual pane, transfers, prompts.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn show_sftp_browser(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Grid, RichText};

        // Its own blurb, not whichever section was opened last: after a visit
        // to Settings the Files tab was headed with the Settings description.
        ui.label(section_detail_text(
            "SFTP Browser",
            self.model.session_names().len(),
        ));
        ui.add_space(12.0);

        let names = self.model.session_names();
        if names.is_empty() {
            ui.label(RichText::new("Create a saved SSH session first.").italics());
            return;
        }

        Grid::new("sftp_sessions")
            .num_columns(3)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                for name in names {
                    // The endpoint the files are reached through, which for
                    // an FTP session is not the SSH one.
                    let target = self
                        .model
                        .session(&name)
                        .map(|profile| {
                            match crate::controllers::remote_transfer::endpoint(profile) {
                                Some(endpoint) => {
                                    crate::controllers::remote_transfer::identity_line(&endpoint)
                                }
                                None => format!("{}:{}", profile.destination(), profile.port),
                            }
                        })
                        .unwrap_or_default();
                    ui.label(RichText::new(&name).strong());
                    ui.label(target);
                    ui.horizontal(|ui| {
                        if ui.button("Browse").clicked() {
                            self.open_sftp_browser(&name);
                        }
                        if ui.button("Terminal").clicked() {
                            self.open_sftp_terminal(&name);
                        }
                    });
                    ui.end_row();
                }
            });

        // Drag-and-drop hint: while files hover over a remote browser,
        // show the exact directory and owning session used by the drop.
        if let (Some(session_name), Some(remote_dir)) = (
            remote_file_drop_session(
                self.transfers.browser.browser_session(),
                self.transfers.browser.browser_provenance(),
            ),
            // The folder outlined under the pointer, when there is one.
            self.sftp
                .drop_into
                .clone()
                .or_else(|| {
                    self.sftp
                        .file_browser
                        .as_ref()
                        .map(|browser| browser.path().to_path_buf())
                })
                .map(|dir| dir.display().to_string()),
        ) {
            let hovering = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
            if hovering {
                ui.add_space(6.0);
                ui.colored_label(
                    eframe::egui::Color32::from_rgb(110, 190, 110),
                    format!("\u{2b07} Drop files to upload into {remote_dir} on {session_name}"),
                );
            }
        }
    }

    /// The SFTP workspace, as the content of its own tab.
    ///
    /// Laid out with panels rather than one scrolling column: the two file
    /// panes fill the height they are given, so they need a bounded region.
    /// Nested inside a scrolling parent they are handed unbounded height and
    /// grow without limit.
    pub(super) fn show_sftp_workspace(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Frame, Panel, ScrollArea};

        let available = ui.available_height();
        Panel::top("sftp-sessions")
            .resizable(true)
            .default_size((available * 0.22).clamp(90.0, 200.0))
            .frame(line_within(Frame::side_top_panel(ui.style()), LINE_BELOW))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .id_salt("sftp-sessions-scroll")
                    .show(ui, |ui| self.show_sftp_browser(ui));
            });
        Panel::bottom("sftp-transfers")
            .resizable(true)
            .default_size((available * 0.22).clamp(90.0, 220.0))
            .frame(line_within(Frame::side_top_panel(ui.style()), LINE_ABOVE))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .id_salt("sftp-transfers-scroll")
                    .show(ui, |ui| {
                        self.show_transfer_panel(ui);
                        self.show_sftp_operation_drafts(ui);
                    });
            });
        eframe::egui::CentralPanel::default()
            .frame(eframe::egui::Frame::NONE)
            .show(ui, |ui| self.show_sftp_dual_pane(ui));
        self.handle_sftp_delete_key(ui);
    }

    /// Delete on a selected row asks before it destroys anything.
    ///
    /// Read once for the whole workspace rather than per pane, because a key
    /// press belongs to the window, not to a list. Nothing happens while a
    /// dialog is already up, or while a text field has focus — Delete inside
    /// the path box is an edit, not a command.
    pub(super) fn handle_sftp_delete_key(&mut self, ui: &mut eframe::egui::Ui) {
        if self.sftp.local_delete_prompt.is_some() || self.sftp.entry_prompt.is_some() {
            return;
        }
        if ui.ctx().memory(|memory| memory.focused()).is_some() {
            return;
        }
        if !ui.input(|input| input.key_pressed(eframe::egui::Key::Delete)) {
            return;
        }
        self.request_sftp_delete();
    }

    /// Ask to delete the selection in the pane last touched, through the
    /// same confirmation its menu raises.
    pub(super) fn request_sftp_delete(&mut self) {
        let local_selection = self
            .sftp
            .local_browser
            .as_ref()
            .and_then(|local| local.selected_path().map(std::path::Path::to_path_buf));
        let remote_selection = self
            .sftp
            .file_browser
            .as_ref()
            .and_then(|remote| remote.selected_path().map(std::path::Path::to_path_buf));
        let target = sftp_delete_target(
            self.sftp.focus_pane,
            local_selection.is_some(),
            remote_selection.is_some(),
        );
        match target {
            Some(SftpPane::Local) => {
                let Some(path) = local_selection else { return };
                let directory = self
                    .sftp
                    .local_browser
                    .as_ref()
                    .map(|local| {
                        local.entries().iter().any(|entry| {
                            entry.kind == crate::file_browser::EntryKind::Directory
                                && local.path().join(&entry.name) == path
                        })
                    })
                    .unwrap_or(false);
                self.sftp.local_delete_prompt = Some(LocalDeletePrompt {
                    path,
                    directory,
                    recursive: false,
                });
            }
            Some(SftpPane::Remote) => {
                // Straight into the confirmation the context menu already
                // raises, rather than a second dialog that says the same thing.
                let (Some(path), Some(session)) = (
                    remote_selection,
                    remote_file_drop_session(
                        self.transfers.browser.browser_session(),
                        self.transfers.browser.browser_provenance(),
                    )
                    .map(str::to_owned),
                ) else {
                    return;
                };
                let directory = self
                    .sftp
                    .file_browser
                    .as_ref()
                    .map(|remote| {
                        remote.entries().iter().any(|entry| {
                            entry.kind == crate::file_browser::EntryKind::Directory
                                && remote.path().join(&entry.name) == path
                        })
                    })
                    .unwrap_or(false);
                self.sftp.entry_prompt = Some(entry_prompt(
                    &session,
                    SftpPromptAction::Delete,
                    &path,
                    directory,
                ));
            }
            None => {}
        }
    }

    /// The confirmation for a local delete.
    ///
    /// Same shape as the remote one: modal, the path verbatim and monospaced,
    /// Escape backs out, and the destructive button carries no accent so the
    /// safe way out is the one that looks default.
    /// Confirm deleting a saved session. It used to go on the first click of
    /// a menu item, with nothing to bring it back.
    pub(super) fn show_session_delete_confirmation(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, RichText, Window};

        let Some(name) = self.sessions_view.pending_delete.clone() else {
            return;
        };
        let dialog_id = eframe::egui::Id::unique("session-delete-confirmation");
        let mut decision: Option<bool> = None;
        let mut open = true;
        paint_modal_scrim(ctx, dialog_id);
        let dialog = Window::new("Delete saved session?")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(RichText::new(&name).strong());
                ui.label("Its saved settings are removed. This cannot be undone.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let delete = ui.button("Delete");
                    let keep = ui.button("Cancel");
                    dialog_take_keyboard(
                        dialog_id,
                        dialog_default(
                            crate::controllers::dialog_focus::Dialog::DeleteSession,
                            &delete,
                            &keep,
                        ),
                    );
                    dialog_focus_ring(&delete, &keep);
                    if delete.clicked() {
                        decision = Some(true);
                    }
                    if keep.clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some(dialog) = &dialog {
            ctx.move_to_top(dialog.response.layer_id);
        }
        if !open || dialog_escape(ctx) {
            decision = decision.or(Some(false));
        }
        let Some(delete) = decision else {
            return;
        };
        self.sessions_view.pending_delete = None;
        self.dialog_give_keyboard_back(ctx, dialog_id);
        if delete {
            match self.model.remove_session(&name) {
                Ok(()) => {
                    self.notices.acknowledge_all();
                    self.invalidate_saved_session_bindings(Some(&name));
                }
                Err(error) => self.notices.error(error),
            }
        }
    }

    pub(super) fn show_local_delete_prompt(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Color32, RichText, Window};

        let dialog_id = eframe::egui::Id::unique("local-delete-prompt-keyboard");
        let Some(mut prompt) = self.sftp.local_delete_prompt.clone() else {
            return;
        };
        let mut open = true;
        let mut commit = false;
        let mut cancel = false;

        paint_modal_scrim(ctx, eframe::egui::Id::unique("local-delete-prompt"));
        let dialog = Window::new("Delete local file")
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(RichText::new("This machine").strong());
                ui.label(RichText::new(prompt.path.display().to_string()).monospace());
                ui.add_space(8.0);
                let warning = match (prompt.directory, prompt.recursive) {
                    (true, true) => "Deletes the folder and everything inside it.",
                    (true, false) => "Deletes the folder. It must already be empty.",
                    (false, _) => "Deletes the file.",
                };
                ui.colored_label(Color32::from_rgb(220, 90, 90), warning);
                let contents = prompt
                    .directory
                    .then(|| checkbox(ui, &mut prompt.recursive, "Delete contents too"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let delete = ui.button("Delete");
                    let keep = ui.button("Cancel");
                    dialog_take_keyboard(
                        dialog_id,
                        dialog_default(
                            crate::controllers::dialog_focus::Dialog::DeleteLocal,
                            &delete,
                            &keep,
                        ),
                    );
                    dialog_focus_ring(contents.as_ref().unwrap_or(&delete), &keep);
                    if delete.clicked() {
                        commit = true;
                    }
                    if keep.clicked() {
                        cancel = true;
                    }
                });
            });
        if let Some(dialog) = &dialog {
            ctx.move_to_top(dialog.response.layer_id);
        }
        if dialog_escape(ctx) {
            cancel = true;
        }
        if commit || cancel || !open {
            self.dialog_give_keyboard_back(ctx, dialog_id);
        }

        if commit {
            self.run_local_delete(&prompt);
            self.sftp.local_delete_prompt = None;
        } else if cancel || !open {
            self.sftp.local_delete_prompt = None;
        } else {
            self.sftp.local_delete_prompt = Some(prompt);
        }
    }

    /// Perform a confirmed local delete through `std::fs`.
    ///
    /// Never a spawned `rm`: the adapters own every process this program
    /// starts, and a delete does not need one.
    pub(super) fn run_local_delete(&mut self, prompt: &LocalDeletePrompt) {
        let outcome = if prompt.directory {
            if prompt.recursive {
                std::fs::remove_dir_all(&prompt.path)
            } else {
                std::fs::remove_dir(&prompt.path)
            }
        } else {
            std::fs::remove_file(&prompt.path)
        };
        match outcome {
            Ok(()) => {
                self.model.status = format!("Deleted {}", prompt.path.display());
                if let Some(local) = self.sftp.local_browser.as_mut() {
                    local.refresh();
                }
            }
            Err(error) => self.notices.error(format!(
                "could not delete {}: {error}",
                prompt.path.display()
            )),
        }
    }

    /// Local on the left, remote on the right, the way a file manager and
    /// a commercial workstation both present a transfer. Stacking them made every drag a
    /// question of which pane was which.
    ///
    /// Each pane scrolls on its own. This must not be nested inside another
    /// vertical `ScrollArea`: both panes use `auto_shrink([false; 2])` to fill
    /// the height they are given, and inside a scrolling parent the height they
    /// are given is unbounded.
    /// For one pane's rows: whether the workspace keyboard is on this pane
    /// (so its selected row is outlined), and the row the arrows just moved
    /// to, to bring into view.
    pub(super) fn workspace_row_cues(
        &mut self,
        ctx: &eframe::egui::Context,
        pane: SftpPane,
    ) -> (bool, Option<String>) {
        let owned = ctx.memory(|memory| memory.focused() == Some(workspace_keyboard_id()));
        let keyed = owned && self.sftp.focus_pane == pane;
        let scroll_to = match &self.sftp.workspace_scroll_to {
            Some((at, _)) if *at == pane => {
                self.sftp.workspace_scroll_to.take().map(|(_, name)| name)
            }
            _ => None,
        };
        (keyed, scroll_to)
    }

    /// Go to `target` in the remote pane: in place for a direct (local)
    /// browser, through the listing worker for a remote one.
    pub(super) fn workspace_remote_go(&mut self, target: std::path::PathBuf) {
        let Some(browser) = self.sftp.file_browser.as_mut() else {
            return;
        };
        if browser.is_direct() {
            browser.go_to(target);
        } else {
            self.navigate_remote_to(target);
        }
    }

    /// The listing keys in the SFTP workspace, on the pane last touched; see
    /// [`crate::controllers::listing_keys`]. One selection per pane, so Shift
    /// moves as a plain arrow does.
    pub(super) fn workspace_keys(&mut self, ui: &mut eframe::egui::Ui) {
        use crate::controllers::listing_keys::{move_target, pane_after, ListingAction};

        let dialog_open = self.sftp.entry_prompt.is_some()
            || self.sftp.local_delete_prompt.is_some()
            || self.dialogs.edit_conflict.is_some()
            || self.sessions_view.wizard.is_some();
        if dialog_open {
            return;
        }
        let actions = ui.input(|input| listing_key_actions(&input.events));
        let terminal_shown = matches!(self.active_tab, TabView::Terminal(_));
        let ctx = ui.ctx().clone();
        let remote_session = remote_file_drop_session(
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        )
        .map(str::to_owned);
        for action in actions {
            let pane = self.sftp.focus_pane;
            // The pane's entries in listing order, and which one is selected.
            let (names, kinds, selected) = {
                let browser = match pane {
                    SftpPane::Local => self.sftp.local_browser.as_ref(),
                    SftpPane::Remote => self.sftp.file_browser.as_ref(),
                };
                let Some(browser) = browser else { continue };
                let entries = browser.entries();
                let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
                let kinds: Vec<EntryKind> = entries.iter().map(|entry| entry.kind).collect();
                let selected = browser.selected_path().and_then(|path| {
                    entries
                        .iter()
                        .position(|entry| browser.path().join(&entry.name) == path)
                });
                (names, kinds, selected)
            };
            match action {
                ListingAction::Move { to, .. } => {
                    let Some(index) = move_target(selected, to, names.len()) else {
                        continue;
                    };
                    let name = names[index].clone();
                    match pane {
                        SftpPane::Local => {
                            if let Some(local) = self.sftp.local_browser.as_mut() {
                                let _ = local.select_entry(&name);
                            }
                        }
                        SftpPane::Remote => {
                            if let Some(browser) = self.sftp.file_browser.as_mut() {
                                if let Err(error) = select_sftp_browser_entry(
                                    browser,
                                    &mut self.sftp.operation,
                                    &name,
                                ) {
                                    self.notices.error(error.to_string());
                                }
                            }
                        }
                    }
                    self.sftp.workspace_scroll_to = Some((pane, name));
                    ctx.request_repaint();
                }
                ListingAction::Open => {
                    let Some(index) = selected else { continue };
                    let name = names[index].clone();
                    match (pane, row_open(kinds[index], pane == SftpPane::Remote)) {
                        (SftpPane::Local, RowOpen::Enter) => {
                            if let Some(local) = self.sftp.local_browser.as_mut() {
                                local.enter(&name);
                            }
                        }
                        (SftpPane::Remote, RowOpen::Enter) => {
                            let target = self.sftp.file_browser.as_ref().and_then(|browser| {
                                browser.resolve(crate::file_browser::Nav::Enter(&name))
                            });
                            if let Some(target) = target {
                                self.workspace_remote_go(target);
                            }
                        }
                        (SftpPane::Remote, RowOpen::Edit) => {
                            let path = self
                                .sftp
                                .file_browser
                                .as_ref()
                                .map(|browser| browser.path().join(&name));
                            if let (Some(session), Some(path)) = (&remote_session, path) {
                                self.edit_remote_file(&ctx, session, &path.display().to_string());
                            }
                        }
                        _ => {}
                    }
                }
                ListingAction::Parent | ListingAction::Refresh => {
                    let nav = if action == ListingAction::Parent {
                        crate::file_browser::Nav::Up
                    } else {
                        crate::file_browser::Nav::Refresh
                    };
                    match pane {
                        SftpPane::Local => {
                            if let Some(local) = self.sftp.local_browser.as_mut() {
                                if action == ListingAction::Parent {
                                    local.go_up();
                                } else {
                                    local.refresh();
                                }
                            }
                        }
                        SftpPane::Remote => {
                            let target = self
                                .sftp
                                .file_browser
                                .as_ref()
                                .and_then(|browser| browser.resolve(nav));
                            if let Some(target) = target {
                                self.workspace_remote_go(target);
                            }
                        }
                    }
                }
                // Renaming is a remote operation; the local pane has none.
                ListingAction::Rename => {
                    if let (SftpPane::Remote, Some(index), Some(session)) =
                        (pane, selected, &remote_session)
                    {
                        if let Some(path) = self
                            .sftp
                            .file_browser
                            .as_ref()
                            .map(|browser| browser.path().join(&names[index]))
                        {
                            self.sftp.entry_prompt = Some(entry_prompt(
                                session,
                                SftpPromptAction::Rename,
                                &path,
                                kinds[index] == EntryKind::Directory,
                            ));
                        }
                    }
                }
                ListingAction::Delete => self.request_sftp_delete(),
                ListingAction::Escape => leave_listing(ui, workspace_keyboard_id(), terminal_shown),
                ListingAction::Pane(side) => {
                    // The local pane is on the left, the remote on the right.
                    self.sftp.focus_pane =
                        if pane_after(self.sftp.focus_pane == SftpPane::Remote, side) {
                            SftpPane::Remote
                        } else {
                            SftpPane::Local
                        };
                }
                ListingAction::Properties => {}
            }
        }
    }

    pub(super) fn show_sftp_dual_pane(&mut self, ui: &mut eframe::egui::Ui) {
        ui.columns(2, |columns| {
            let (local, remote) = columns.split_at_mut(1);
            Self::file_pane_frame(&mut local[0], "sftp-local-pane", |ui| {
                ui.heading(format!("{} Local", egui_phosphor::regular::DESKTOP));
                ui.separator();
                self.show_sftp_local_pane(ui);
            });
            Self::file_pane_frame(&mut remote[0], "sftp-remote-pane", |ui| {
                match self.transfers.browser.browser_session().map(str::to_owned) {
                    Some(session) => {
                        ui.heading(format!(
                            "{} Remote \u{2014} {session}",
                            egui_phosphor::regular::HARD_DRIVES
                        ));
                        // As in the sidebar: protocol, login and endpoint,
                        // and plain FTP's warning while it is in use.
                        if let Some(endpoint) = self
                            .model
                            .session(&session)
                            .and_then(crate::controllers::remote_transfer::endpoint)
                        {
                            ui.label(
                                eframe::egui::RichText::new(
                                    crate::controllers::remote_transfer::identity_line(&endpoint),
                                )
                                .small()
                                .monospace(),
                            );
                            if let Some(warning) =
                                crate::controllers::remote_transfer::insecurity_warning(
                                    endpoint.protocol,
                                )
                            {
                                ui.colored_label(
                                    eframe::egui::Color32::from_rgb(230, 160, 60),
                                    eframe::egui::RichText::new(warning).small(),
                                );
                            }
                        }
                        ui.separator();
                        self.show_file_browser(ui);
                    }
                    // Deliberately not `show_file_browser`. With nothing bound
                    // it falls back to a *local* browser and rebinds the
                    // provenance to Local — so a pane headed "Remote" would
                    // list this machine, and the drop targeting would follow
                    // it.
                    None => {
                        ui.heading(format!("{} Remote", egui_phosphor::regular::HARD_DRIVES));
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            eframe::egui::RichText::new("Choose a session above and press Browse.")
                                .italics()
                                .weak(),
                        );
                    }
                }
            });
        });
        // One keyboard owner for both panes; the keys act on the pane last
        // touched, and Tab or Ctrl+Left/Right moves between them.
        let area = ui.min_rect();
        // Like a terminal, the workspace takes the keyboard back when its tab
        // is showing and nothing else holds it, so its panes are reachable
        // without a click.
        let unclaimed = matches!(self.active_tab, TabView::Sftp)
            && ui.ctx().memory(|memory| memory.focused()).is_none();
        let take = std::mem::take(&mut self.sftp.focus_workspace) || unclaimed;
        if listing_keyboard_owner(
            ui,
            area,
            workspace_keyboard_id(),
            WORKSPACE_KEYBOARD_ACCESSIBLE_NAME,
            take,
            true,
        ) {
            self.workspace_keys(ui);
        }
    }

    /// One file pane, drawn as a distinct surface rather than on the window.
    ///
    /// The two panes show two different machines, and dragging between them
    /// moves real files, so which one the pointer is over has to be obvious at
    /// a glance. Sharing the window's background made the listings run into it
    /// and into each other. This uses the theme's inset fill — the same colour
    /// text-edit and deep-inset backgrounds already use — so it reads as
    /// recessed in every built-in scheme and in a user's custom one, rather
    /// than being a hard-coded grey that only suits the dark themes.
    pub(super) fn file_pane_frame(
        ui: &mut eframe::egui::Ui,
        id: &str,
        contents: impl FnOnce(&mut eframe::egui::Ui),
    ) {
        use eframe::egui::{CornerRadius, Frame, Margin, Stroke};

        let visuals = ui.visuals();
        let frame = Frame::new()
            .fill(visuals.extreme_bg_color)
            .stroke(Stroke::new(
                1.0_f32,
                visuals.widgets.noninteractive.bg_stroke.color,
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 6));
        frame.show(ui, |ui| {
            ui.push_id(id, |ui| {
                // Fill the column: without this the frame shrinks to its
                // contents and the two panes end up different heights.
                ui.set_min_size(ui.available_size());
                contents(ui);
            });
        });
    }

    /// The SFTP browser in its own operating-system window.
    ///
    /// An `egui::Window` is drawn inside the main window and cannot leave it,
    /// which is what made the browser feel bound to the terminal. A viewport is
    /// a real window the window manager owns: it can be moved to another
    /// monitor, tiled beside the terminal, and focused independently.
    ///
    /// Immediate rather than deferred on purpose. A deferred viewport's
    /// callback is `Fn + Send + Sync + 'static`, so it cannot borrow the
    /// application state this UI reads and mutates; an immediate one is
    /// `FnOnce` called within this frame, so `&mut self` works and there is no
    /// second copy of the browser state to keep in step.
    ///
    /// Where a backend cannot give us a second native window, egui embeds the
    /// viewport in this one instead of failing — the browser is then exactly
    /// the pop-over it used to be.
    /// Dual-pane transfers: a local file browser beside the remote one,
    /// with one-click upload/download between the two current selections
    /// and directories. Shown once a remote SFTP browser is open.
    /// The transfer panel: every queued/running/finished transfer with
    /// its status, a Cancel button for in-flight transfers, and the error
    /// text on failure.
    pub(super) fn show_transfer_panel(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::Color32;

        // Snapshot owned rows first so the model borrow is released before
        // we mutate cancellation state.
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            TransferId,
            String,
            TransferStatus,
            Option<String>,
            (u64, Option<u64>),
            Option<FileOperationPlan>,
        )> = self
            .model
            .transfer_entries()
            .iter()
            .map(|transfer| {
                let progress = transfer.progress();
                // The plan is only needed for retrying failed transfers.
                let plan =
                    (transfer.status() == TransferStatus::Failed).then(|| transfer.plan().clone());
                (
                    transfer.id(),
                    transfer.describe(),
                    transfer.status(),
                    transfer.last_error().map(str::to_string),
                    (progress.bytes_transferred, progress.total_bytes),
                    plan,
                )
            })
            .collect();
        if rows.is_empty() {
            return;
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.heading("Transfers");
            let any_finished = rows.iter().any(|(_, _, status, _, _, _)| {
                matches!(
                    status,
                    TransferStatus::Completed | TransferStatus::Failed | TransferStatus::Cancelled
                )
            });
            if any_finished && ui.small_button("Clear finished").clicked() {
                // Prune the retry-session map alongside the panel rows.
                for (id, _, status, _, _, _) in &rows {
                    if !matches!(status, TransferStatus::Pending | TransferStatus::Running) {
                        self.transfers.browser.clear_transfer(*id);
                    }
                }
                self.model.clear_finished_transfers();
            }
        });
        let mut cancel_id: Option<TransferId> = None;
        let mut retry: Option<(String, FileOperationPlan)> = None;
        for (id, description, status, error, (bytes, total), plan) in &rows {
            ui.horizontal(|ui| {
                let (label, color) = match status {
                    TransferStatus::Pending => ("queued", Color32::from_rgb(150, 150, 150)),
                    TransferStatus::Running => ("running", Color32::from_rgb(110, 170, 230)),
                    TransferStatus::Completed => ("done", Color32::from_rgb(110, 190, 110)),
                    TransferStatus::Failed => ("failed", Color32::from_rgb(220, 90, 90)),
                    TransferStatus::Cancelled => ("cancelled", Color32::from_rgb(210, 150, 60)),
                };
                ui.colored_label(color, label);
                ui.label(eframe::egui::RichText::new(description).monospace());
                // Live readout while running: percentage when the total is
                // known (downloads with a known remote size), else bytes.
                if *status == TransferStatus::Running && *bytes > 0 {
                    let readout = match total {
                        Some(total) if *total > 0 => format!(
                            "{}% ({} / {})",
                            (bytes.saturating_mul(100) / total).min(100),
                            format_size(*bytes),
                            format_size(*total)
                        ),
                        _ => format_size(*bytes),
                    };
                    ui.label(readout);
                }
                if matches!(status, TransferStatus::Pending | TransferStatus::Running)
                    && self.transfers.browser.cancel_for_transfer(*id).is_some()
                    && ui.small_button("Cancel").clicked()
                {
                    cancel_id = Some(*id);
                }
                // Failed transfers whose owning session is still known
                // can be re-run as a fresh queue entry.
                if *status == TransferStatus::Failed {
                    if let (Some(session), Some(plan)) =
                        (self.transfers.browser.session_for_transfer(*id), plan)
                    {
                        if ui.small_button("Retry").clicked() {
                            retry = Some((session.to_string(), plan.clone()));
                        }
                    }
                }
            });
            if let Some(error) = error {
                ui.colored_label(
                    Color32::from_rgb(220, 90, 90),
                    format!("  \u{21b3} {error}"),
                );
            }
        }
        if let Some(id) = cancel_id {
            // Signal the background thread to kill its sftp child; the
            // resulting Cancelled event flips the queue entry's status.
            if let Some(flag) = self.transfers.browser.cancel_for_transfer(id) {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if let Some((session, plan)) = retry {
            self.sftp.operation = draft_from_plan(&session, &plan);
            self.execute_sftp_operation(&ui.ctx().clone());
        }
        // A running transfer's status only changes via a background event,
        // so keep repainting while any transfer is in flight.
        if rows.iter().any(|(_, _, status, _, _, _)| {
            matches!(status, TransferStatus::Running | TransferStatus::Pending)
        }) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    /// The local half of the dual pane.
    ///
    /// Always populated: a local listing is a `read_dir` and costs nothing, so
    /// this side is on screen and usable while the remote side is still
    /// connecting.
    pub(super) fn show_sftp_local_pane(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{Grid, RichText};

        extend_listing_text(ui);
        let now = std::time::SystemTime::now();
        let (keyed, scroll_to) = self.workspace_row_cues(ui.ctx(), SftpPane::Local);
        let local = self
            .sftp
            .local_browser
            .get_or_insert_with(FileBrowser::local);
        ui.horizontal(|ui| {
            if ui.button("Up").clicked() {
                local.go_up();
            }
            if ui.button("Home").clicked() {
                local.go_home();
            }
            if ui.button("Refresh").clicked() {
                local.refresh();
            }
            // Cut to the pane, whole on hover: shown in full, a deep path set
            // the pane's width, so it ran under the remote pane and took the
            // action buttons with it.
            let path = local.path().display().to_string();
            ui.add(eframe::egui::Label::new(RichText::new(&path).monospace()).truncate())
                .on_hover_text(path);
        });
        // Leave the action area the height it needed last frame. Without this the
        // list takes every pixel and pushes the buttons, the open-for-editing
        // list and the overwrite prompt off the bottom of the window, where a
        // long directory made them unreachable.
        let reserve_id = ui.make_persistent_id("sftp-local-action-height");
        let reserved: f32 = ui.data(|data| data.get_temp(reserve_id)).unwrap_or(0.0_f32);
        let list_height = (ui.available_height() - reserved).max(60.0_f32);
        let local_pane = listing_scroll_area("local-transfer-pane")
            .max_height(list_height)
            .show(ui, |ui| {
                listing_rows(ui, |ui| {
                    let mut open_dir: Option<String> = None;
                    let mut select: Option<String> = None;
                    let mut go_up = false;
                    // The same five columns the remote pane has. The data was always
                    // there on `DirEntryInfo`; this side simply never drew it.
                    let columns = file_listing_columns(ui, 16.0);
                    Grid::new("sftp_local_entries")
                        .num_columns(columns.len())
                        .striped(true)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            file_listing_header(ui, &columns);
                            if local.path().parent().is_some()
                                && file_listing_parent_row(ui, &columns)
                            {
                                go_up = true;
                            }
                            for entry in local.entries() {
                                let path = local.path().join(&entry.name);
                                let selected = local.selected_path() == Some(path.as_path());
                                let is_dir =
                                    entry.kind == crate::file_browser::EntryKind::Directory;
                                // The same icon vocabulary as every other listing: a
                                // folder is a folder whichever pane it is in.
                                let label = format!(
                                    "{} {}",
                                    file_entry_icon(entry.kind),
                                    entry.display_name()
                                );
                                // Painted by the selectable label; interacted with only
                                // through the drag source, which is registered second and
                                // so wins the hit test. See `draggable_file_row`.
                                let rect = ui.selectable_label(selected, label).rect;
                                let response = draggable_file_row(
                                    ui,
                                    rect,
                                    ui.make_persistent_id(("local-row", &entry.name)),
                                    || FileDragPayload {
                                        from_remote: false,
                                        path,
                                        more: Vec::new(),
                                    },
                                )
                                .on_hover_ui(|ui| entry_hover_card(ui, entry, now));
                                if keyed && selected {
                                    ui.painter().rect_stroke(
                                        rect.expand(1.0),
                                        2.0,
                                        ui.visuals().selection.stroke,
                                        eframe::egui::StrokeKind::Middle,
                                    );
                                }
                                if scroll_to.as_deref() == Some(entry.name.as_str()) {
                                    response.scroll_to_me(None);
                                }
                                if response.double_clicked() && is_dir {
                                    open_dir = Some(entry.name.clone());
                                } else if response.clicked() {
                                    select = Some(entry.name.clone());
                                }
                                file_listing_cells(ui, entry, now, &columns);
                            }
                        });
                    // `go_up` counts as a touch: clicking the `..` row is this
                    // pane taking focus just as clicking a file row is.
                    let touched = open_dir.is_some() || select.is_some() || go_up;
                    if go_up {
                        local.go_up();
                    } else if let Some(name) = open_dir {
                        local.enter(&name);
                    } else if let Some(name) = select {
                        let _ = local.select_entry(&name);
                    }
                    touched
                })
            });
        if local_pane.inner {
            self.sftp.focus_pane = SftpPane::Local;
            self.sftp.focus_workspace = true;
        }
        let local_selection = local.selected_path().map(std::path::Path::to_path_buf);
        let actions = ui.scope(|ui| {
            // The whole pane is the drop target, not any one row: the destination of
            // a copy is a directory, and that is what the pane is showing.
            let dropped_from_remote = file_drop_zone(
                ui,
                local_pane.inner_rect,
                eframe::egui::Id::unique("local-pane-drop"),
                false,
            );

            // One-click transfers between the panes. If the destination name
            // already exists, hold the transfer and ask for an explicit
            // overwrite/rename/skip decision instead of silently clobbering.
            let remote_dir = self
                .sftp
                .file_browser
                .as_ref()
                .map(|remote| remote.path().to_path_buf());
            let remote_selection = self
                .sftp
                .file_browser
                .as_ref()
                .and_then(|remote| remote.selected_path().map(std::path::Path::to_path_buf));
            let browser_session = remote_file_drop_session(
                self.transfers.browser.browser_session(),
                self.transfers.browser.browser_provenance(),
            )
            .map(str::to_owned);
            if self.sftp.pending_transfer.as_ref().is_some_and(|pending| {
                !browser_operation_matches(
                    &pending.operation,
                    self.transfers.browser.browser_session(),
                    self.transfers.browser.browser_provenance(),
                )
            }) {
                self.sftp.pending_transfer = None;
            }
            let mut run = false;
            let mut upload_local: Option<std::path::PathBuf> = None;
            let mut download_remote: Option<std::path::PathBuf> = None;
            let mut edit_remote: Option<(String, String)> = None;
            // Wrapped: in a window narrower than the three buttons, the last
            // ran under the remote pane and could not be clicked.
            ui.horizontal_wrapped(|ui| {
                let upload = eframe::egui::Button::new("Upload selected \u{2192} remote dir");
                if ui
                    .add_enabled(
                        local_selection.is_some()
                            && remote_dir.is_some()
                            && browser_session.is_some(),
                        upload,
                    )
                    .clicked()
                {
                    upload_local = local_selection.clone();
                }
                let download = eframe::egui::Button::new("Download selected \u{2190} local dir");
                if ui
                    .add_enabled(
                        remote_selection.is_some() && browser_session.is_some(),
                        download,
                    )
                    .clicked()
                {
                    download_remote = remote_selection.clone();
                }
                // Phosphor's pencil: U+270E is in none of the bundled fonts and
                // drew as an empty box.
                let edit = eframe::egui::Button::new(format!(
                    "Edit locally {}",
                    egui_phosphor::regular::PENCIL_SIMPLE
                ));
                if ui
                    .add_enabled(
                        remote_selection.is_some() && browser_session.is_some(),
                        edit,
                    )
                    .on_hover_text(
                        "Download the file, open it in $EDITOR, and offer to upload edits",
                    )
                    .clicked()
                {
                    if let Some(remote_path) = &remote_selection {
                        let is_dir = self
                            .sftp
                            .file_browser
                            .as_ref()
                            .map(|remote| {
                                remote.entries().iter().any(|entry| {
                                    entry.kind == crate::file_browser::EntryKind::Directory
                                        && remote.path().join(&entry.name) == *remote_path
                                })
                            })
                            .unwrap_or(false);
                        if is_dir {
                            self.notices.error(
                                "only files can be edited locally, not directories".to_string(),
                            );
                        } else if let Some(session_name) = &browser_session {
                            edit_remote =
                                Some((session_name.clone(), remote_path.display().to_string()));
                        }
                    }
                }
            });
            if let Some(local_path) = upload_local {
                self.upload_local_entry(&ui.ctx().clone(), &local_path);
            }
            // A drag out of the remote listing and into the local pane is the same
            // copy the Download button performs, so it goes through the same path
            // and gets the same conflict prompt.
            if let Some(remote_path) = dropped_from_remote {
                let local_dir = self.local_pane_dir();
                self.download_remote_entry(&ui.ctx().clone(), &remote_path, &local_dir);
            }
            if let Some(remote_path) = download_remote {
                let local_dir = self.local_pane_dir();
                self.download_remote_entry(&ui.ctx().clone(), &remote_path, &local_dir);
            }
            if let Some((session, remote)) = edit_remote {
                self.edit_remote_file(&ui.ctx().clone(), &session, &remote);
            }
            let open_edits = self.transfers.browser.active_edits().to_vec();
            let saves = &self.remote_edit.saves;
            if let Some(action) =
                open_edits_strip(ui, &open_edits, |edit| saves.unsent(&edit.local_path))
            {
                self.apply_open_edit_action(ui.ctx(), action);
            }
            if let Some(choice) = self
                .sftp
                .pending_transfer
                .as_ref()
                .and_then(|pending| conflict_prompt(ui, pending))
            {
                run |= self.resolve_pending_transfer(choice);
            }
            if run {
                let _ = self.execute_sftp_operation(&ui.ctx().clone());
                if let Some(local) = self.sftp.local_browser.as_mut() {
                    local.refresh();
                }
            }
        });
        // Remember what it cost, so next frame reserves exactly that much.
        ui.data_mut(|data| data.insert_temp(reserve_id, actions.response.rect.height()));
    }

    /// Answer the held name-clash question: `true` when the transfer it held
    /// is now [`Self::sftp_operation`], ready to run.
    pub(super) fn resolve_pending_transfer(&mut self, choice: ConflictChoice) -> bool {
        let Some(pending) = self.sftp.pending_transfer.take() else {
            return false;
        };
        self.sftp.operation = match choice {
            ConflictChoice::Overwrite => pending.operation,
            ConflictChoice::Rename => pending.renamed,
            ConflictChoice::Skip => return false,
        };
        true
    }

    /// The raw operation form, demoted to a collapsed Advanced section.
    ///
    /// Everyday operations belong on the listing rows, which already know the
    /// session and the path. What is left here is the plan-then-execute split
    /// itself - a real audit trail, and the only way to reach a path that is not
    /// in the current listing - so it stays available, just not in the way.
    pub(super) fn show_sftp_operation_drafts(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{CollapsingHeader, Grid, RichText};

        ui.add_space(8.0);
        CollapsingHeader::new("Advanced: build an operation by hand")
            .id_salt("sftp-operation-drafts")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(concat!(
                        "Right-click a listing row for download, rename and delete - it fills ",
                        "the session and path in for you. This form is for a path that is not ",
                        "in the listing, and for seeing the sftp batch a plan turns into ",
                        "before it runs."
                    ))
                    .weak(),
                );
                ui.add_space(6.0);
                Grid::new("sftp_operation_draft")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Session");
                        ui.text_edit_singleline(&mut self.sftp.operation.session_name);
                        ui.end_row();
                        ui.label("Remote path");
                        ui.text_edit_singleline(&mut self.sftp.operation.remote_path);
                        ui.end_row();
                        ui.label("New remote path (rename)");
                        ui.text_edit_singleline(&mut self.sftp.operation.new_remote_path);
                        ui.end_row();
                        ui.label("Local path (upload/download)");
                        ui.text_edit_singleline(&mut self.sftp.operation.local_path);
                        ui.end_row();
                        ui.label("Confirmed destructive action");
                        checkbox(
                            ui,
                            &mut self.sftp.operation.confirmed,
                            "I understand this may change remote files",
                        );
                        ui.end_row();
                    });
                ui.horizontal_wrapped(|ui| {
                    for (label, action) in [
                        ("Plan mkdir", SftpOperationAction::Mkdir),
                        ("Plan delete", SftpOperationAction::Delete),
                        ("Plan rename", SftpOperationAction::Rename),
                        ("Plan upload", SftpOperationAction::Upload),
                        ("Plan download", SftpOperationAction::Download),
                    ] {
                        if ui.button(label).clicked() {
                            self.preview_sftp_operation(action);
                        }
                    }
                    if ui.button("Execute planned operation").clicked() {
                        let _ = self.execute_sftp_operation(&ui.ctx().clone());
                    }
                });
                if let Some(preview) = &self.sftp.operation_preview {
                    ui.label(RichText::new(format!("Batch preview: {preview}")).monospace());
                }
            });
    }

    /// The dialog a listing row's Rename, Delete or New folder opens.
    ///
    /// A real confirmation step, which is what a persistent "I understand this
    /// may change remote files" tickbox never was: it names the exact path, it
    /// appears in response to the action rather than sitting armed beside it, and
    /// it goes away again once answered.
    pub(super) fn show_sftp_entry_prompt(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Color32, Key, RichText, Window};

        let Some(mut prompt) = self.sftp.entry_prompt.clone() else {
            return;
        };
        let mut open = true;
        let mut commit = false;
        let mut cancel = false;
        let dialog_id = eframe::egui::Id::unique("sftp-entry-prompt-keyboard");

        // Modal: this dialog is the confirmation for an irreversible action, so
        // the rest of the window must not accept a stray click behind it.
        paint_modal_scrim(ctx, eframe::egui::Id::unique("sftp-entry-prompt"));
        let dialog = Window::new(prompt.action.prompt_title())
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .open(&mut open)
            .show(ctx, |ui| {
                // The dialog's first focusable widget, when it is not the
                // commit button: the name field, or the recursive checkbox.
                let mut ring_first: Option<eframe::egui::Response> = None;
                ui.label(RichText::new(&prompt.session_name).strong());
                // Verbatim and monospaced: the whole point of a confirmation is
                // being able to read exactly which path it applies to.
                ui.label(RichText::new(&prompt.remote_path).monospace());
                // A selection: every path, up to a screenful, then a count.
                const LISTED: usize = 8;
                for (path, _) in prompt.more.iter().take(LISTED) {
                    ui.label(RichText::new(path).monospace());
                }
                if prompt.more.len() > LISTED {
                    ui.label(format!("and {} more", prompt.more.len() - LISTED));
                }
                ui.add_space(8.0);
                let any_directory =
                    prompt.directory || prompt.more.iter().any(|(_, directory)| *directory);

                match prompt.action {
                    SftpPromptAction::Delete if !prompt.more.is_empty() => {
                        let count = prompt.more.len() + 1;
                        let warning = if any_directory && !prompt.recursive_delete {
                            format!(
                                "Delete these {count} items? Folders among them must already \
                                 be empty."
                            )
                        } else {
                            format!("Delete these {count} items? This cannot be undone.")
                        };
                        ui.colored_label(Color32::from_rgb(230, 160, 60), warning);
                        if any_directory {
                            ui.add_space(4.0);
                            checkbox(
                                ui,
                                &mut prompt.recursive_delete,
                                "Also delete everything inside the folders",
                            );
                        }
                    }
                    SftpPromptAction::Delete => {
                        let warning = match (prompt.directory, prompt.recursive_delete) {
                            (true, true) => {
                                "Delete this directory and everything inside it? \
                                 This cannot be undone."
                            }
                            (true, false) => {
                                "Delete this directory? It must already be empty - \
                                 sftp has no recursive remove of its own."
                            }
                            (false, _) => "Delete this file? This cannot be undone.",
                        };
                        ui.colored_label(Color32::from_rgb(230, 160, 60), warning);
                        if prompt.directory {
                            ui.add_space(4.0);
                            ring_first = Some(
                                checkbox(
                                    ui,
                                    &mut prompt.recursive_delete,
                                    "Also delete everything inside it",
                                )
                                .on_hover_text(
                                    "Lists the directory and removes its contents leaf-first. \
                                 One round trip per subdirectory, and no way back.",
                                ),
                            );
                        }
                    }
                    SftpPromptAction::Rename | SftpPromptAction::NewFolder => {
                        ui.label(if prompt.action == SftpPromptAction::Rename {
                            "New name"
                        } else {
                            "Folder name"
                        });
                        let field = ui.text_edit_singleline(&mut prompt.name);
                        ring_first = Some(field.clone());
                        // Focus once, on the frame the dialog first appears, so
                        // the name can be typed without reaching for the mouse,
                        // but only once, so a click elsewhere in the dialog is
                        // not undone.
                        dialog_take_keyboard(dialog_id, &field);
                        if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                            commit = true;
                        }
                        // Say why it will not commit, rather than leaving a
                        // disabled button with no explanation.
                        if let Err(problem) = validate_remote_name(&prompt.name) {
                            if !prompt.name.trim().is_empty() {
                                ui.colored_label(Color32::from_rgb(230, 160, 60), problem);
                            }
                        }
                    }
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ready =
                        !prompt.action.needs_name() || validate_remote_name(&prompt.name).is_ok();
                    let commit_button = eframe::egui::Button::new(prompt.action.commit_label());
                    // Destructive actions get no accent: the safe way out should
                    // be the one that looks default.
                    let commit_response = ui.add_enabled(ready, commit_button);
                    let cancel_response = ui.button("Cancel");
                    // A delete has no field: the keyboard starts on Cancel.
                    if !prompt.action.needs_name() {
                        dialog_take_keyboard(
                            dialog_id,
                            dialog_default(
                                crate::controllers::dialog_focus::Dialog::DeleteRemote,
                                &commit_response,
                                &cancel_response,
                            ),
                        );
                    }
                    dialog_focus_ring(
                        ring_first.as_ref().unwrap_or(&commit_response),
                        &cancel_response,
                    );
                    if commit_response.clicked() {
                        commit = true;
                    }
                    if cancel_response.clicked() {
                        cancel = true;
                    }
                });
            });
        // Above the scrim, whatever the areas' relative z-order happened to be.
        if let Some(dialog) = &dialog {
            ctx.move_to_top(dialog.response.layer_id);
        }
        // Escape backs out, which is the reflex for a dialog that blocks.
        if dialog_escape(ctx) {
            cancel = true;
        }

        if commit || cancel || !open {
            self.dialog_give_keyboard_back(ctx, dialog_id);
        }
        if commit {
            self.run_sftp_entry_prompt(ctx, &prompt);
            self.sftp.entry_prompt = None;
        } else if cancel || !open {
            self.sftp.entry_prompt = None;
        } else {
            // Keep whatever was typed for the next frame.
            self.sftp.entry_prompt = Some(prompt);
        }
    }
}
