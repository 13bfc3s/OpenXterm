//! Opening terminal tabs and local shells.

use super::*;

impl NativeWorkstationApp {
    /// Open an embedded terminal tab running `argv`; on PTY failure fall
    /// back to spawning an external terminal emulator.
    pub(super) fn open_terminal_tab(&mut self, title: &str, argv: Vec<String>) {
        self.open_terminal_tab_full(title, argv, Vec::new(), None, None);
    }

    /// On-disk history target for a tab being opened: the per-host file
    /// path plus retention, or `None` when history is disabled or the tab
    /// has no remote host (local shells are never logged). Sessions and
    /// SFTP terminals are keyed by their saved session's host/IP, so
    /// reconnecting later reuses the same file.
    pub(super) fn history_config_for_origin(
        &self,
        origin: Option<&crate::workspace_state::TabOrigin>,
    ) -> Option<crate::terminal_history::HistoryTarget> {
        use crate::workspace_state::TabOrigin;
        let retention = self.prefs.history_retention()?;
        let (label, host) = match origin? {
            TabOrigin::Session { name } | TabOrigin::Sftp { name } => {
                (name.clone(), self.model.session(name)?.host.clone())
            }
            TabOrigin::Local { .. } => return None,
        };
        let dir = self.prefs.history_dir()?;
        let path = crate::terminal_history::history_path_for_host(&dir, &host)?;
        Some(crate::terminal_history::HistoryTarget {
            path,
            retention,
            label,
        })
    }

    /// Open a terminal tab with extra child environment variables, an
    /// optional terminal profile controlling its appearance, and an
    /// optional restorable origin recorded for the workspace state.
    pub(super) fn open_terminal_tab_full(
        &mut self,
        title: &str,
        argv: Vec<String>,
        envs: Vec<(String, String)>,
        profile: Option<String>,
        origin: Option<crate::workspace_state::TabOrigin>,
    ) {
        self.open_terminal_tab_in(title, argv, envs, profile, origin, None);
    }

    /// Like [`Self::open_terminal_tab_full`], starting the child in `cwd`.
    /// Saved local sessions use this to open in their own directory.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_terminal_tab_in(
        &mut self,
        title: &str,
        argv: Vec<String>,
        envs: Vec<(String, String)>,
        profile: Option<String>,
        origin: Option<crate::workspace_state::TabOrigin>,
        cwd: Option<String>,
    ) {
        self.launch_terminal(title, argv, envs, profile, origin, cwd, None);
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_terminal(
        &mut self,
        title: &str,
        argv: Vec<String>,
        envs: Vec<(String, String)>,
        profile: Option<String>,
        origin: Option<crate::workspace_state::TabOrigin>,
        cwd: Option<String>,
        recovery_id: Option<u64>,
    ) {
        let history = self.history_config_for_origin(origin.as_ref());
        let cwd_path = cwd.as_deref().map(std::path::Path::new);
        // The saved profile's kind, so the tab shows its own protocol's icon.
        // Looked up here because `TabOrigin::Session` carries only a name.
        let session_kind = match origin.as_ref() {
            Some(crate::workspace_state::TabOrigin::Session { name }) => {
                self.model.session(name).map(|profile| profile.kind)
            }
            _ => None,
        };
        // One that is running is shown even with the setting off, which is
        // about new ones: nothing else would show or end it.
        let running = recovery_id.is_some_and(crate::persistent_shell::is_running);
        let persistent = (self.prefs.persistent_local_shells || running)
            && matches!(
                &origin,
                Some(crate::workspace_state::TabOrigin::Local { .. })
            );
        let mut ends_with_the_window = None;
        let result = if persistent {
            let key = if running { None } else { self.recovery_key() };
            match EmbeddedTerminal::persistent(title, &argv[0], cwd_path, recovery_id, key) {
                // A new shell is better an ordinary one than none at all.
                Err(error) if recovery_id.is_none() => {
                    ends_with_the_window = Some(error);
                    EmbeddedTerminal::spawn_in(title, &argv, &envs, 80, 24, history, cwd_path)
                }
                result => result,
            }
        } else {
            EmbeddedTerminal::spawn_in(title, &argv, &envs, 80, 24, history, cwd_path)
        };
        match result {
            Ok(mut terminal) => {
                terminal.set_scrollback_limit(self.prefs.scrollback_limit);
                let kind = tab_kind_from_origin(origin.as_ref(), session_kind);
                let id = self.terminals.insert(terminal, kind, origin.clone());
                if origin.is_none() {
                    self.terminals.set_launch(
                        id,
                        TerminalLaunch {
                            title: title.to_string(),
                            argv: argv.clone(),
                            envs: envs.clone(),
                            cwd: cwd.clone(),
                        },
                    );
                }
                let mut tab = TerminalTab::new(id);
                tab.profile = profile;
                // Remember the attachment for the Home view's recents list.
                // Recorded only once the spawn succeeded, so a failed connect
                // never leaves a phantom entry.
                if let Some(origin) = origin.clone() {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|elapsed| elapsed.as_secs())
                        .unwrap_or(0);
                    record_recent_session(
                        &mut self.prefs.recent_sessions,
                        origin,
                        now,
                        RECENT_SESSION_LIMIT,
                    );
                    let _ = self.prefs.save();
                }
                self.terminal_tabs.push(tab);
                self.active_tab = TabView::Terminal(self.terminal_tabs.len() - 1);
                self.notices.acknowledge_all();
                if let Some(error) = ends_with_the_window {
                    self.notices.warn(format!(
                        "This shell ends when you quit. It could not be made persistent: {error}"
                    ));
                }
            }
            Err(error) if persistent && recovery_id.is_some() => self
                .notices
                .error(format!("Could not open persistent shell: {error}")),
            Err(error) => {
                let plan = TerminalEmulator::detect().plan_for(&argv);
                match plan.spawn() {
                    Ok(_) => {
                        self.notices.error(format!(
                            "Embedded terminal unavailable ({error}); opened external terminal"
                        ));
                    }
                    Err(fallback_error) => {
                        self.notices.error(format!(
                            "Failed to open terminal: {error}; external fallback failed: {fallback_error}"
                        ));
                    }
                }
            }
        }
    }

    pub(super) fn open_local_terminal(&mut self) {
        self.open_local_terminal_with(self.settings_view.selected_profile.clone());
    }

    pub(super) fn open_local_terminal_with(&mut self, selected: Option<String>) {
        self.open_recoverable_local(selected, None);
    }
    pub(super) fn open_recoverable_local(
        &mut self,
        selected: Option<String>,
        recovery_id: Option<u64>,
    ) {
        let profile = selected
            .as_deref()
            .and_then(|name| self.prefs.profile(name));
        let argv = profile
            .and_then(|profile| profile.shell.clone())
            .filter(|shell| !shell.trim().is_empty())
            .map(|shell| vec![shell])
            .unwrap_or_else(local_shell_argv);
        let title = selected
            .clone()
            .map(|name| format!("Local ({name})"))
            .unwrap_or_else(|| "Local".to_string());
        // A profile's folder that no longer exists is reported, and the shell
        // starts where it would have without one, rather than not at all.
        let cwd = profile
            .and_then(|profile| {
                profile.start_directory(
                    std::env::var_os("HOME")
                        .filter(|home| !home.is_empty())
                        .map(std::path::PathBuf::from)
                        .as_deref(),
                )
            })
            .and_then(|dir| {
                if dir.is_dir() {
                    Some(dir.display().to_string())
                } else {
                    self.notices.warn(format!(
                        "The profile's working directory '{}' is not a folder; \
                         the shell starts in the usual place.",
                        dir.display()
                    ));
                    None
                }
            });
        let origin = crate::workspace_state::TabOrigin::Local {
            profile: selected.clone(),
        };
        self.launch_terminal(
            &title,
            argv,
            Vec::new(),
            selected,
            Some(origin),
            cwd,
            recovery_id,
        );
    }

    /// Send a named snippet to the focused pane of `tab_index` as a
    /// paste (plus Enter when the snippet is marked auto-run). While
    /// Broadcast is active the snippet goes to every open pane instead,
    /// matching how typed input behaves.
    pub(super) fn send_snippet(&mut self, tab_index: usize, name: &str) {
        let Some(snippet) = self.prefs.snippet(name).cloned() else {
            return;
        };
        let text = snippet.paste_text();
        if text.is_empty() {
            return;
        }
        let deliver = |terminal: &mut EmbeddedTerminal| {
            terminal.write_paste(&text);
            if snippet.auto_run {
                terminal.write_input(b"\r");
            }
        };
        let targets = self.broadcast_targets_of(tab_index);
        if targets.is_empty() {
            if let Some(id) = self
                .terminal_tabs
                .get(tab_index)
                .and_then(TerminalTab::active_terminal)
            {
                if let Some(terminal) = self.terminals.get_mut(id) {
                    deliver(terminal);
                }
            }
        } else {
            for id in targets {
                if let Some(terminal) = self.terminals.get_mut(id) {
                    deliver(terminal);
                }
            }
        }
    }
}
