//! Tools, snippets and files sidebars.

use super::*;

/// The icon of one of [`SECTIONS`] on the Tools sidebar.
fn section_icon(section: &str) -> &'static str {
    use egui_phosphor::regular as ph;

    match section {
        "Local Terminal" => ph::TERMINAL_WINDOW,
        "SSH Sessions" => ph::DESKTOP_TOWER,
        "SFTP Browser" => ph::FOLDER_OPEN,
        "Secure Credentials" => ph::LOCK,
        "Port Forwarding" => ph::PLUGS_CONNECTED,
        "Network Tools" => ph::TOOLBOX,
        "X11 / Remote GUI" => ph::MONITOR,
        "Settings" => ph::GEAR_SIX,
        _ => "",
    }
}

impl NativeWorkstationApp {
    pub(super) fn show_tools_sidebar(&mut self, ui: &mut eframe::egui::Ui) {
        let modern = skin(ui.ctx());
        ui.heading("Tools");
        if modern.is_some() {
            ui.spacing_mut().item_spacing.y = 1.0;
        } else {
            ui.label("Open a workstation tool");
            ui.separator();
        }
        for (group, sections) in [
            (
                "Terminal",
                &["Local Terminal", "SSH Sessions", "SFTP Browser"][..],
            ),
            ("Network", &["Network Tools", "Port Forwarding"][..]),
            ("Security", &["Secure Credentials", "X11 / Remote GUI"][..]),
            ("Configure", &["Settings"][..]),
        ] {
            match &modern {
                Some(skin) => section_label(ui, skin, group),
                None => {
                    ui.label(eframe::egui::RichText::new(group).small().strong());
                }
            }
            for section in sections {
                let button = match &modern {
                    Some(skin) => row_button(
                        ui,
                        skin,
                        &Row {
                            icon: section_icon(section),
                            icon_color: skin.weak,
                            text: section,
                            note: "",
                            selected: false,
                        },
                    ),
                    None => ui.button(*section),
                };
                if button.clicked() {
                    self.open_section(section);
                }
            }
            ui.add_space(4.0);
        }
    }

    pub(super) fn show_snippets_sidebar(&mut self, ui: &mut eframe::egui::Ui) {
        ui.heading("Snippets");
        let active_terminal = match self.active_tab {
            TabView::Terminal(index) if index < self.terminal_tabs.len() => Some(index),
            _ => None,
        };
        let modern = skin(ui.ctx());
        if self.prefs.snippets.is_empty() {
            ui.label("No snippets saved.");
            if ui.button("Create one in Settings").clicked() {
                self.open_section("Settings");
            }
            return;
        }
        ui.label(if active_terminal.is_some() {
            "Send to the active terminal"
        } else {
            "Open a terminal to send a snippet"
        });
        if modern.is_some() {
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 1.0;
        } else {
            ui.separator();
        }
        let snippets: Vec<(String, String, bool)> = self
            .prefs
            .snippets
            .iter()
            .map(|snippet| {
                (
                    snippet.name.clone(),
                    snippet.command.replace(['\r', '\n'], " "),
                    snippet.auto_run,
                )
            })
            .collect();
        for (name, command, auto_run) in snippets {
            let response = match &modern {
                Some(skin) => {
                    let row = Row {
                        icon: egui_phosphor::regular::CODE,
                        icon_color: skin.weak,
                        text: &name,
                        note: "",
                        selected: false,
                    };
                    ui.add_enabled_ui(active_terminal.is_some(), |ui| row_button(ui, skin, &row))
                        .inner
                }
                None => ui.add_enabled(active_terminal.is_some(), eframe::egui::Button::new(&name)),
            };
            response.clone().on_hover_text(format!(
                "{}{}",
                command,
                if auto_run {
                    " (runs immediately)"
                } else {
                    " (edit first)"
                }
            ));
            if response.clicked() {
                self.send_snippet(
                    active_terminal.expect("enabled only with a terminal"),
                    &name,
                );
            }
        }
        if modern.is_some() {
            ui.add_space(6.0);
        } else {
            ui.separator();
        }
        if ui.small_button("Manage snippets").clicked() {
            self.open_section("Settings");
        }
    }

    /// This machine's files, for a tab that has no remote side.
    ///
    /// A local terminal has no session to browse, so the files rail used to
    /// bounce straight back to Sessions — the one mode a local shell most
    /// wants was the one it could not have. There is nothing to upload or
    /// download here and no second machine to confuse it with, so this is a
    /// plain explorer: the same five columns, navigation, and nothing else.
    /// The local files pane's three navigation buttons, as an intent.
    ///
    /// Recorded rather than acted on, because the header and the listing are
    /// separate closures and only one of them may hold the browser mutably.
    /// The *methods* are what is deferred, not a resolved path: `refresh` and
    /// `go_up` are not `go_to` in disguise — they word their errors
    /// differently, and `go_up` deliberately moves before it lists.
    pub(super) fn local_files_nav(browser: &mut FileBrowser, nav: LocalFilesNav) {
        match nav {
            LocalFilesNav::Up => {
                browser.go_up();
            }
            LocalFilesNav::Home => browser.go_home(),
            LocalFilesNav::Refresh => browser.refresh(),
        }
    }

    /// The files pane's three regions: a header that stays put, a listing that
    /// fills what is left, and a footer holding the pane's own actions.
    ///
    /// `show_sftp_workspace` states the rule these panes were breaking: a
    /// listing that fills the height it is given needs a *bounded* region, and
    /// nested inside a scrolling parent it is handed unbounded height instead.
    /// Both sidebar files panes sat inside the sidebar's `ScrollArea::both()`,
    /// which had three consequences:
    ///
    /// - The listing was only as tall as its rows, so a short directory left
    ///   dead space and a long one pushed the pane's own button off the bottom
    ///   of the scroll, reachable only by scrolling past every file.
    /// - The single horizontal bar belonged to the *whole* mode, so scrolling
    ///   sideways to read a long filename dragged the heading, the path, the
    ///   Follow checkbox and the workspace button along with it.
    /// - The header scrolled away vertically, so you could lose track of which
    ///   host and directory you were looking at.
    ///
    /// **Only the footer is a panel, and that is deliberate.** A
    /// `Panel` is not sized to its content on the frame it first
    /// appears: `show_inside_dyn` starts from `interact_size.y` (18pt) plus its
    /// frame margins, calls `set_clip_rect` so anything taller is hidden rather
    /// than overflowing, and only *then* stores the content rect for the next
    /// frame to read. So a panel holding this header — a heading, a session
    /// name, a path and a toolbar row — would draw clipped to one row on its
    /// first frame, and would do it again every time the conditional `Follow`
    /// button appeared and changed the header's height. The header is therefore
    /// ordinary flow, which cannot be clipped and is never a frame stale. The
    /// footer is a fixed row of small buttons, so its measurement settles once
    /// and stays; `default_height` covers that first frame anyway.
    ///
    /// Every frame is `Frame::NONE`: the sidebar paints a gradient behind all
    /// of this, and a panel's default fill would show as a flat band across it.
    pub(super) fn files_pane_layout(
        ui: &mut eframe::egui::Ui,
        id: &str,
        header: impl FnOnce(&mut eframe::egui::Ui),
        listing: impl FnOnce(&mut eframe::egui::Ui),
        footer: impl FnOnce(&mut eframe::egui::Ui),
    ) {
        use eframe::egui::{CentralPanel, Frame};

        header(ui);
        ui.separator();

        // Claimed before the central region, so the listing is handed what is
        // left rather than taking everything and pushing this off the bottom.
        let footer_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y * 2.0;
        bottom_bar(ui, &format!("{id}-actions"))
            .frame(line_within(Frame::NONE, LINE_ABOVE))
            .default_size(footer_height)
            .show(ui, |ui| {
                ui.separator();
                footer(ui);
            });
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            // Names extend rather than wrap, so a long one has to be
            // reachable sideways. This is the scroll area that bar belongs
            // to: it moves the rows and nothing else.
            extend_listing_text(ui);
            // `auto_shrink` off is the point of the whole layout: without
            // it the listing shrinks to its rows instead of filling the
            // region, which is what left the dead space under a short
            // directory.
            listing_scroll_area(format!("{id}-listing")).show(ui, |ui| listing_rows(ui, listing));
        });
    }

    pub(super) fn show_local_files_sidebar(&mut self, ui: &mut eframe::egui::Ui) {
        let now = std::time::SystemTime::now();
        let mut open_workspace = false;
        // Read before the regions so none of the closures needs `self`, and
        // applied after them: `enter` and `select_entry` want `&mut`, and the
        // listing still holds the browser while it draws.
        let local = self
            .sftp
            .local_browser
            .get_or_insert_with(FileBrowser::local);
        let mut nav: Option<LocalFilesNav> = None;
        let mut parent_clicked = false;
        let mut open_dir: Option<String> = None;
        let mut select: Option<String> = None;
        let single_click_open = self.prefs.sidebar_single_click_open;

        Self::files_pane_layout(
            ui,
            "local-files-sidebar",
            |ui| {
                ui.heading("Local files");
                ui.label(
                    eframe::egui::RichText::new(local.path().display().to_string()).monospace(),
                );
                use egui_phosphor::regular as ph;
                let modern = skin(ui.ctx()).is_some();
                quiet_controls(ui);
                ui.horizontal(|ui| {
                    for (icon, name, target) in [
                        (ph::ARROW_BEND_LEFT_UP, "Up", LocalFilesNav::Up),
                        (ph::HOUSE, "Home", LocalFilesNav::Home),
                        (ph::ARROW_CLOCKWISE, "Refresh", LocalFilesNav::Refresh),
                    ] {
                        let button = if modern {
                            let button = ui.button(icon).on_hover_text(name);
                            accessible_name(&button, name);
                            button
                        } else {
                            ui.small_button(name)
                        };
                        if button.clicked() {
                            nav = Some(target);
                        }
                    }
                });
            },
            |ui| {
                let columns = file_listing_columns(ui, 12.0);
                eframe::egui::Grid::new("local_files_sidebar_entries")
                    .num_columns(columns.len())
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        file_listing_header(ui, &columns);
                        if local.path().parent().is_some() && file_listing_parent_row(ui, &columns)
                        {
                            // A separate flag from the header's `nav`: both
                            // closures are arguments to one call, so they
                            // cannot borrow the same variable mutably.
                            parent_clicked = true;
                        }
                        for entry in local.entries() {
                            let path = local.child(&entry.name);
                            let selected = local.selected_path() == Some(path.as_path());
                            let label =
                                format!("{} {}", file_entry_icon(entry.kind), entry.display_name());
                            let row = ui
                                .selectable_label(selected, label)
                                .on_hover_ui(|ui| entry_hover_card(ui, entry, now));
                            if entry.kind == EntryKind::Directory
                                && opens_folder(single_click_open, &row)
                            {
                                open_dir = Some(entry.name.clone());
                            } else if row.clicked() {
                                select = Some(entry.name.clone());
                            }
                            file_listing_cells(ui, entry, now, &columns);
                        }
                    });
                if let Some(error) = local.error() {
                    ui.colored_label(eframe::egui::Color32::LIGHT_RED, error);
                }
            },
            |ui| {
                // The same footer as the remote pane: this is one sidebar slot
                // with two sources, and the workspace it opens has a local pane
                // of its own.
                if ui.small_button("Open full SFTP workspace").clicked() {
                    open_workspace = true;
                }
            },
        );

        // The `..` row is the same action as the header's Up button, so it
        // routes through the same intent rather than a second code path.
        let nav = if parent_clicked {
            Some(LocalFilesNav::Up)
        } else {
            nav
        };
        if let Some(name) = open_dir {
            local.enter(&name);
        } else if let Some(name) = select {
            let _ = local.select_entry(&name);
        } else if let Some(nav) = nav {
            Self::local_files_nav(local, nav);
        }
        if open_workspace {
            self.open_section("SFTP Browser");
        }
    }

    pub(super) fn show_remote_files_sidebar(
        &mut self,
        ui: &mut eframe::egui::Ui,
        session_name: &str,
    ) {
        use crate::controllers::multi_select::ClickKind;

        if !contextual_browser_matches(
            session_name,
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        ) {
            // Nothing to lay out yet, so this stays a plain column.
            ui.heading("Remote files");
            ui.label(format!("Connect the file browser for {session_name}."));
            if self.prefs.sftp_pane_on_connect {
                // Says why the pane is sitting empty rather than looking broken:
                // it connects itself as soon as the shell says where it is.
                ui.label(
                    eframe::egui::RichText::new(
                        "Connects on its own once the shell reports its directory.",
                    )
                    .weak(),
                );
            }
            if ui.small_button("Connect remote files").clicked() {
                self.open_contextual_sftp_browser(session_name);
            }
            return;
        }
        let now = std::time::SystemTime::now();
        let transfer_endpoint = self
            .model
            .session(session_name)
            .and_then(crate::controllers::remote_transfer::endpoint);
        let Some(browser) = self.sftp.file_browser.as_ref() else {
            ui.heading("Remote files");
            ui.label("The connected browser is unavailable; reconnect remote files.");
            return;
        };
        // Whole entries, not a reduction to "is it a directory": this listing
        // shows the same five columns as every other one, and it cannot do
        // that from a name and a kind.
        let base = browser.path().to_path_buf();
        // The selection belongs to the folder it was made in.
        let mut selection = std::mem::take(&mut self.sidebar.selection);
        if self.sidebar.selection_dir.as_deref() != Some(base.as_path()) {
            selection.clear();
            self.sidebar.rename = None;
            self.sidebar.pending_rename = None;
        }
        self.sidebar.selection_dir = Some(base.clone());
        let mut rename = self.sidebar.rename.take();
        let mut pending_rename = self.sidebar.pending_rename.take();
        // The row the arrow keys moved to last frame, to bring into view now
        // that it is laid out; and whether Ctrl+Shift+O asked for the keys.
        let scroll_to = self.sidebar.scroll_to.take();
        let mut scroll_next: Option<String> = None;
        let focus_requested = std::mem::take(&mut self.sidebar.focus_remote_files);
        let mut key_refresh = false;
        // A dialog over the window answers the keys first: the Escape that
        // closes one must not also clear the selection behind it. Read here,
        // before it is drawn later in the frame and possibly closed.
        let dialog_open = self.sftp.entry_prompt.is_some()
            || self.dialogs.edit_conflict.is_some()
            || self.sessions_view.wizard.is_some();
        // Whether a terminal is drawn this frame, to hand the keys straight
        // to when the listing lets them go.
        let terminal_shown = matches!(self.active_tab, TabView::Terminal(_));
        // An inline rename that ended this frame hands the keys back to the
        // listing, rather than leaving them with nothing (and so the shell).
        let mut rename_ended = false;
        // Same rule as the workspace pane: this browser is deferred, so a
        // navigation resolves to a path here and is fetched by a worker.
        let mut nav_target: Option<std::path::PathBuf> = None;
        let mut enter: Option<std::path::PathBuf> = None;
        let mut select: Option<String> = None;
        // The same row actions as the full workspace listing. Browsing remote
        // files from here while working in a terminal is the common case, so a
        // right-click that does nothing would be the odd one out.
        let mut prompt: Option<SftpEntryPrompt> = None;
        let mut download: Vec<std::path::PathBuf> = Vec::new();
        let mut edit: Option<std::path::PathBuf> = None;
        let open_edits = self.transfers.browser.active_edits().to_vec();
        let mut edit_action: Option<OpenEditAction> = None;
        let mut clicked_row = false;
        let mut delete_selected = false;
        let mut rename_selected = false;
        // A rename typed in place and committed, as the prompt it stands for.
        let mut renamed: Option<SftpEntryPrompt> = None;
        let single_click_open = self.prefs.sidebar_single_click_open;
        let mut open_workspace = false;
        // Resolved once, before the regions: the `..` row needs to know whether
        // there is a parent at all, and the click needs the path it resolves
        // to. `None` is the filesystem root, which gets no row.
        let parent_target = browser.resolve(crate::file_browser::Nav::Up);
        // A separate flag from the header's `nav_target`: both closures are
        // arguments to one call, so they cannot borrow the same variable
        // mutably.
        let mut parent_clicked = false;
        // A drag from the desktop: outline the folder row (or the listing) a
        // drop would go into, and remember which.
        let desktop_drag = self.sftp.desktop_drag;
        let mut sidebar_drop: Option<std::path::PathBuf> = None;
        // Transfers in flight, shown above the footer so an upload visibly
        // does something before its file appears in the listing; and failed
        // ones, until dismissed or retried, so a failure does not vanish
        // with nothing but a status-bar line to say it happened.
        let transfers: Vec<SidebarTransfer> = self
            .model
            .transfer_entries()
            .iter()
            .filter(|transfer| {
                matches!(
                    transfer.status(),
                    TransferStatus::Pending | TransferStatus::Running | TransferStatus::Failed
                )
            })
            .map(|transfer| {
                let progress = transfer.progress();
                let failed = transfer.status() == TransferStatus::Failed;
                SidebarTransfer {
                    id: transfer.id(),
                    label: transfer_short_label(transfer.plan()),
                    status: transfer.status(),
                    bytes: progress.bytes_transferred,
                    total: progress.total_bytes,
                    error: transfer.last_error().map(str::to_owned),
                    retry: failed
                        .then(|| {
                            self.transfers
                                .browser
                                .session_for_transfer(transfer.id())
                                .map(|session| (session.to_owned(), transfer.plan().clone()))
                        })
                        .flatten(),
                }
            })
            .collect();
        let mut cancel_transfer: Option<TransferId> = None;
        let mut dismiss_transfer: Option<TransferId> = None;
        let mut retry_transfer: Option<(TransferId, String, FileOperationPlan)> = None;
        // A download whose name is taken waits on this question; the side
        // panel has to ask it too, or the download never happens.
        let pending_transfer = self.sftp.pending_transfer.as_ref();
        let mut conflict_choice: Option<ConflictChoice> = None;
        // Rows dragged onto a folder row: the entries and the folder.
        let mut move_drop: Option<(Vec<std::path::PathBuf>, std::path::PathBuf)> = None;
        // The toolbar, decided from the selection as the frame starts.
        let here = browser.path().display().to_string();
        let selected: Vec<remote_files_toolbar::Selected<'_>> = selection
            .names()
            .iter()
            .filter_map(|name| {
                browser
                    .entries()
                    .iter()
                    .find(|entry| &entry.name == name)
                    .map(|entry| remote_files_toolbar::Selected {
                        name: name.as_str(),
                        directory: entry.kind == EntryKind::Directory,
                    })
            })
            .collect();
        let bar = remote_files_toolbar::toolbar(remote_files_toolbar::ToolbarInput {
            here: &here,
            selected: &selected,
            has_parent: parent_target.is_some(),
            ready: !self.transfers.directory_load.path_is_provisional(),
            shell: self
                .model
                .session(session_name)
                .is_some_and(|profile| profile.kind == SessionKind::Ssh),
            clipboard: self
                .sftp
                .remote_clipboard
                .as_ref()
                .is_some_and(|clipboard| clipboard.pastes_into(session_name)),
        });
        drop(selected);
        self.sidebar.remote_files_bar = Some((ui.ctx().cumulative_pass_nr(), bar.clone()));
        // A button chosen in the command palette, pressed as if clicked.
        let palette_button = self
            .sidebar
            .pending_remote_files_button
            .take()
            .filter(|button| button.enabled(&bar));
        let paste_tip = match &self.sftp.remote_clipboard {
            Some(clipboard) if clipboard.pastes_into(session_name) => format!(
                "Paste {} {} here (Ctrl+V)",
                clipboard.entries.len(),
                if clipboard.entries.len() == 1 {
                    "item"
                } else {
                    "items"
                }
            ),
            _ => "Paste (Ctrl+V)".to_string(),
        };
        let mut bar_copy = false;
        let mut bar_cut = false;
        let mut bar_paste = false;
        let following = self.prefs.sftp_auto_follow;
        let mut bar_download = false;
        let mut bar_rename = false;
        let mut bar_delete = false;
        let mut bar_new_folder = false;
        let mut bar_upload = false;
        let mut bar_terminal: Option<String> = None;
        let mut toggle_follow = false;
        let can_open_terminal = bar.open_terminal.is_some();
        // From the rows' menus: Some(cut) for Copy/Cut, and Paste.
        let mut menu_clip: Option<bool> = None;
        let mut menu_paste = false;
        let mut key_clip: Option<bool> = None;
        let mut key_paste = false;
        let mut row_terminal: Option<String> = None;

        Self::files_pane_layout(
            ui,
            "remote-files-sidebar",
            |ui| {
                let (pressed, toggled) = remote_files_header(
                    ui,
                    RemoteHeaderInput {
                        session_name,
                        endpoint: transfer_endpoint.as_ref(),
                        here: &here,
                        bar: &bar,
                        paste_tip: &paste_tip,
                        palette_button,
                        following,
                    },
                );
                toggle_follow = toggled;
                use crate::controllers::remote_files_toolbar::ToolbarButton;
                match pressed {
                    Some(ToolbarButton::Up) => {
                        nav_target = browser.resolve(crate::file_browser::Nav::Up);
                    }
                    Some(ToolbarButton::Home) => {
                        nav_target = browser.resolve(crate::file_browser::Nav::Home);
                    }
                    Some(ToolbarButton::Refresh) => {
                        nav_target = browser.resolve(crate::file_browser::Nav::Refresh);
                    }
                    Some(ToolbarButton::Upload) => bar_upload = true,
                    Some(ToolbarButton::Download) => bar_download = true,
                    Some(ToolbarButton::Copy) => bar_copy = true,
                    Some(ToolbarButton::Cut) => bar_cut = true,
                    Some(ToolbarButton::Paste) => bar_paste = true,
                    Some(ToolbarButton::NewFolder) => bar_new_folder = true,
                    Some(ToolbarButton::Rename) => bar_rename = true,
                    Some(ToolbarButton::Delete) => bar_delete = true,
                    Some(ToolbarButton::Terminal) => bar_terminal = bar.open_terminal.clone(),
                    None => {}
                }
            },
            |ui| {
                let entries = browser.entries();
                let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
                if !selection.names().is_empty() {
                    selection.retain_listed(&names);
                }
                let (modifiers, time) = ui.input(|input| (input.modifiers, input.time));
                let click_kind = ClickKind::from_modifiers(modifiers.command, modifiers.shift);
                let mut folder_rows: Vec<(eframe::egui::Rect, std::path::PathBuf)> = Vec::new();
                let keyboard_owned = ui
                    .ctx()
                    .memory(|memory| memory.focused() == Some(remote_files_keyboard_id()));
                let columns = file_listing_columns(ui, 12.0);
                eframe::egui::Grid::new("remote_files_sidebar_entries")
                    .num_columns(columns.len())
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        file_listing_header(ui, &columns);
                        if parent_target.is_some() && file_listing_parent_row(ui, &columns) {
                            parent_clicked = true;
                        }
                        for entry in &entries {
                            let directory = entry.kind == EntryKind::Directory;
                            let path = crate::file_browser::child_of(&base, &entry.name);
                            // Renamed in place: the name becomes a text field
                            // until Enter, Escape, or a click elsewhere.
                            if let Some(editing) = rename.as_mut().filter(|edit| edit.path == path)
                            {
                                let mut output =
                                    eframe::egui::TextEdit::singleline(&mut editing.name)
                                        .desired_width(140.0)
                                        .show(ui);
                                let field = output.response.clone();
                                if editing.focus {
                                    // The name without its extension starts
                                    // selected, so typing replaces just that.
                                    field.request_focus();
                                    let stem = rename_stem_chars(&entry.name, directory);
                                    output.state.cursor.set_char_range(Some(
                                        eframe::egui::text::CCursorRange::two(
                                            eframe::egui::text::CCursor::new(0),
                                            eframe::egui::text::CCursor::new(stem),
                                        ),
                                    ));
                                    output.state.store(ui.ctx(), field.id);
                                    editing.focus = false;
                                }
                                if field.lost_focus() {
                                    let escaped = ui.input(|input| {
                                        input.key_pressed(eframe::egui::Key::Escape)
                                    });
                                    let changed = editing.name.trim() != entry.name;
                                    if !escaped && changed {
                                        let mut answered = entry_prompt(
                                            session_name,
                                            SftpPromptAction::Rename,
                                            &path,
                                            directory,
                                        );
                                        answered.name = editing.name.clone();
                                        renamed = Some(answered);
                                    }
                                    editing.done = true;
                                    // Only when ended from the keyboard: a
                                    // click elsewhere put the focus where it
                                    // wanted it.
                                    rename_ended = escaped
                                        || ui.input(|input| {
                                            input.key_pressed(eframe::egui::Key::Enter)
                                        });
                                }
                                file_listing_cells(ui, entry, now, &columns);
                                continue;
                            }
                            let selected = selection.contains(&entry.name);
                            let label =
                                format!("{} {}", file_entry_icon(entry.kind), entry.display_name());
                            let rect = ui.selectable_label(selected, label).rect;
                            if directory {
                                folder_rows.push((rect, path.clone()));
                            }
                            // Painted by the label, interacted with here: a
                            // drag picks the row up, and the rest of the
                            // selection with it when the row is part of it.
                            let row = draggable_file_row(
                                ui,
                                rect,
                                ui.make_persistent_id(("sidebar-remote-row", &entry.name)),
                                || {
                                    let more = selection
                                        .dragged_from(&entry.name)
                                        .into_iter()
                                        .filter(|name| *name != entry.name)
                                        .map(|name| crate::file_browser::child_of(&base, &name))
                                        .collect();
                                    FileDragPayload {
                                        from_remote: true,
                                        path: path.clone(),
                                        more,
                                    }
                                },
                            )
                            .on_hover_ui(|ui| entry_hover_card(ui, entry, now));
                            // A menu on a row inside a multiple selection acts
                            // on all of it.
                            let group = selected && selection.names().len() > 1;
                            context_menu(&row, |ui| {
                                if group {
                                    let count = selection.names().len();
                                    if ui.button(format!("Download {count} items")).clicked() {
                                        download = selection
                                            .names()
                                            .iter()
                                            .map(|name| crate::file_browser::child_of(&base, name))
                                            .collect();
                                        ui.close();
                                    }
                                    if ui.button(format!("Copy {count} items")).clicked() {
                                        menu_clip = Some(false);
                                        ui.close();
                                    }
                                    if ui.button(format!("Cut {count} items")).clicked() {
                                        menu_clip = Some(true);
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui.button(format!("Delete {count} items…")).clicked() {
                                        delete_selected = true;
                                        ui.close();
                                    }
                                    return;
                                }
                                if ui.button("Download").clicked() {
                                    download = vec![path.clone()];
                                    ui.close();
                                }
                                if !directory
                                    && ui
                                        .button("Edit")
                                        .on_hover_text(
                                            "Open a copy in your editor; Upload edits writes it back",
                                        )
                                        .clicked()
                                {
                                    edit = Some(path.clone());
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button("Copy").clicked() {
                                    select = Some(entry.name.clone());
                                    menu_clip = Some(false);
                                    ui.close();
                                }
                                if ui.button("Cut").clicked() {
                                    select = Some(entry.name.clone());
                                    menu_clip = Some(true);
                                    ui.close();
                                }
                                if directory
                                    && can_open_terminal
                                    && ui.button("Open terminal here").clicked()
                                {
                                    row_terminal = Some(path.display().to_string());
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button(SftpPromptAction::Rename.menu_label()).clicked() {
                                    select = Some(entry.name.clone());
                                    rename = Some(InlineRename::of(&path, &entry.name));
                                    ui.close();
                                }
                                if ui.button(SftpPromptAction::Delete.menu_label()).clicked() {
                                    prompt = Some(entry_prompt(
                                        session_name,
                                        SftpPromptAction::Delete,
                                        &path,
                                        directory,
                                    ));
                                    ui.close();
                                }
                                ui.separator();
                                if ui
                                    .button(SftpPromptAction::NewFolder.menu_label())
                                    .clicked()
                                {
                                    prompt = Some(new_folder_prompt(session_name, &base));
                                    ui.close();
                                }
                            });
                            if row.secondary_clicked() && !selected {
                                // Right-clicking outside the selection makes
                                // that row the selection, as file managers do.
                                select = Some(entry.name.clone());
                            }
                            // A link opens as a folder too: the host decides
                            // whether it is one, and says so if not.
                            let opens = directory || entry.kind == EntryKind::Symlink;
                            if row.double_clicked() {
                                clicked_row = true;
                                pending_rename = None;
                                match row_open(entry.kind, true) {
                                    RowOpen::Enter if !single_click_open => {
                                        enter = browser
                                            .resolve(crate::file_browser::Nav::Enter(&entry.name));
                                    }
                                    RowOpen::Edit => edit = Some(path.clone()),
                                    _ => {}
                                }
                            } else if row.clicked() {
                                clicked_row = true;
                                if opens && single_click_open && click_kind == ClickKind::Replace {
                                    enter = browser
                                        .resolve(crate::file_browser::Nav::Enter(&entry.name));
                                } else {
                                    // A plain click on the one selected entry
                                    // renames it, once a double-click can no
                                    // longer be on its way.
                                    let only = selection.single() == Some(entry.name.as_str());
                                    pending_rename = (click_kind == ClickKind::Replace && only)
                                        .then(|| (entry.name.clone(), time));
                                    selection.click(&entry.name, click_kind, &names);
                                    if click_kind == ClickKind::Replace {
                                        select = Some(entry.name.clone());
                                    }
                                }
                            }
                            if row.dragged() {
                                pending_rename = None;
                            }
                            // The keyboard's row: outlined while the listing
                            // has the keys, so arrows always show where they
                            // act, selected or not.
                            if keyboard_owned && selection.cursor() == Some(entry.name.as_str()) {
                                ui.painter().rect_stroke(
                                    rect.expand(1.0),
                                    2.0,
                                    ui.visuals().selection.stroke,
                                    eframe::egui::StrokeKind::Middle,
                                );
                            }
                            if scroll_to.as_deref() == Some(entry.name.as_str()) {
                                row.scroll_to_me(None);
                            }
                            file_listing_cells(ui, entry, now, &columns);
                        }
                    });
                // The blank space under the rows: a click there clears the
                // selection, as in a file manager, and its menu is the
                // folder's own.
                let blank = eframe::egui::Rect::from_min_max(
                    eframe::egui::pos2(ui.clip_rect().left(), ui.cursor().top()),
                    ui.clip_rect().max,
                );
                if blank.height() > 0.0 {
                    let space = ui.interact(
                        blank,
                        ui.scope_id().with("remote-files-sidebar-blank"),
                        eframe::egui::Sense::click(),
                    );
                    if space.clicked() || space.secondary_clicked() {
                        selection.clear();
                        pending_rename = None;
                        clicked_row = true;
                    }
                    context_menu(&space, |ui| {
                        if ui
                            .button(SftpPromptAction::NewFolder.menu_label())
                            .clicked()
                        {
                            prompt = Some(new_folder_prompt(session_name, &base));
                            ui.close();
                        }
                        if ui
                            .add_enabled(bar.paste, eframe::egui::Button::new("Paste"))
                            .clicked()
                        {
                            menu_paste = true;
                            ui.close();
                        }
                    });
                }
                if let Some((name, at)) = pending_rename.clone() {
                    if pending_rename_due(at, time) {
                        pending_rename = None;
                        if selection.single() == Some(name.as_str()) {
                            rename = Some(InlineRename::of(
                                &crate::file_browser::child_of(&base, &name),
                                &name,
                            ));
                        }
                    } else {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs_f64(
                                RENAME_CLICK_GRACE,
                            ));
                    }
                }
                if let Some(pointer) = desktop_drag {
                    sidebar_drop =
                        outline_drop_target(ui, pointer, ui.clip_rect(), &base, &folder_rows);
                }
                move_drop = remote_move_drop(ui, ui.clip_rect(), &folder_rows);
                // The pane's keyboard owner, over the rows rather than the
                // whole pane, because the rows are what the keys act on. The
                // listing's keys act only while it owns the keyboard;
                // otherwise they belong to the shell, which reads Delete as
                // `CSI 3~` and the arrows as its history.
                let area = ui.min_rect();
                let owns_keyboard = listing_keyboard_owner(
                    ui,
                    area,
                    remote_files_keyboard_id(),
                    REMOTE_FILES_KEYBOARD_ACCESSIBLE_NAME,
                    clicked_row || focus_requested || rename_ended,
                    false,
                );
                if owns_keyboard && !dialog_open && prompt.is_none() && rename.is_none() {
                    use crate::controllers::listing_keys::ListingAction;
                    let mut actions: Vec<ListingAction> = Vec::new();
                    ui.input_mut(|input| {
                        if input.consume_key(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A)
                        {
                            selection.select_all(&names);
                        }
                        actions = listing_key_actions(&input.events);
                        // egui-winit turns the platform chords into these
                        // events. With the listing focused the terminal reads
                        // none of them, so they belong to the files here.
                        for event in &input.events {
                            match event {
                                eframe::egui::Event::Copy => key_clip = Some(false),
                                eframe::egui::Event::Cut => key_clip = Some(true),
                                eframe::egui::Event::Paste(_) => key_paste = true,
                                _ => {}
                            }
                        }
                    });
                    for action in actions {
                        match action {
                            ListingAction::Move { to, extend } => {
                                if let Some(name) = selection.step(to, extend, &names) {
                                    pending_rename = None;
                                    select = Some(name.clone());
                                    scroll_next = Some(name);
                                }
                            }
                            ListingAction::Open => {
                                let at = selection
                                    .cursor()
                                    .filter(|cursor| selection.contains(cursor))
                                    .or(selection.single());
                                if let Some(entry) =
                                    at.and_then(|name| entries.iter().find(|e| e.name == name))
                                {
                                    match row_open(entry.kind, true) {
                                        RowOpen::Enter => {
                                            enter = browser.resolve(
                                                crate::file_browser::Nav::Enter(&entry.name),
                                            );
                                        }
                                        RowOpen::Edit => {
                                            edit = Some(crate::file_browser::child_of(
                                                &base,
                                                &entry.name,
                                            ))
                                        }
                                        RowOpen::Nothing => {}
                                    }
                                }
                            }
                            ListingAction::Parent => parent_clicked = true,
                            // A remote file has no settings of its own, and the
                            // sidebar has no second pane.
                            ListingAction::Properties | ListingAction::Pane(_) => {}
                            ListingAction::Rename => rename_selected = true,
                            ListingAction::Delete => delete_selected = true,
                            ListingAction::Refresh => key_refresh = true,
                            ListingAction::Escape => {
                                if selection.names().is_empty() {
                                    leave_listing(ui, remote_files_keyboard_id(), terminal_shown);
                                } else {
                                    selection.clear();
                                }
                            }
                        }
                    }
                }
            },
            |ui| {
                // Here rather than under the rows: the listing extends
                // sideways, so an error there ran off the edge of the pane.
                if let Some(error) = browser.error() {
                    ui.add(
                        eframe::egui::Label::new(
                            eframe::egui::RichText::new(error).color(ui.visuals().error_fg_color),
                        )
                        .wrap(),
                    );
                }
                if let Some(pending) = pending_transfer {
                    conflict_choice = conflict_prompt(ui, pending);
                }
                let rows = sidebar_transfer_rows(ui, &transfers);
                cancel_transfer = rows.cancel;
                dismiss_transfer = rows.dismiss;
                retry_transfer = rows.retry;
                let saves = &self.remote_edit.saves;
                edit_action =
                    open_edits_strip(ui, &open_edits, |edit| saves.unsent(&edit.local_path));
                if ui.small_button("Open full SFTP workspace").clicked() {
                    open_workspace = true;
                }
            },
        );
        self.apply_remote_sidebar(
            ui,
            session_name,
            RemoteSidebarActions {
                edit_action,
                conflict_choice,
                cancel_transfer,
                dismiss_transfer,
                retry_transfer,
                transfers,
                sidebar_drop,
                move_drop,
                selection,
                menu_clip,
                key_clip,
                bar_copy,
                bar_cut,
                select,
                base,
                bar,
                bar_paste,
                menu_paste,
                key_paste,
                delete_selected,
                bar_delete,
                rename_selected,
                bar_rename,
                bar_download,
                download,
                bar_new_folder,
                prompt,
                bar_upload,
                here,
                bar_terminal,
                row_terminal,
                toggle_follow,
                following,
                rename,
                renamed,
                key_refresh,
                enter,
                nav_target,
                parent_clicked,
                parent_target,
                scroll_next,
                edit,
                open_workspace,
                pending_rename,
            },
        );
    }

    /// Apply what the remote files sidebar's controls asked for this frame.
    pub(super) fn apply_remote_sidebar(
        &mut self,
        ui: &mut eframe::egui::Ui,
        session_name: &str,
        actions: RemoteSidebarActions,
    ) {
        let RemoteSidebarActions {
            edit_action,
            conflict_choice,
            cancel_transfer,
            dismiss_transfer,
            retry_transfer,
            transfers,
            sidebar_drop,
            move_drop,
            mut selection,
            menu_clip,
            key_clip,
            bar_copy,
            bar_cut,
            select,
            base,
            bar,
            bar_paste,
            menu_paste,
            key_paste,
            mut delete_selected,
            bar_delete,
            mut rename_selected,
            bar_rename,
            bar_download,
            mut download,
            bar_new_folder,
            mut prompt,
            bar_upload,
            here,
            bar_terminal,
            row_terminal,
            toggle_follow,
            following,
            mut rename,
            renamed,
            key_refresh,
            enter,
            nav_target,
            parent_clicked,
            parent_target,
            scroll_next,
            edit,
            open_workspace,
            pending_rename,
        } = actions;
        if let Some(action) = edit_action {
            self.apply_open_edit_action(&ui.ctx().clone(), action);
        }
        if conflict_choice.is_some_and(|choice| self.resolve_pending_transfer(choice)) {
            let _ = self.execute_sftp_operation(&ui.ctx().clone());
        }
        if let Some(id) = cancel_transfer {
            // The worker kills its sftp child and reports it cancelled.
            if let Some(flag) = self.transfers.browser.cancel_for_transfer(id) {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if let Some(id) = dismiss_transfer {
            self.model.dismiss_transfer(id);
            self.transfers.browser.clear_transfer(id);
        }
        if let Some((id, session, plan)) = retry_transfer {
            // The new attempt replaces the failed row rather than joining it.
            self.model.dismiss_transfer(id);
            self.transfers.browser.clear_transfer(id);
            self.sftp.operation = draft_from_plan(&session, &plan);
            self.execute_sftp_operation(&ui.ctx().clone());
        }
        if transfers
            .iter()
            .any(|transfer| transfer.status != TransferStatus::Failed)
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        if sidebar_drop.is_some() {
            self.sftp.drop_into = sidebar_drop;
        }
        if let Some((entries, folder)) = move_drop {
            let ctx = ui.ctx().clone();
            for entry in entries {
                self.move_remote_entry(&ctx, session_name, &entry, &folder);
            }
            selection.clear();
        }

        // Re-read rather than captured from the loop: the borrow the listing
        // held has ended, and this is the same browser.
        let is_directory = |browser: Option<&FileBrowser>, name: &str| {
            browser.is_some_and(|browser| {
                browser
                    .entries()
                    .iter()
                    .any(|entry| entry.kind == EntryKind::Directory && entry.name == name)
            })
        };
        let clip = menu_clip
            .or(key_clip)
            .or(bar_copy.then_some(false))
            .or(bar_cut.then_some(true));
        if let Some(cut) = clip {
            // A menu opened on a row outside the selection acts on that row.
            let names: Vec<String> = match &select {
                Some(name) if !selection.contains(name) => vec![name.clone()],
                _ => selection.names().to_vec(),
            };
            let entries: Vec<remote_clipboard::ClipEntry> = names
                .iter()
                .map(|name| remote_clipboard::ClipEntry {
                    path: crate::file_browser::child_of(&base, name)
                        .display()
                        .to_string(),
                    directory: is_directory(self.sftp.file_browser.as_ref(), name),
                })
                .collect();
            if !entries.is_empty() {
                let count = entries.len();
                // The paths go on the system clipboard as text too: pasted
                // into a shell they name the files, and with the clipboard
                // empty egui-winit drops Ctrl+V without a Paste event, so
                // Ctrl+V here would do nothing.
                let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
                let text = paths.join("\n");
                copy_text(ui.ctx(), text);
                self.sftp.remote_clipboard = Some(RemoteClipboard {
                    session: session_name.to_string(),
                    entries,
                    cut,
                });
                self.notices.acknowledge_all();
                self.model.status = format!(
                    "{} {count} {}",
                    if cut { "Cut" } else { "Copied" },
                    if count == 1 { "item" } else { "items" }
                );
            }
        }
        if (bar_paste || menu_paste || key_paste) && bar.paste {
            self.paste_remote_clipboard(&ui.ctx().clone(), session_name, &base);
        }
        delete_selected |= bar_delete;
        rename_selected |= bar_rename;
        if bar_download {
            download = selection
                .names()
                .iter()
                .map(|name| crate::file_browser::child_of(&base, name))
                .collect();
        }
        if bar_new_folder {
            prompt = Some(new_folder_prompt(session_name, &base));
        }
        if bar_upload {
            self.pick_upload_files(ui.ctx(), session_name, &here);
        }
        if let Some(dir) = bar_terminal.or(row_terminal) {
            self.open_session_terminal_in(session_name, Some(&dir));
        }
        if toggle_follow {
            self.set_remote_follow(!following);
        }
        if delete_selected {
            let mut targets = selection.names().iter().map(|name| {
                (
                    crate::file_browser::child_of(&base, name),
                    is_directory(self.sftp.file_browser.as_ref(), name),
                )
            });
            if let Some((first, directory)) = targets.next() {
                let mut delete =
                    entry_prompt(session_name, SftpPromptAction::Delete, &first, directory);
                delete.more = targets
                    .map(|(path, directory)| (path.display().to_string(), directory))
                    .collect();
                prompt = Some(delete);
            }
        }
        if rename_selected {
            if let Some(name) = selection.single() {
                rename = Some(InlineRename::of(
                    &crate::file_browser::child_of(&base, name),
                    name,
                ));
            }
        }
        if let Some(answered) = renamed {
            let ctx = ui.ctx().clone();
            self.run_sftp_entry_prompt(&ctx, &answered);
        }
        // Deferred to here for the same borrow reason as the row actions: each
        // needs `self` while the listing still holds the browser.
        if let Some(name) = select {
            // A right-click or a menu rename outside the current selection
            // makes that entry the selection.
            if !selection.contains(&name) || rename.is_some() {
                selection.click(
                    &name,
                    crate::controllers::multi_select::ClickKind::Replace,
                    &[name.as_str()],
                );
            }
            if let Some(browser) = self.sftp.file_browser.as_mut() {
                if let Err(error) =
                    select_sftp_browser_entry(browser, &mut self.sftp.operation, &name)
                {
                    self.notices.error(error.to_string());
                }
            }
        }
        // The `..` row is the Up button's action, so it resolves to the same
        // path rather than getting a second code path. Entering a directory
        // wins over both: a click is one or the other, never both.
        let refresh_target = key_refresh
            .then(|| {
                self.sftp
                    .file_browser
                    .as_ref()
                    .and_then(|browser| browser.resolve(crate::file_browser::Nav::Refresh))
            })
            .flatten();
        if let Some(target) = enter
            .or(nav_target)
            .or(refresh_target)
            .or_else(|| parent_clicked.then_some(parent_target).flatten())
        {
            self.navigate_remote_to(target);
        }
        if scroll_next.is_some() {
            self.sidebar.scroll_to = scroll_next;
            ui.ctx().request_repaint();
        }
        if prompt.is_some() {
            self.sftp.entry_prompt = prompt;
        }
        // No local pane beside this one to download into: ask where.
        if !download.is_empty() {
            self.pick_download_folder(ui.ctx(), download);
        }
        if let Some(path) = edit {
            let remote = path.to_string_lossy().into_owned();
            self.edit_remote_file(&ui.ctx().clone(), session_name, &remote);
        }
        if open_workspace {
            self.open_section("SFTP Browser");
        }
        self.sidebar.selection = selection;
        self.sidebar.rename = rename.filter(|edit| !edit.done);
        self.sidebar.pending_rename = pending_rename;
    }

    pub(super) fn sync_osc52_authorization(&mut self, enabled: bool) {
        let active_tab = self.active_tab;
        let policy = self.prefs.osc52_policy;
        // Positions resolved from the tabs first, so the store is only
        // borrowed mutably once the answer for every terminal is known.
        let authorizations: Vec<(TerminalId, bool, bool)> = self
            .terminal_tabs
            .iter()
            .enumerate()
            .flat_map(|(tab_index, tab)| {
                let active_pane = tab.active_pane;
                let tab_is_active = active_tab == TabView::Terminal(tab_index);
                tab.panes
                    .iter()
                    .enumerate()
                    .filter_map(move |(pane_index, pane)| {
                        pane.bound
                            .map(|id| (id, tab_is_active, pane_index == active_pane))
                    })
            })
            .collect();
        for (id, tab_is_active, pane_is_active) in authorizations {
            if let Some(terminal) = self.terminals.get_mut(id) {
                terminal.set_osc52_write_allowed(
                    enabled && should_apply_osc52_clipboard(policy, tab_is_active, pane_is_active),
                );
            }
        }
    }
}

/// Everything the remote files sidebar's controls asked for in one frame,
/// with the state they act on, applied by
/// [`NativeWorkstationApp::apply_remote_sidebar`] once the listing has
/// released its borrow of the browser.
pub(super) struct RemoteSidebarActions {
    pub(super) edit_action: Option<OpenEditAction>,
    pub(super) conflict_choice: Option<ConflictChoice>,
    pub(super) cancel_transfer: Option<TransferId>,
    pub(super) dismiss_transfer: Option<TransferId>,
    pub(super) retry_transfer: Option<(TransferId, String, FileOperationPlan)>,
    pub(super) transfers: Vec<SidebarTransfer>,
    pub(super) sidebar_drop: Option<std::path::PathBuf>,
    pub(super) move_drop: Option<(Vec<std::path::PathBuf>, std::path::PathBuf)>,
    pub(super) selection: crate::controllers::multi_select::MultiSelect,
    pub(super) menu_clip: Option<bool>,
    pub(super) key_clip: Option<bool>,
    pub(super) bar_copy: bool,
    pub(super) bar_cut: bool,
    pub(super) select: Option<String>,
    pub(super) base: std::path::PathBuf,
    pub(super) bar: remote_files_toolbar::Toolbar,
    pub(super) bar_paste: bool,
    pub(super) menu_paste: bool,
    pub(super) key_paste: bool,
    pub(super) delete_selected: bool,
    pub(super) bar_delete: bool,
    pub(super) rename_selected: bool,
    pub(super) bar_rename: bool,
    pub(super) bar_download: bool,
    pub(super) download: Vec<std::path::PathBuf>,
    pub(super) bar_new_folder: bool,
    pub(super) prompt: Option<SftpEntryPrompt>,
    pub(super) bar_upload: bool,
    pub(super) here: String,
    pub(super) bar_terminal: Option<String>,
    pub(super) row_terminal: Option<String>,
    pub(super) toggle_follow: bool,
    pub(super) following: bool,
    pub(super) rename: Option<InlineRename>,
    pub(super) renamed: Option<SftpEntryPrompt>,
    pub(super) key_refresh: bool,
    pub(super) enter: Option<std::path::PathBuf>,
    pub(super) nav_target: Option<std::path::PathBuf>,
    pub(super) parent_clicked: bool,
    pub(super) parent_target: Option<std::path::PathBuf>,
    pub(super) scroll_next: Option<String>,
    pub(super) edit: Option<std::path::PathBuf>,
    pub(super) open_workspace: bool,
    pub(super) pending_rename: Option<(String, f64)>,
}
