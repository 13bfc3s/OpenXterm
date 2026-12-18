//! The local file browser view.

use super::*;

impl NativeWorkstationApp {
    /// A directory listing: one row per entry with an icon, size, type,
    /// modified time and permissions.
    ///
    /// Rows are uniform selectable rows. Directories used to render as buttons
    /// while files rendered as list items, which read as two different kinds of
    /// thing, and a single stray click on a directory navigated away with no way
    /// to select it. Now a click selects any row and a double-click opens a
    /// directory, which is what a file manager does.
    ///
    /// When the listing is a *remote* one, each row also carries a context menu
    /// of the operations that apply to it - download, rename, delete - so a path
    /// never has to be retyped into a form that already knows it.
    pub(super) fn show_file_browser(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{RichText, TextEdit};
        use egui_phosphor::regular as ph;

        if self.sftp.file_browser.is_none() {
            self.sftp.file_browser = Some(FileBrowser::local());
            self.transfers.browser.bind_local_browser();
        }
        // Resolved before the browser is borrowed, and `None` for a local
        // listing: these are remote operations, and offering them over local
        // files would be offering to run them against the wrong machine.
        let remote_session = remote_file_drop_session(
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        )
        .map(str::to_owned);
        // The workspace keyboard's row in this pane, and one to scroll to.
        let (keyed, scroll_to) = self.workspace_row_cues(ui.ctx(), SftpPane::Remote);
        let browser = self
            .sftp
            .file_browser
            .as_mut()
            .expect("browser initialized above");

        // Row and background menu requests, applied after the listing is built
        // so the immutable borrow of `browser` does not clash with the mutating
        // calls each one makes.
        let mut prompt: Option<SftpEntryPrompt> = None;
        // Where the user asked to go, resolved while the browser is borrowed
        // and dispatched once it is not. A local pane lists it inline; a remote
        // one hands it to a worker, because the listing is an sftp process.
        let mut nav_target: Option<std::path::PathBuf> = None;
        let mut retry_target: Option<std::path::PathBuf> = None;
        // True while the remote home is still being resolved, when
        // `browser.path()` is a placeholder rather than a directory that exists.
        let provisional = self.transfers.directory_load.path_is_provisional();

        // Wrapped: at a large UI scale the pane is narrower than the row, and
        // the last control (Hidden files) was cut off at the pane's edge.
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("{} Up", ph::ARROW_BEND_LEFT_UP))
                .on_hover_text("Go to the parent directory")
                .clicked()
            {
                nav_target = browser.resolve(crate::file_browser::Nav::Up);
            }
            if ui
                .button(format!("{} Home", ph::HOUSE_LINE))
                .on_hover_text("Go to the home directory")
                .clicked()
            {
                nav_target = browser.resolve(crate::file_browser::Nav::Home);
            }
            if ui
                .button(format!("{} Refresh", ph::ARROW_CLOCKWISE))
                .on_hover_text("Re-read this directory")
                .clicked()
            {
                nav_target = browser.resolve(crate::file_browser::Nav::Refresh);
            }
            // A visible New folder action, so creating one does not depend on
            // finding a right-click target - the listing can fill the viewport.
            // Withheld while the path is still a placeholder, for the same
            // reason a drop is: it would create the directory in the wrong place.
            if let (Some(session), false) = (&remote_session, provisional) {
                if ui
                    .button(format!("{} New folder", ph::FOLDER_PLUS))
                    .on_hover_text("Create a directory here")
                    .clicked()
                {
                    prompt = Some(new_folder_prompt(session, browser.path()));
                }
            }
            ui.separator();
            let mut show_hidden = browser.show_hidden();
            if ui
                .checkbox(&mut show_hidden, "Hidden files")
                .on_hover_text("Show entries whose name begins with a dot")
                .changed()
            {
                browser.set_show_hidden(show_hidden);
            }
        });

        // One path control instead of three. The current directory used to be
        // shown as this field's hint text *and* again as a monospace label
        // below it, so the same path appeared twice while the box itself
        // looked empty.
        ui.horizontal(|ui| {
            ui.label(RichText::new("Path").weak());
            let response = ui.add(
                TextEdit::singleline(&mut self.sftp.path_input)
                    .hint_text(browser.path().display().to_string())
                    .desired_width(f32::INFINITY),
            );
            let submitted = response.lost_focus()
                && ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));
            if submitted && !self.sftp.path_input.trim().is_empty() {
                nav_target = Some(std::path::PathBuf::from(self.sftp.path_input.trim()));
                self.sftp.path_input.clear();
            }
        });
        if let Some(error) = browser.error() {
            ui.colored_label(eframe::egui::Color32::LIGHT_RED, error);
        }
        // A remote listing is a round trip, so say so rather than showing an
        // empty directory that is really an unanswered question.
        let loading = self.transfers.directory_load.is_loading() && !browser.is_direct();
        if loading {
            ui.horizontal(|ui| {
                ui.spinner();
                let target = self
                    .transfers
                    .directory_load
                    .state_path()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                ui.label(RichText::new(format!("Listing {target}\u{2026}")).weak());
            });
        }
        let retry = self
            .transfers
            .directory_load
            .retry_target()
            .map(std::path::Path::to_path_buf);
        let failure = self.transfers.directory_load.failure().map(str::to_owned);
        if let (Some(retry_path), Some(message)) = (retry, failure) {
            ui.horizontal(|ui| {
                ui.colored_label(eframe::egui::Color32::LIGHT_RED, message);
                if ui.button("Retry").clicked() {
                    retry_target = Some(retry_path);
                }
            });
        }
        ui.separator();

        let entries = browser.entries();
        let summary = directory_summary(&entries);
        let now = std::time::SystemTime::now();

        let mut folder_rows: Vec<(eframe::egui::Rect, std::path::PathBuf)> = Vec::new();
        let (listing_rect, actions) = remote_file_listing(
            ui,
            browser,
            &entries,
            keyed,
            scroll_to,
            now,
            &remote_session,
            &mut folder_rows,
        );
        // A row's menu choice wins over the header's, as it did when both
        // wrote the same variable in order.
        let prompt = actions.prompt.or(prompt);
        let FileListingActions {
            download,
            edit_locally,
            enter,
            select,
            go_up,
            ..
        } = actions;
        // The whole listing is the drop target, not any one row: what a copy
        // lands in is a directory, and the listing is the directory.
        let dropped_from_local = remote_session.is_some().then(|| {
            file_drop_zone(
                ui,
                listing_rect,
                eframe::egui::Id::new("remote-pane-drop"),
                true,
            )
        });
        // A drag from the desktop: the same outline as the sidebar's, the row
        // of a folder it would go into or the listing for this folder.
        let workspace_drop = match (self.sftp.desktop_drag, &remote_session) {
            (Some(pointer), Some(_)) => {
                outline_drop_target(ui, pointer, listing_rect, browser.path(), &folder_rows)
            }
            _ => None,
        };
        if workspace_drop.is_some() {
            self.sftp.drop_into = workspace_drop;
        }
        let move_drop = remote_session
            .is_some()
            .then(|| remote_move_drop(ui, listing_rect, &folder_rows))
            .flatten();

        // Footer: what this directory holds, and what is selected.
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(summary).weak());
            if let Some(path) = browser.selected_path() {
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Selected: {}",
                        path.file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.display().to_string())
                    ))
                    .strong(),
                );
            }
        });

        if go_up {
            nav_target = browser.resolve(crate::file_browser::Nav::Up);
        }
        if let Some(name) = enter {
            nav_target = browser.resolve(crate::file_browser::Nav::Enter(&name));
        }
        if let Some(name) = select {
            self.sftp.focus_pane = SftpPane::Remote;
            self.sftp.focus_workspace = true;
            if let Err(error) = select_sftp_browser_entry(browser, &mut self.sftp.operation, &name)
            {
                self.notices.error(error.to_string());
            }
        }
        // The browser borrow ends here, so a remote navigation can reach the
        // model and the worker.
        let is_direct = browser.is_direct();
        if let Some(target) = nav_target.or(retry_target) {
            if is_direct {
                self.sftp
                    .file_browser
                    .as_mut()
                    .expect("browser initialized above")
                    .go_to(target);
            } else {
                self.navigate_remote_to(target);
            }
        }
        // A fresh menu choice replaces any dialog still on screen, so a
        // right-click always ends up asking about the row that was clicked.
        if prompt.is_some() {
            self.sftp.entry_prompt = prompt;
        }
        if let Some(path) = download {
            let local_dir = self.local_pane_dir();
            self.download_remote_entry(&ui.ctx().clone(), &path, &local_dir);
        }
        // A drag out of the local pane and into this listing is the same copy
        // the Upload button performs, so it takes the same route and gets the
        // same conflict prompt.
        if let Some(path) = dropped_from_local.flatten() {
            self.upload_local_entry(&ui.ctx().clone(), &path);
        }
        // A remote row dropped onto a folder row in this same listing.
        if let (Some((entries, folder)), Some(session)) = (move_drop, &remote_session) {
            for entry in entries {
                self.move_remote_entry(&ui.ctx().clone(), session, &entry, &folder);
            }
        }
        if let Some((session, remote)) = edit_locally {
            self.edit_remote_file(&ui.ctx().clone(), &session, &remote);
        }
    }
}
