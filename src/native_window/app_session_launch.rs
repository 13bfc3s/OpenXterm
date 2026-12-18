//! Launching saved sessions into terminals.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn open_session_terminal(&mut self, name: &str) {
        self.open_session_terminal_in(name, None);
    }

    /// Open a tab on the saved session `name`; with `start_dir`, an SSH shell
    /// that starts in that remote folder ("Open terminal here").
    pub(super) fn open_session_terminal_in(&mut self, name: &str, start_dir: Option<&str>) {
        if let Some(refusal) = self.host_key_refusal(name) {
            self.notices.error(refusal);
            return;
        }
        let launch = match start_dir {
            Some(dir) => self
                .model
                .ssh_argv_in(name, dir)
                .map(SessionLaunch::terminal),
            None => self.model.session_launch(name),
        };
        let launch = match launch {
            Ok(launch) => launch,
            Err(error) => {
                self.notices.error(error);
                return;
            }
        };
        match launch {
            SessionLaunch::Terminal { argv, cwd } => {
                let mut envs = self.model.session_env(name);
                // A marker of its own, so a directory probe can tell this
                // tab's shell from another tab's on the same connection.
                let marker = self
                    .model
                    .session(name)
                    .is_some_and(|profile| profile.kind == SessionKind::Ssh)
                    .then(|| {
                        let marker = format!("{}-{}", std::process::id(), self.cwd.next_marker);
                        self.cwd.next_marker += 1;
                        marker
                    });
                if let Some(marker) = &marker {
                    envs.push((
                        crate::control_master::TAB_MARKER_VAR.to_string(),
                        marker.clone(),
                    ));
                }
                let tabs_before = self.terminal_tabs.len();
                let profile = self
                    .model
                    .session(name)
                    .and_then(|session| session.terminal_profile.clone());
                let origin = crate::workspace_state::TabOrigin::Session {
                    name: name.to_string(),
                };
                self.open_terminal_tab_in(name, argv, envs, profile, Some(origin), cwd);
                if let Some(marker) = marker {
                    if self.terminal_tabs.len() > tabs_before {
                        if let Some(id) = self
                            .terminal_tabs
                            .last()
                            .and_then(|tab| tab.bound().first().copied())
                        {
                            self.cwd.markers.insert(id, marker);
                        }
                    }
                }
                // The workstation shape: the remote files come up beside the
                // terminal on connect.
                //
                // The pane used only to be *revealed*, and connecting was left
                // to whenever the shell happened to emit OSC 7 — which a bare
                // `sh`, a BSD or an appliance never does, so on those hosts the
                // files never appeared at all. It now asks for the listing
                // itself. Nothing waits on it: `connect_sftp_browser` builds an
                // argv and hands the round trip to a worker, so this returns in
                // the same frame and the terminal is live and focused while the
                // remote side is still resolving. It deliberately does not open
                // the SFTP tab — the terminal is what the user asked for, and
                // its own files sidebar is where these land.
                // Opened from the file browser, which is already on this
                // session: there is nothing to connect, and reconnecting would
                // move it away from the folder the user was in.
                if start_dir.is_none()
                    && self.prefs.sftp_pane_on_connect
                    && self.model.supports_sftp(name)
                {
                    self.select_sidebar_mode(SidebarMode::RemoteFiles);
                    // There is one browser, so connecting would retarget it. An
                    // open SFTP tab is an explicit workspace on some other host;
                    // silently repointing it — relabelling the tab and swapping
                    // the files under a drag — is not what connecting a terminal
                    // asked for. Leave it alone and let the sidebar's Connect
                    // button be the deliberate act.
                    let claimed_elsewhere = self.sftp.tab_open
                        && self
                            .transfers
                            .browser
                            .browser_session()
                            .is_some_and(|bound| bound != name);
                    if !claimed_elsewhere {
                        self.connect_sftp_browser(name, false);
                    }
                }
            }
            // VNC and RDP have no terminal to attach to; they hand off to an
            // installed GUI client.
            SessionLaunch::External(argv) => {
                match std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .spawn()
                {
                    Ok(_) => {
                        self.notices.acknowledge_all();
                        self.model.status = format!("Launched '{name}' ({})", argv.join(" "));
                    }
                    Err(error) => self
                        .notices
                        .error(format!("could not launch '{name}': {error}")),
                }
            }
            SessionLaunch::Browser => self.open_sftp_browser(name),
        }
    }

    pub(super) fn invalidate_saved_session_bindings(&mut self, changed_session: Option<&str>) {
        let matches =
            |session_name: &str| changed_session.is_none_or(|changed| changed == session_name);

        let invalidated_edits = if let Some(changed) = changed_session {
            self.host_keys.checks.invalidate(changed);
            self.transfers.browser.invalidate_session(changed)
        } else {
            self.host_keys.checks.clear();
            self.transfers.browser.invalidate_all_sessions()
        };
        for job in invalidated_edits {
            job.remove_scratch();
        }
        if self
            .sftp
            .remote_clipboard
            .as_ref()
            .is_some_and(|clipboard| matches(&clipboard.session))
        {
            self.sftp.remote_clipboard = None;
        }
        if self
            .transfers
            .browser
            .browser_session()
            .is_some_and(matches)
        {
            self.sftp.file_browser = None;
            self.transfers.browser.clear_browser();
            self.sftp.path_input.clear();
        }
        if self
            .sftp
            .pending_transfer
            .as_ref()
            .is_some_and(|pending| matches(&pending.operation.session_name))
        {
            self.sftp.pending_transfer = None;
        }
        // Files open for editing on a changed session can no longer be written
        // back: the session may point somewhere else now. Unsaved work in them
        // is moved somewhere the user can find it rather than deleted.
        let mut orphaned: Vec<RemoteEdit> = Vec::new();
        self.transfers.browser.retain_edits(
            |job| {
                if matches(&job.edit().session_name) {
                    job.remove_scratch();
                    false
                } else {
                    true
                }
            },
            |edit| {
                if matches(&edit.session_name) {
                    orphaned.push(edit.clone());
                    false
                } else {
                    true
                }
            },
        );
        for edit in orphaned {
            self.keep_orphaned_edit(&edit);
        }
        if self
            .dialogs
            .edit_conflict
            .as_ref()
            .is_some_and(|conflict| matches(&conflict.edit.session_name))
        {
            self.dialogs.edit_conflict = None;
        }
        let stale: Vec<TerminalId> = self
            .terminals
            .iter()
            .filter(|(id, _)| {
                let owned_session = match self.terminals.origin(*id) {
                    Some(crate::workspace_state::TabOrigin::Session { name })
                    | Some(crate::workspace_state::TabOrigin::Sftp { name }) => matches(name),
                    _ => false,
                };
                owned_session
            })
            .map(|(id, _)| id)
            .collect();
        for id in stale {
            self.terminals.clear_origin(id);
        }
        if matches(&self.sftp.operation.session_name) {
            self.sftp.operation_preview = None;
        }
    }
}
