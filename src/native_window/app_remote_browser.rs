//! SFTP/FTP browser connection, listing and operations.

use super::*;

impl NativeWorkstationApp {
    /// Put the SFTP workspace on the tab strip and switch to it, without
    /// touching whatever the browser is currently bound to.
    ///
    /// The ribbon button and the "SFTP Browser" section both land here. Neither
    /// names a session, so neither connects one — the workspace opens with the
    /// local pane usable and the remote side asking to be pointed at a host.
    pub(super) fn open_sftp_workspace_tab(&mut self) {
        self.sftp.tab_open = true;
        self.active_tab = TabView::Sftp;
    }

    /// Close the SFTP tab and release the browser it was showing.
    ///
    /// The tab is labelled with a connection, so its close button ends that
    /// connection rather than merely hiding the view: the browser binding, the
    /// in-flight listing and the path box all go with it. The terminal's files
    /// sidebar reconnects on its own the next time a session reports where it
    /// is, and its Connect button is one click, so nothing is stranded.
    pub(super) fn close_sftp_tab(&mut self) {
        self.sftp.tab_open = false;
        self.transfers.directory_load.reset();
        self.sftp.file_browser = None;
        self.transfers.browser.clear_browser();
        self.sftp.path_input.clear();
        self.sftp.remote_follow.reset(None);
        self.sftp.pending_transfer = None;
        if self.active_tab == TabView::Sftp {
            // Land on the last terminal if there is one, else Home. Leaving
            // `active_tab` pointing at a tab that is no longer on the strip
            // would draw a workspace with no way back to it.
            self.active_tab = match self.terminal_tabs.len().checked_sub(1) {
                Some(last) => TabView::Terminal(last),
                None => TabView::Home,
            };
        }
    }

    /// Connect the remote browser for `name` without waiting for the host.
    ///
    /// Returns in the frame it was called in. The browser is created empty and
    /// the first listing is asked for in the background, so the window is on
    /// screen — with the local pane already populated — while the remote side
    /// is still connecting. Previously this ran a `pwd` and an `ls` inline,
    /// which meant two SSH handshakes before the window appeared at all.
    pub(super) fn connect_sftp_browser(&mut self, name: &str, open_workspace: bool) {
        // The browser contacts the same host over the same transport, so the
        // same refusal applies. Gating only the terminal would leave a way to
        // reach a host whose key was rejected.
        let uses_ftp = self.uses_ftp(name);
        if !uses_ftp {
            if let Some(refusal) = self.host_key_refusal(name) {
                self.notices.error(refusal);
                return;
            }
        }
        // Cheap and local: validates the session and builds an argv (or, for
        // FTP, finds the password). The network is only touched by the
        // worker below.
        let connection = match self.remote_connection_for(name) {
            Ok(connection) => connection,
            Err(RemoteConnectionNeed::Password) => {
                self.dialogs.ftp_password_prompt =
                    Some(FtpPasswordPrompt::new(name, open_workspace, None));
                return;
            }
            Err(RemoteConnectionNeed::Error(error)) => return self.notices.error(error),
        };
        let saved_home = self
            .model
            .session(name)
            .and_then(|profile| profile.remote_directory.clone());

        let session_name = name.to_string();
        self.sftp.operation.session_name = session_name.clone();
        self.sftp.operation.remote_path = saved_home.clone().unwrap_or_default();
        // A deferred browser: no filesystem, so no call site can accidentally
        // list inline again.
        let start = saved_home.clone().unwrap_or_else(|| "/".to_string());
        self.sftp.file_browser = Some(FileBrowser::deferred(&start, &start));
        self.transfers
            .browser
            .bind_remote_browser(session_name.clone());
        self.sftp.pending_transfer = None;
        self.sftp.path_input.clear();
        self.sftp.remote_follow.reset(None);
        if open_workspace {
            self.sftp.tab_open = true;
            self.active_tab = TabView::Sftp;
        }
        self.notices.acknowledge_all();
        // Once, here, on the deliberate open — never per listing. SSH only.
        if !uses_ftp {
            self.ensure_control_master(&session_name);
        }
        self.request_listing(session_name, connection, saved_home);
    }

    /// Ask a worker for a remote listing and return immediately.
    ///
    /// `target` is the directory to list, or `None` to have the worker resolve
    /// the remote home and list that — one batch, so an open costs one
    /// handshake rather than two.
    pub(super) fn request_listing(
        &mut self,
        session_name: String,
        connection: crate::remote_files::RemoteConnection,
        target: Option<String>,
    ) {
        use crate::controllers::directory_load::ListingOutcome;

        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let provisional = target.clone().unwrap_or_else(|| "/".to_string());
        let id = self.transfers.directory_load.begin(
            session_name,
            &provisional,
            target.is_none(),
            cancel.clone(),
        );
        let sender = self.transfers.listing_sender.clone();
        let ctx = self.repaint_ctx.clone();
        let resolved_home = target.is_none();
        std::thread::spawn(move || {
            let listed = |path: &crate::sftp::RemotePath,
                          entries: Vec<crate::sftp::RemoteEntry>| {
                ListingOutcome::Listed {
                    path: std::path::PathBuf::from(path.as_str()),
                    entries: entries
                        .into_iter()
                        .map(crate::file_browser::remote_entry_to_dir_entry)
                        .collect(),
                }
            };
            let mut failure = None;
            let outcome = match target {
                Some(path) => match crate::sftp::RemotePath::new(&path) {
                    Ok(remote) => match connection.list_dir_cancellable(&remote, &cancel) {
                        Ok(Some(entries)) => listed(&remote, entries),
                        Ok(None) => ListingOutcome::Cancelled,
                        Err(error) => {
                            let message = format!("cannot list {path}: {error}");
                            failure = Some(error);
                            ListingOutcome::Failed { message }
                        }
                    },
                    Err(_) => ListingOutcome::Failed {
                        message: format!("invalid remote path: {path}"),
                    },
                },
                None => match connection.home_listing_cancellable(&cancel) {
                    Ok(Some((home, entries))) => listed(&home, entries),
                    Ok(None) => ListingOutcome::Cancelled,
                    Err(error) => {
                        let message = format!("cannot open remote home: {error}");
                        failure = Some(error);
                        ListingOutcome::Failed { message }
                    }
                },
            };
            let _ = sender.send(ListingEvent {
                id,
                resolved_home,
                outcome,
                failure,
            });
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    /// A failed listing the user can act on: a refused FTPS certificate is
    /// offered for trust, and a refused FTP login forgets the password and
    /// asks again.
    pub(super) fn act_on_remote_failure(
        &mut self,
        session: &str,
        failure: &crate::remote_files::RemoteError,
    ) {
        if let Some(problem) = &failure.certificate {
            if let Some(endpoint) = self
                .model
                .session(session)
                .and_then(crate::controllers::remote_transfer::endpoint)
            {
                self.dialogs.certificate_prompt = Some(CertificatePrompt {
                    session: session.to_string(),
                    endpoint,
                    problem: problem.clone(),
                });
            }
        } else if failure.login_refused {
            self.ftp_passwords.remove(session);
            self.dialogs.ftp_password_prompt = Some(FtpPasswordPrompt::new(
                session,
                false,
                Some("The server refused that login. Check the password.".to_string()),
            ));
        }
    }

    /// Ask for a session's FTP password. Connect retries the open it was
    /// asked for; "Remember" also writes it to the desktop keyring under the
    /// session's FTP reference, never the SSH one.
    pub(super) fn show_ftp_password_prompt(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, RichText, Window};

        let Some(prompt) = self.dialogs.ftp_password_prompt.as_mut() else {
            return;
        };
        let identity = self
            .model
            .session(&prompt.session)
            .and_then(crate::controllers::remote_transfer::endpoint)
            .map(|endpoint| crate::controllers::remote_transfer::identity_line(&endpoint))
            .unwrap_or_default();
        let warning = self
            .model
            .session(&prompt.session)
            .and_then(crate::controllers::remote_transfer::endpoint)
            .and_then(|endpoint| {
                crate::controllers::remote_transfer::insecurity_warning(endpoint.protocol)
            });
        let dialog_id = eframe::egui::Id::unique("ftp-password-prompt");
        let mut decision: Option<bool> = None;
        let mut open = true;
        paint_modal_scrim(ctx, dialog_id);
        let dialog = Window::new("FTP password")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(RichText::new(&prompt.session).strong());
                ui.label(RichText::new(&identity).monospace());
                if let Some(reason) = &prompt.reason {
                    ui.colored_label(eframe::egui::Color32::from_rgb(230, 160, 60), reason);
                }
                if let Some(warning) = warning {
                    ui.colored_label(eframe::egui::Color32::from_rgb(230, 160, 60), warning);
                }
                ui.add_space(4.0);
                let field = ui.add(prompt.password.field().hint_text("password"));
                dialog_take_keyboard(dialog_id, &field);
                if field.lost_focus()
                    && ui.input(|input| input.key_pressed(eframe::egui::Key::Enter))
                {
                    decision = Some(true);
                }
                checkbox(
                    ui,
                    &mut prompt.remember,
                    "Remember it in the desktop keyring",
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let connect = ui.add(primary_button(ui.ctx(), "Connect"));
                    let cancel = ui.button("Cancel");
                    dialog_focus_ring(&field, &cancel);
                    if connect.clicked() {
                        decision = Some(true);
                    }
                    if cancel.clicked() {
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
        let Some(connect) = decision else {
            return;
        };
        let Some(mut prompt) = self.dialogs.ftp_password_prompt.take() else {
            return;
        };
        self.dialog_give_keyboard_back(ctx, dialog_id);
        let secret = prompt.password.take();
        if !connect || secret.expose().is_empty() {
            return;
        }
        let mut in_keyring = false;
        if prompt.remember {
            let reference = self
                .model
                .session(&prompt.session)
                .and_then(|profile| profile.file_transfer.credential_ref.clone());
            if let Some(reference) = reference {
                match KeyringCredentialStore::new().store(&reference, secret.clone()) {
                    Ok(()) => in_keyring = true,
                    Err(error) => self.notices.error(format!(
                        "the password was not saved in the keyring ({error:?}); it is kept \
                         until OpenXterm closes"
                    )),
                }
            }
        }
        self.ftp_passwords
            .insert(prompt.session.clone(), FtpPassword { secret, in_keyring });
        self.connect_sftp_browser(&prompt.session, prompt.open_workspace);
    }

    /// A refused FTPS certificate: why, its fingerprint, and the choice to
    /// trust exactly it for this session's endpoint. Cancel is the default.
    pub(super) fn show_certificate_prompt(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, RichText, Window};

        let Some(prompt) = self.dialogs.certificate_prompt.as_ref() else {
            return;
        };
        let dialog_id = eframe::egui::Id::unique("ftps-certificate-prompt");
        let mut decision: Option<bool> = None;
        let mut open = true;
        let can_trust = prompt.problem.fault.can_be_trusted();
        paint_modal_scrim(ctx, dialog_id);
        let dialog = Window::new("Certificate not trusted")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label(
                    RichText::new(crate::controllers::remote_transfer::identity_line(
                        &prompt.endpoint,
                    ))
                    .monospace(),
                );
                ui.label(crate::controllers::remote_transfer::certificate_message(
                    &prompt.endpoint.host,
                    prompt.problem.fault,
                    &prompt.problem.fingerprint,
                ));
                if can_trust {
                    ui.label(
                        RichText::new(
                            "Trust it only if the server's administrator confirms this \
                             fingerprint. Only this exact certificate is accepted, only for \
                             this session's endpoint; any other is still checked.",
                        )
                        .weak(),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let trust = ui.add_enabled(
                        can_trust,
                        eframe::egui::Button::new("Trust this certificate"),
                    );
                    let cancel = ui.button("Cancel");
                    dialog_take_keyboard(dialog_id, &cancel);
                    dialog_focus_ring(&trust, &cancel);
                    if trust.clicked() {
                        decision = Some(true);
                    }
                    if cancel.clicked() {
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
        let Some(trust) = decision else {
            return;
        };
        let Some(prompt) = self.dialogs.certificate_prompt.take() else {
            return;
        };
        self.dialog_give_keyboard_back(ctx, dialog_id);
        if !trust {
            return;
        }
        match self
            .model
            .trust_ftps_certificate(&prompt.session, &prompt.problem.fingerprint)
        {
            Ok(()) => self.connect_sftp_browser(&prompt.session, false),
            Err(error) => self.notices.error(error),
        }
    }

    /// Drop the passwords nothing needs any more.
    ///
    /// An FTP password the keyring can give again goes once Remote files shows
    /// another session or none. One that is only here stays until OpenXterm
    /// closes, as its dialog said. A transfer has a copy of its own until it
    /// ends. What was typed into Secure Credentials goes with its window.
    pub(super) fn forget_unused_passwords(&mut self) {
        if self.sessions_view.section_window != Some("Secure Credentials") {
            self.connect.credential.secret.clear();
        }
        let shown = self.transfers.browser.browser_session();
        self.ftp_passwords
            .retain(|session, password| !password.in_keyring || shown == Some(session));
    }

    /// The FTP password for session `name`: the one in use, or read from the
    /// desktop keyring. `None` when it has to be asked for.
    pub(super) fn ftp_password_for(&mut self, name: &str) -> Option<CredentialSecret> {
        if let Some(password) = self.ftp_passwords.get(name) {
            return Some(password.secret.clone());
        }
        let reference = self
            .model
            .session(name)?
            .file_transfer
            .credential_ref
            .clone()?;
        let secret = KeyringCredentialStore::new().lookup(&reference).ok()??;
        let password = FtpPassword {
            secret: secret.clone(),
            in_keyring: true,
        };
        self.ftp_passwords.insert(name.to_string(), password);
        Some(secret)
    }

    /// The Remote files connection for `name`, with its FTP password when
    /// it has one; `Err(Password)` when the password still has to be asked.
    pub(super) fn remote_connection_for(
        &mut self,
        name: &str,
    ) -> Result<crate::remote_files::RemoteConnection, RemoteConnectionNeed> {
        let uses_ftp = self
            .model
            .session(name)
            .and_then(crate::ftp::FtpPlan::for_profile)
            .is_some();
        let password = if uses_ftp {
            self.ftp_password_for(name)
        } else {
            None
        };
        self.model.remote_connection(name, password.as_ref())
    }

    /// Whether `name` reaches its files over FTP or FTPS.
    pub(super) fn uses_ftp(&self, name: &str) -> bool {
        self.model
            .session(name)
            .and_then(crate::ftp::FtpPlan::for_profile)
            .is_some()
    }

    /// The focused terminal, as (tab, pane, id), when its session has ended
    /// and the Remote files pane should pause for it
    /// ([`crate::controllers::file_transfer::remote_pane_mode`]).
    pub(super) fn ended_remote_pane(
        &self,
        session_name: &str,
    ) -> Option<(usize, usize, TerminalId)> {
        use crate::controllers::file_transfer::{remote_pane_mode, RemotePaneMode};

        let TabView::Terminal(tab_index) = self.active_tab else {
            return None;
        };
        let tab = self.terminal_tabs.get(tab_index)?;
        let pane = tab.active_pane_index();
        let id = tab.active_terminal()?;
        let ended = self.terminals.get(id)?.has_ended();
        let mode = remote_pane_mode(
            ended,
            self.session_terminal_live(session_name),
            self.sidebar.remote_browse_after_end == Some(id),
        );
        (mode == RemotePaneMode::Ended).then_some((tab_index, pane, id))
    }

    /// The Remote files pane for a session that has ended: what happened, and
    /// the two ways on. Nothing is listed, so nothing signs in again unasked.
    pub(super) fn show_ended_remote_pane(
        &mut self,
        ui: &mut eframe::egui::Ui,
        session_name: &str,
        (tab, pane, id): (usize, usize, TerminalId),
    ) {
        use eframe::egui::RichText;

        ui.heading("Remote files");
        ui.label(RichText::new(session_name).strong());
        ui.add_space(4.0);
        ui.label(format!(
            "{} Session ended",
            egui_phosphor::regular::LINK_BREAK
        ));
        ui.label(
            RichText::new(
                "Files are not listed while disconnected, so nothing signs in \
                 again on its own.",
            )
            .weak(),
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!(
                    "{} Restart session",
                    egui_phosphor::regular::ARROW_CLOCKWISE
                ))
                .on_hover_text("Reconnect in this tab (R in the terminal)")
                .clicked()
            {
                self.restart_pane(tab, pane);
            }
            if ui
                .button("Browse anyway")
                .on_hover_text("List the files again, signing in if the connection has closed")
                .clicked()
            {
                self.sidebar.remote_browse_after_end = Some(id);
            }
        });
    }

    /// Take a file open for editing out of service when its session's
    /// settings changed. An unchanged copy is simply removed. One holding
    /// edits that were never uploaded is moved, still private, into the
    /// Downloads folder under a `.mine-<stamp>` name, and a warning says where.
    pub(super) fn keep_orphaned_edit(&mut self, edit: &RemoteEdit) {
        use crate::controllers::remote_edit::{
            compact_stamp, downloads_dir_from_user_dirs, side_copy_path,
        };

        let unsaved = match (
            std::fs::read(&edit.local_path),
            std::fs::read(edit.base_path()),
        ) {
            (Ok(local), Ok(base)) => local != base,
            (Ok(_), Err(_)) => true,
            (Err(_), _) => false,
        };
        if !unsaved {
            edit.remove_files();
            return;
        }
        let home = crate::user_folders::home()
            .map(|home| home.to_string_lossy().into_owned())
            .unwrap_or_default();
        let config = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|dir| !dir.is_empty())
            .unwrap_or_else(|| format!("{home}/.config"));
        let folder = std::fs::read_to_string(format!("{config}/user-dirs.dirs"))
            .ok()
            .and_then(|contents| downloads_dir_from_user_dirs(&contents, &home))
            .map(std::path::PathBuf::from)
            .filter(|dir| dir.is_dir())
            .or_else(|| {
                let downloads = std::path::Path::new(&home).join("Downloads");
                downloads.is_dir().then_some(downloads)
            })
            .unwrap_or_else(|| std::path::PathBuf::from(&home));
        let name = edit.remote_path.rsplit('/').next().unwrap_or("edited-file");
        let stamp = compact_stamp(&crate::terminal_history::local_now());
        let kept = folder.join(side_copy_path(name, &stamp));
        // Copy, not rename: the staging folder may be on another filesystem
        // (tmpfs). The copy keeps 0600, since the file may hold secrets.
        let moved = std::fs::copy(&edit.local_path, &kept)
            .and_then(|_| crate::secure_storage::restrict_private_file(&kept));
        match moved {
            Ok(()) => {
                edit.remove_files();
                self.notices.warn(format!(
                    "{} was open for editing when '{}' changed, so it cannot be uploaded \
                     from here. Your edits were kept at {}.",
                    edit.remote_path,
                    edit.session_name,
                    kept.display()
                ));
            }
            Err(error) => {
                // Leave the copy where it is: losing it is worse than a stray
                // file in the staging folder, which goes when OpenXterm exits.
                self.notices.error(format!(
                    "{} was open for editing when '{}' changed, and the edits could not be \
                     kept ({error}). They are still at {} until OpenXterm exits.",
                    edit.remote_path,
                    edit.session_name,
                    edit.local_path.display()
                ));
            }
        }
    }

    /// Whether a terminal opened from `session_name` is still running.
    pub(super) fn session_terminal_live(&self, session_name: &str) -> bool {
        self.terminals.entries.values().any(|entry| {
            matches!(
                &entry.origin,
                Some(crate::workspace_state::TabOrigin::Session { name }) if name == session_name
            ) && !entry.terminal.has_ended()
        })
    }

    /// Make sure a shared connection exists for `session_name`.
    ///
    /// Spawns `ssh -N` under `ControlMaster=auto` once, which backgrounds
    /// itself as the master, or exits when a master is already listening.
    pub(super) fn ensure_control_master(&mut self, session_name: &str) {
        let Some(profile) = self.model.session(session_name) else {
            return;
        };
        let Some(control_path) = self.model.control_path_for(profile) else {
            // No multiplexing available. Every connection stands on its own,
            // exactly as it did before any of this existed.
            return;
        };
        // At most one attempt per destination per run. This is the whole point
        // of the guard: an attempt that loses a race for the socket holds a
        // live connection until it is noticed and ended below. Calling this
        // per listing, as an earlier version did (with `-M`, which never
        // exits on a taken socket), left one of those behind for every
        // directory the user opened, until the application had nothing left
        // to spend.
        // A terminal on this session is already the master, or about to be:
        // it runs under ControlMaster=auto too. Starting a second one beside
        // it is a race whose loser, when it is the terminal, falls back to an
        // unshared connection whose forwards cannot bind. Not recorded as an
        // attempt, so the browser can start its own once the terminal is gone.
        if self.session_terminal_live(session_name) {
            return;
        }
        if !self
            .host_keys
            .control_masters_started
            .insert(control_path.clone())
        {
            return;
        }
        let check = crate::ssh::SshCommand::master_check_argv(profile, Some(&control_path));
        let start = crate::ssh::SshCommand::master_argv(profile, Some(&control_path));
        let (Ok(Some(check)), Ok(Some(start))) = (check, start) else {
            return;
        };
        let env = self.model.session_env(session_name);
        std::thread::spawn(move || {
            let run = |argv: &[String]| {
                std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .envs(env.clone())
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
            };
            // A master left over from an earlier run can still be inside its
            // ControlPersist window. `-O check` answers that without opening a
            // connection and without blocking.
            if run(&check).is_ok_and(|status| status.success()) {
                return;
            }
            // Once it is the master it moves itself to the background and
            // this process exits, closing stderr. One that lost the race to a
            // terminal connecting at the same moment stays, as a connection
            // nobody uses, and says so on stderr.
            let Ok(mut child) = std::process::Command::new(&start[0])
                .args(&start[1..])
                .envs(env)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
            else {
                return;
            };
            if let Some(stderr) = child.stderr.take() {
                use std::io::BufRead;
                let lost = std::io::BufReader::new(stderr)
                    .lines()
                    .map_while(Result::ok)
                    .any(|line| crate::control_master::lost_master_race(&line));
                if lost {
                    let _ = child.kill();
                }
            }
            let _ = child.wait();
        });
    }

    /// Apply whatever listings came back since the last frame.
    pub(super) fn process_listing_events(&mut self) {
        use crate::controllers::directory_load::ListingOutcome;

        while let Ok(event) = self.transfers.listing_events.try_recv() {
            if let Some(failure) = &event.failure {
                self.act_on_remote_failure(event.id.session(), failure);
            }
            // Take the entries before handing the outcome to the controller,
            // which tracks where the pane is, not what is in it.
            let listed = match &event.outcome {
                ListingOutcome::Listed { path, entries } => Some((path.clone(), entries.clone())),
                _ => None,
            };
            if !self
                .transfers
                .directory_load
                .complete(&event.id, event.outcome)
            {
                // A reply for a directory the user has already navigated away
                // from. Dropping it is the point of the generation stamp.
                continue;
            }
            // Only ever into the deferred remote browser this reply belongs to.
            // `show_file_browser` puts a *local* browser here whenever there is
            // none, so without both checks a late reply could teleport the
            // local pane to a remote path, or land on another session's
            // browser after a rebind.
            let addressed = self
                .sftp
                .file_browser
                .as_ref()
                .is_some_and(|browser| !browser.is_direct())
                && self.transfers.browser.browser_session() == Some(event.id.session());
            if !addressed {
                continue;
            }
            let Some(browser) = self.sftp.file_browser.as_mut() else {
                continue;
            };
            match listed {
                Some((path, entries)) => {
                    browser.apply_listing(&path, entries);
                    // The placeholder home the browser was created with is
                    // replaced by the one the host actually reported, or the
                    // Home button would keep returning to it.
                    if event.resolved_home {
                        browser.set_deferred_home(&path);
                    }
                    self.sftp.operation.remote_path = path.to_string_lossy().into_owned();
                }
                None => {
                    if let Some(message) =
                        self.transfers.directory_load.failure().map(str::to_owned)
                    {
                        browser.fail_listing(message);
                    }
                }
            }
        }
    }

    /// Navigate the remote browser to `target`, in the background.
    ///
    /// Every remote move goes through here rather than through `FileBrowser`'s
    /// inline methods, which a deferred browser deliberately does not
    /// implement — the listing is an `sftp` process and cannot happen on the
    /// frame that asks for it.
    pub(super) fn navigate_remote_to(&mut self, target: std::path::PathBuf) {
        let Some(session_name) = self.transfers.browser.browser_session().map(str::to_owned) else {
            return;
        };
        let connection = match self.remote_connection_for(&session_name) {
            Ok(connection) => connection,
            Err(need) => return self.notices.error(need.to_string()),
        };
        self.request_listing(
            session_name,
            connection,
            Some(target.to_string_lossy().into_owned()),
        );
    }

    /// List the remote browser's folder again, to show it as the host has it.
    pub(super) fn relist_remote_folder(&mut self) {
        let here = self
            .sftp
            .file_browser
            .as_ref()
            .filter(|browser| !browser.is_direct())
            .map(|browser| browser.path().to_path_buf());
        if let Some(here) = here {
            self.navigate_remote_to(here);
        }
    }

    /// Move the remote browser to `target` on the follower's behalf: quietly,
    /// since nobody clicked anything that could fail.
    pub(super) fn follow_remote_to(&mut self, target: String) {
        let Some(session_name) = self.transfers.browser.browser_session().map(str::to_owned) else {
            return;
        };
        // Following the shell's folder is SFTP's: an FTP endpoint is another
        // login, often on another host, where that folder means nothing.
        if self.uses_ftp(&session_name) {
            return;
        }
        let Ok(connection) = self.remote_connection_for(&session_name) else {
            return;
        };
        self.request_listing(session_name, connection, Some(target));
    }

    pub(super) fn open_sftp_browser(&mut self, name: &str) {
        self.connect_sftp_browser(name, true);
    }

    pub(super) fn open_contextual_sftp_browser(&mut self, name: &str) {
        self.connect_sftp_browser(name, false);
    }

    /// Connect the remote browser rooted at a directory the session's shell has
    /// already reported, rather than at whatever the host calls home.
    ///
    /// Quieter than [`Self::connect_sftp_browser`] in both senses: it skips the
    /// remote-home round trip, and a failure here was not asked for by anyone, so
    /// it leaves the notice log alone rather than putting a message on screen the
    /// user cannot connect to anything they did.
    pub(super) fn connect_sftp_browser_at(&mut self, name: &str, remote_dir: &str) {
        // Validated locally; nothing here contacts the host. This runs every
        // time the bound shell reports a new directory, so it has to be free.
        if self.uses_ftp(name) {
            return;
        }
        let Ok(connection) = self.remote_connection_for(name) else {
            return;
        };
        if crate::sftp::RemotePath::new(remote_dir).is_err() {
            return;
        }
        let session_name = name.to_string();
        self.sftp.operation.session_name = session_name.clone();
        self.sftp.operation.remote_path = remote_dir.to_string();
        self.sftp.file_browser = Some(FileBrowser::deferred(remote_dir, remote_dir));
        self.transfers
            .browser
            .bind_remote_browser(session_name.clone());
        self.sftp.pending_transfer = None;
        self.sftp.path_input.clear();
        self.sftp.remote_follow.reset(Some(remote_dir));
        self.request_listing(session_name, connection, Some(remote_dir.to_string()));
    }

    /// The next or previous workspace view, cycling Home with the terminal
    /// tabs. The SFTP tab is reached from the ribbon rather than the cycle, so
    /// leaving it lands on Home.
    pub(super) fn cycled_view(&self, forward: bool) -> TabView {
        let active = match self.active_tab {
            TabView::Terminal(index) => Some(index),
            TabView::Home | TabView::Sftp => None,
        };
        let count = self.terminal_tabs.len();
        let next = if forward {
            next_workspace_view(active, count)
        } else {
            previous_workspace_view(active, count)
        };
        match next {
            Some(index) => TabView::Terminal(index),
            None => TabView::Home,
        }
    }

    pub(super) fn remote_session_context(&self) -> Option<&str> {
        let active_origin = match self.active_tab {
            TabView::Terminal(index) => self
                .terminal_tabs
                .get(index)
                .and_then(TerminalTab::active_terminal)
                .and_then(|id| self.terminals.origin(id)),
            // Neither screen has a terminal pane whose origin could name a
            // session; the bound browser answers for both.
            TabView::Home | TabView::Sftp => None,
        };
        contextual_remote_session(
            active_origin,
            matches!(self.active_tab, TabView::Home | TabView::Sftp),
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        )
    }

    pub(super) fn open_sftp_terminal(&mut self, name: &str) {
        match self.model.sftp_argv(name) {
            Ok(argv) => {
                let envs = self.model.session_env(name);
                let origin = crate::workspace_state::TabOrigin::Sftp {
                    name: name.to_string(),
                };
                self.open_terminal_tab_full(
                    &format!("SFTP {name}"),
                    argv,
                    envs,
                    None,
                    Some(origin),
                );
            }
            Err(error) => self.notices.error(error),
        }
    }

    pub(super) fn preview_sftp_operation(&mut self, action: SftpOperationAction) {
        self.sftp.operation.action = action;
        match self
            .model
            .live_sftp_operation_preview_with_runner(&self.sftp.operation, OpenSshSftpBatchRunner)
        {
            Ok(preview) => {
                self.sftp.operation_preview = Some(preview);
                self.notices.acknowledge_all();
            }
            Err(error) => self.notices.error(error),
        }
    }

    pub(super) fn execute_sftp_operation(&mut self, ctx: &eframe::egui::Context) -> Option<u64> {
        self.execute_sftp_operation_with_total(ctx, None)
    }

    /// Launch the drafted SFTP operation on a background thread so the UI
    /// stays responsive; progress arrives as [`TransferEvent`]s. For
    /// downloads, `total_bytes` (the known remote file size, when the
    /// caller has it) lets the panel show a real percentage; the growing
    /// local destination file is polled for bytes transferred.
    pub(super) fn execute_sftp_operation_with_total(
        &mut self,
        ctx: &eframe::egui::Context,
        total_bytes: Option<u64>,
    ) -> Option<u64> {
        let session_name = self.sftp.operation.session_name.trim().to_string();
        let ftp_password = if self.uses_ftp(&session_name) {
            self.ftp_password_for(&session_name)
        } else {
            None
        };
        let job = match self
            .model
            .transfer_job(&self.sftp.operation, ftp_password.as_ref())
        {
            Ok(job) => job,
            Err(error) => {
                self.notices.error(error);
                return None;
            }
        };

        let job_id = self.transfers.next_job;
        self.transfers.next_job += 1;
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.transfers
            .browser
            .authorize_job(job_id, job.session_name(), cancel.clone());
        let sender = self.transfers.sender.clone();
        let ctx = ctx.clone();
        let thread_cancel = cancel.clone();
        let slots = std::sync::Arc::clone(&self.transfers.slots);
        lock_slots(&slots).set_limit(self.prefs.max_transfers_per_session);
        std::thread::spawn(move || {
            let notify = |event| {
                let _ = sender.send(event);
                ctx.request_repaint();
            };
            let is_cancelled = || thread_cancel.load(std::sync::atomic::Ordering::Acquire);
            let (reply, authorization) = std::sync::mpsc::sync_channel(0);
            notify(TransferEvent::Preflight {
                job: job_id,
                session_name: job.session_name().to_string(),
                cancel: cancel.clone(),
                reply,
            });
            if authorization.recv() != Ok(true) || is_cancelled() {
                return notify(TransferEvent::Aborted { job: job_id });
            }
            let operation = match job.build_operation_cancellable(&thread_cancel) {
                Ok(Some(operation)) => operation,
                Ok(None) => return notify(TransferEvent::Aborted { job: job_id }),
                Err(error) => return notify(TransferEvent::Rejected { job: job_id, error }),
            };
            if is_cancelled() {
                return notify(TransferEvent::Aborted { job: job_id });
            }
            // An upload or download waits for one of its session's slots;
            // the slot goes back when `_slot` drops, however the job ends.
            let session = job.session_name().to_string();
            let needs_slot = crate::controllers::transfer_slots::needs_slot(&operation);
            let free = !needs_slot || lock_slots(&slots).try_acquire(&session);
            notify(TransferEvent::Started {
                job: job_id,
                session_name: session.clone(),
                operation: operation.clone(),
                cancel: cancel.clone(),
                queued: !free,
            });
            if !free {
                loop {
                    let guard = lock_slots(&slots);
                    let (mut guard, _) = slots
                        .1
                        .wait_timeout(guard, std::time::Duration::from_millis(250))
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if is_cancelled() {
                        drop(guard);
                        return notify(TransferEvent::Cancelled { job: job_id });
                    }
                    if guard.try_acquire(&session) {
                        break;
                    }
                }
                notify(TransferEvent::Running { job: job_id });
            }
            let _slot = needs_slot.then(|| SlotGuard {
                slots: std::sync::Arc::clone(&slots),
                session: session.clone(),
            });

            // A download's progress is the local destination file growing.
            // An upload's is how far sftp has read the local source, and its
            // total is that file's size; a folder's, the files under it.
            let mut progress = match &operation {
                FileOperationPlan::Download { local_path, .. } => Some((
                    TransferSample::Grows(std::path::PathBuf::from(local_path)),
                    total_bytes,
                )),
                FileOperationPlan::Upload {
                    local_path,
                    recursive: false,
                    ..
                } => std::fs::canonicalize(local_path).ok().map(|path| {
                    let size = std::fs::metadata(&path).ok().map(|meta| meta.len());
                    (TransferSample::ReadBy(path), size)
                }),
                FileOperationPlan::Upload {
                    local_path,
                    recursive: true,
                    ..
                } => std::fs::canonicalize(local_path).ok().map(|path| {
                    let size = crate::sftp::tree_size(&path);
                    (
                        TransferSample::TreeReadBy(path, Default::default()),
                        Some(size),
                    )
                }),
                _ => None,
            };
            let tick_sender = sender.clone();
            let tick_ctx = ctx.clone();
            let mut on_tick = |tick: crate::remote_files::Tick| {
                let Some((sample, total)) = &mut progress else {
                    return;
                };
                // FTP runs in process and counts its own bytes; an sftp
                // process is sampled from outside.
                let pid = match tick {
                    crate::remote_files::Tick::Process(pid) => pid,
                    crate::remote_files::Tick::Bytes(bytes) => {
                        let _ = tick_sender.send(TransferEvent::Progress {
                            job: job_id,
                            bytes,
                            total: *total,
                        });
                        tick_ctx.request_repaint();
                        return;
                    }
                };
                let bytes = match sample {
                    TransferSample::Grows(path) => std::fs::metadata(path).ok().map(|m| m.len()),
                    TransferSample::ReadBy(path) => crate::sftp::read_position(pid, path),
                    TransferSample::TreeReadBy(root, sent) => {
                        let open = crate::sftp::open_file_under(pid, root);
                        let open = open.as_ref().map(|(path, position)| {
                            let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
                            (path.as_path(), *position, size)
                        });
                        Some(sent.observe(open))
                    }
                };
                if let Some(bytes) = bytes {
                    let _ = tick_sender.send(TransferEvent::Progress {
                        job: job_id,
                        bytes,
                        total: *total,
                    });
                    tick_ctx.request_repaint();
                }
            };

            // A connection that drops mid-transfer is tried again, twice, when
            // that is safe; a file problem or a refusing destination is not.
            let mut attempt = 0;
            let outcome = loop {
                let result =
                    job.execute_operation_cancellable(&operation, &thread_cancel, &mut on_tick);
                let Err(error) = &result else {
                    break result;
                };
                let Some(delay) = crate::controllers::transfer_slots::retry_delay(
                    &operation,
                    &error.to_string(),
                    attempt,
                ) else {
                    break result;
                };
                attempt += 1;
                let attempt_text = attempt.to_string();
                crate::logging::record(
                    crate::logging::Level::Warn,
                    None,
                    "transfer retried after a lost connection",
                    &[("session", session.as_str()), ("attempt", &attempt_text)],
                );
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(delay);
                while std::time::Instant::now() < deadline && !is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if is_cancelled() {
                    break Ok(BatchOutcome::Cancelled);
                }
            };
            match outcome {
                Ok(BatchOutcome::Completed(_)) => notify(TransferEvent::Finished {
                    job: job_id,
                    session_name: job.session_name().to_string(),
                    result: Ok(()),
                }),
                Ok(BatchOutcome::Cancelled) => notify(TransferEvent::Cancelled { job: job_id }),
                Err(error) => notify(TransferEvent::Finished {
                    job: job_id,
                    session_name: job.session_name().to_string(),
                    result: Err(error.to_string()),
                }),
            }
        });

        self.sftp.operation_preview = None;
        self.notices.acknowledge_all();
        Some(job_id)
    }

    /// Queue uploads for files dropped onto the SFTP browser, one per
    /// dropped path, into the remote browser's current directory
    /// (overwriting name clashes, since dropping is an explicit action).
    pub(super) fn handle_dropped_uploads(
        &mut self,
        paths: &[std::path::PathBuf],
        ctx: &eframe::egui::Context,
    ) {
        // While the remote home is still being resolved the browser's path is a
        // placeholder, not a directory on the host. Uploading against it would
        // put the files in `/` instead of where the user is about to be.
        if self.transfers.directory_load.path_is_provisional() {
            self.notices
                .error("still connecting: wait for the remote directory to load".to_string());
            return;
        }
        // The folder outlined under the pointer, or else the one on screen.
        let Some(remote_dir) = self
            .sftp
            .drop_into
            .clone()
            .or_else(|| {
                self.sftp
                    .file_browser
                    .as_ref()
                    .map(|browser| browser.path().to_path_buf())
            })
            .map(|dir| dir.display().to_string())
        else {
            return;
        };
        let Some(session) = remote_file_drop_session(
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        )
        .map(str::to_owned) else {
            self.notices
                .error("open a remote SFTP browser before dropping files to upload".to_string());
            return;
        };
        for (local_path, remote_path) in dropped_upload_targets(paths, &remote_dir) {
            self.sftp.operation.session_name = session.clone();
            self.sftp.operation.action = SftpOperationAction::Upload;
            // A dropped folder goes up whole.
            self.sftp.operation.recursive = std::path::Path::new(&local_path).is_dir();
            self.sftp.operation.local_path = local_path;
            self.sftp.operation.remote_path = remote_path;
            self.sftp.operation.conflict_policy = ConflictPolicy::Overwrite;
            let _ = self.execute_sftp_operation(ctx);
        }
    }

    /// Apply the working directories panes reported this frame.
    ///
    /// A shell re-emits its directory on every prompt, so this runs constantly;
    /// everything below is a no-op unless something actually changed.
    pub(super) fn apply_reported_cwds(
        &mut self,
        reported: &[(Option<crate::workspace_state::TabOrigin>, String)],
    ) {
        let bound = self.transfers.browser.browser_session().map(str::to_owned);
        // With the pane open and nothing connected yet, the shell's first report
        // is the cheapest possible moment to connect: it names the directory, so
        // the remote-home lookup can be skipped and only the listing costs a
        // round trip - the same one the "Connect remote files" button pays.
        if bound.is_none()
            && self.prefs.sftp_pane_on_connect
            && self.prefs.sidebar_mode == SidebarMode::RemoteFiles
        {
            if let Some((Some(crate::workspace_state::TabOrigin::Session { name }), path)) =
                reported.first()
            {
                if self.model.supports_sftp(name) {
                    self.connect_sftp_browser_at(&name.clone(), &path.clone());
                }
            }
        }
        let bound = self.transfers.browser.browser_session().map(str::to_owned);
        for (origin, path) in reported {
            match cwd_follow_target(origin.as_ref(), bound.as_deref(), path, |candidate| {
                std::path::Path::new(candidate).is_dir()
            }) {
                // Moved by `drive_remote_follow`, spaced out and only on a
                // change of directory.
                CwdFollowTarget::Remote(path) => self.sftp.remote_follow.report(&path),
                CwdFollowTarget::Local(_) if !self.prefs.sftp_auto_follow => {}
                CwdFollowTarget::Local(path) => {
                    // Same rule as the remote side: a prompt repeating the
                    // directory leaves the pane wherever the user browsed.
                    if self.cwd.local_terminal.as_deref() == Some(path.as_str()) {
                        continue;
                    }
                    self.cwd.local_terminal = Some(path.clone());
                    self.sftp
                        .local_browser
                        .get_or_insert_with(FileBrowser::local)
                        .go_to(std::path::PathBuf::from(path));
                }
                CwdFollowTarget::Ignore => {}
            }
        }
    }

    /// Move the remote browser to the shell's directory once a move is owed
    /// and due.
    pub(super) fn drive_remote_follow(&mut self, ctx: &eframe::egui::Context) {
        let now = std::time::Instant::now();
        let Some(path) = self.sftp.remote_follow.take_due(now) else {
            if let Some(deadline) = self.sftp.remote_follow.next_deadline() {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
            return;
        };
        if !self.prefs.sftp_auto_follow || self.browser_path().as_deref() == Some(&path) {
            return;
        }
        // A listing in the background, as the follower's own: the remote
        // browser has no filesystem to move through inline. The followed path
        // is stamped when that listing lands, so a path the host refuses
        // leaves the browser where it was.
        self.follow_remote_to(path);
    }

    /// Where the remote browser is, as the string the follow state compares on.
    pub(super) fn browser_path(&self) -> Option<String> {
        self.sftp
            .file_browser
            .as_ref()
            .map(|browser| browser.path().display().to_string())
    }

    /// Queue an upload of one local entry into the remote browser's current
    /// directory, or hold it for an overwrite/rename/skip decision when that
    /// name is already taken.
    ///
    /// The mirror of [`Self::download_remote_entry`], and shared the same way:
    /// the dual-pane Upload button and a drag into the remote pane both come
    /// through here, so they get the same conflict prompt rather than one of
    /// them quietly clobbering.
    pub(super) fn upload_local_entry(
        &mut self,
        ctx: &eframe::egui::Context,
        local_path: &std::path::Path,
    ) {
        let mut operation = self.sftp.operation.clone();
        if !bind_browser_operation_session(
            &mut operation,
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        ) {
            self.notices
                .error("open a remote browser before uploading".to_string());
            return;
        }
        let Some(remote) = self.sftp.file_browser.as_ref() else {
            self.notices
                .error("open a remote browser before uploading".to_string());
            return;
        };
        let remote_dir = remote.path().display().to_string();
        let remote_names: Vec<String> = remote
            .entries()
            .iter()
            .map(|entry| entry.name.clone())
            .collect();
        let name = local_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        operation.action = SftpOperationAction::Upload;
        operation.local_path = local_path.display().to_string();
        operation.remote_path = remote_child_path(&remote_dir, &name);
        operation.recursive = local_path.is_dir();
        operation.conflict_policy = ConflictPolicy::Overwrite;
        if remote_names.contains(&name) {
            let renamed_name = conflict_free_name(&name, |candidate| {
                remote_names.iter().any(|existing| existing == candidate)
            });
            let mut renamed = operation.clone();
            renamed.remote_path = remote_child_path(&remote_dir, &renamed_name);
            self.sftp.pending_transfer = Some(PendingDualPaneTransfer {
                operation,
                renamed,
                destination: name,
                renamed_destination: renamed_name,
            });
            return;
        }
        self.sftp.operation = operation;
        let _ = self.execute_sftp_operation(ctx);
    }

    /// The local pane's current directory: where a download goes when
    /// nothing else says.
    pub(super) fn local_pane_dir(&mut self) -> std::path::PathBuf {
        self.sftp
            .local_browser
            .get_or_insert_with(FileBrowser::local)
            .path()
            .to_path_buf()
    }

    /// Queue a download of one remote entry into `local_dir`, or hold it for
    /// an overwrite/rename/skip decision when that name is already taken.
    ///
    /// Shared by the dual-pane Download button, the listings' context menus
    /// and a drag out of the window, so all get the same conflict prompt, the
    /// same real progress percentage, and the same local refresh afterwards.
    /// Only one decision can be held at a time: while one waits, a later
    /// clash downloads under a free name instead of replacing it.
    pub(super) fn download_remote_entry(
        &mut self,
        ctx: &eframe::egui::Context,
        remote_path: &std::path::Path,
        local_dir: &std::path::Path,
    ) {
        let mut operation = self.sftp.operation.clone();
        if !bind_browser_operation_session(
            &mut operation,
            self.transfers.browser.browser_session(),
            self.transfers.browser.browser_provenance(),
        ) {
            self.notices
                .error("open a remote browser before downloading".to_string());
            return;
        }
        // Look up the entry once: whether it is a directory, and (for files) its
        // size, which is what lets the transfer panel show a real percentage
        // rather than a bare byte count.
        let entry = self.sftp.file_browser.as_ref().and_then(|remote| {
            remote
                .entries()
                .iter()
                .find(|entry| remote.child(&entry.name) == *remote_path)
                .map(|entry| (entry.kind, entry.size))
        });
        let is_dir = entry
            .map(|(kind, _)| kind == EntryKind::Directory)
            .unwrap_or(false);
        let name = remote_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        operation.action = SftpOperationAction::Download;
        operation.remote_path = remote_path.display().to_string();
        operation.local_path = local_dir.join(&name).display().to_string();
        operation.recursive = is_dir;
        operation.conflict_policy = ConflictPolicy::Overwrite;
        if local_dir.join(&name).exists() {
            let renamed_name =
                conflict_free_name(&name, |candidate| local_dir.join(candidate).exists());
            let mut renamed = operation.clone();
            renamed.local_path = local_dir.join(&renamed_name).display().to_string();
            if self.sftp.pending_transfer.is_none() {
                self.sftp.pending_transfer = Some(PendingDualPaneTransfer {
                    operation,
                    renamed,
                    destination: name,
                    renamed_destination: renamed_name,
                });
                return;
            }
            operation = renamed;
        }
        self.sftp.operation = operation;
        // Only a file has a meaningful total for the progress readout.
        let total = entry
            .filter(|(kind, _)| *kind != EntryKind::Directory)
            .map(|(_, size)| size);
        let _ = self.execute_sftp_operation_with_total(ctx, total);
        if let Some(local) = self.sftp.local_browser.as_mut() {
            local.refresh();
        }
    }

    /// Run an answered [`SftpEntryPrompt`]: build the operation it describes and
    /// launch it.
    ///
    /// Nothing refreshes the listing here - the transfer runs on a background
    /// thread, so re-reading now would read the directory as it was before. The
    /// `Finished` event re-reads it once the operation has actually landed.
    pub(super) fn run_sftp_entry_prompt(
        &mut self,
        ctx: &eframe::egui::Context,
        prompt: &SftpEntryPrompt,
    ) {
        match sftp_prompt_operations(prompt) {
            Ok(drafts) => {
                for draft in drafts {
                    self.sftp.operation = draft;
                    let _ = self.execute_sftp_operation(ctx);
                }
            }
            Err(error) => self.notices.error(error),
        }
    }

    /// Move a remote entry into `folder` on the same host: a rename, which
    /// never replaces an entry of the same name already there.
    pub(super) fn move_remote_entry(
        &mut self,
        ctx: &eframe::egui::Context,
        session_name: &str,
        entry: &std::path::Path,
        folder: &std::path::Path,
    ) {
        let entry = entry.to_string_lossy();
        let Some(destination) =
            crate::controllers::remote_move::moved_into(&entry, &folder.to_string_lossy())
        else {
            return;
        };
        self.sftp.operation = SftpOperationDraft {
            session_name: session_name.to_string(),
            action: SftpOperationAction::Rename,
            remote_path: entry.to_string(),
            new_remote_path: destination,
            conflict_policy: ConflictPolicy::FailIfExists,
            // The drop itself, onto a named folder, is the confirmation.
            confirmed: true,
            ..SftpOperationDraft::default()
        };
        let _ = self.execute_sftp_operation(ctx);
    }
}

/// The transfer slots, even if a worker panicked while holding the lock:
/// the counts stay usable, and refusing every later transfer would be worse.
fn lock_slots(
    slots: &(
        std::sync::Mutex<crate::controllers::transfer_slots::TransferSlots>,
        std::sync::Condvar,
    ),
) -> std::sync::MutexGuard<'_, crate::controllers::transfer_slots::TransferSlots> {
    slots
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A taken transfer slot, given back when the job ends however it ends,
/// waking the transfers waiting for one.
struct SlotGuard {
    slots: std::sync::Arc<(
        std::sync::Mutex<crate::controllers::transfer_slots::TransferSlots>,
        std::sync::Condvar,
    )>,
    session: String,
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        lock_slots(&self.slots).release(&self.session);
        self.slots.1.notify_all();
    }
}
