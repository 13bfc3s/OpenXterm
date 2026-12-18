//! NativeWorkstationModel: the non-egui workstation state.

use super::*;

#[derive(Debug)]
pub struct NativeWorkstationModel {
    pub(super) active_section: String,
    pub(super) status: String,
    pub(super) store: Option<SessionStore>,
    pub(super) store_error: Option<String>,
    pub(super) editing: Option<String>,
    pub(super) transfer_queue: TransferQueue,
    /// Where OpenSSH control sockets go, when multiplexing is available.
    ///
    /// The socket path itself is per-profile — see
    /// [`crate::control_master::destination_discriminator`] — so only the
    /// directory is resolved once. `None` in tests, which build the model
    /// through [`Self::with_store`] and assert on argv that must not depend on
    /// the machine running them.
    pub(super) runtime_dir: Option<std::path::PathBuf>,
    pub form: SessionForm,
    pub sidebar_filter: String,
}

impl Default for NativeWorkstationModel {
    fn default() -> Self {
        let (store, store_error) = match SessionStore::open_default() {
            Ok(store) => (Some(store), None),
            Err(error) => (None, Some(error.to_string())),
        };
        let mut model = Self::new(store, store_error);
        // Only the running application multiplexes. Resolving it here rather
        // than inside the argv builders keeps those pure and their tests
        // independent of whether the machine has an XDG runtime directory.
        model.runtime_dir = crate::control_master::runtime_dir_from_env();
        model
    }
}

impl NativeWorkstationModel {
    pub(super) fn new(store: Option<SessionStore>, store_error: Option<String>) -> Self {
        Self {
            active_section: "Local Terminal".to_string(),
            status: "Ready - local workstation shell".to_string(),
            store,
            store_error,
            editing: None,
            transfer_queue: TransferQueue::default(),
            runtime_dir: None,
            form: SessionForm::default(),
            sidebar_filter: String::new(),
        }
    }

    /// The control socket for `profile`, when multiplexing is available.
    ///
    /// Per profile rather than per host: two saved sessions reaching the same
    /// `user@host:port` through different keys or different jump hosts are
    /// different connections and must not share one.
    pub(super) fn control_path_for(&self, profile: &SessionProfile) -> Option<String> {
        crate::control_master::prepare_instance(
            self.runtime_dir.as_deref(),
            std::process::id(),
            &crate::control_master::destination_discriminator(profile),
        )
    }

    /// This process's socket directory, if it has one.
    pub fn instance_socket_dir(&self) -> Option<std::path::PathBuf> {
        self.runtime_dir
            .as_deref()
            .map(|dir| crate::control_master::instance_dir(dir, std::process::id()))
    }

    /// Build a model backed by a specific store (used by tests and tools).
    pub fn with_store(store: SessionStore) -> Self {
        Self::new(Some(store), None)
    }

    pub fn title(&self) -> &'static str {
        crate::APP_NAME
    }

    pub fn sidebar_title(&self) -> &'static str {
        "Sessions"
    }

    pub fn sections(&self) -> &'static [&'static str] {
        &SECTIONS
    }

    /// The function-ribbon labels, read off the table the toolbar draws.
    pub fn toolbar_actions(&self) -> Vec<&'static str> {
        RIBBON.iter().map(|(label, _, _)| *label).collect()
    }

    pub fn active_section(&self) -> &str {
        &self.active_section
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn store_error(&self) -> Option<&str> {
        self.store_error.as_deref()
    }

    pub fn select_section(&mut self, section: &str) {
        if self.sections().contains(&section) {
            // The status line keeps its last real event: "Ready - Settings"
            // outlived the Settings window and said nothing the window didn't.
            self.active_section = section.to_string();
        }
    }

    /// Names of all saved SSH sessions, in stored order.
    pub fn session_names(&self) -> Vec<String> {
        self.store
            .as_ref()
            .map(|store| {
                store
                    .sessions()
                    .iter()
                    .map(|session| session.name.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `ssh -O stop` and its environment for every saved session that can
    /// share a connection, one per control socket.
    pub fn master_stop_commands(&self) -> Vec<CommandLine> {
        let mut sockets = std::collections::HashSet::new();
        self.session_names()
            .iter()
            .filter_map(|name| {
                let profile = self.session(name)?;
                if !matches!(profile.kind, SessionKind::Ssh | SessionKind::Sftp) {
                    return None;
                }
                let control_path = self.control_path_for(profile)?;
                if !sockets.insert(control_path.clone()) {
                    return None;
                }
                let argv = SshCommand::master_stop_argv(profile, Some(&control_path)).ok()??;
                Some((argv, self.session_env(name)))
            })
            .collect()
    }

    pub fn session(&self, name: &str) -> Option<&SessionProfile> {
        self.store.as_ref().and_then(|store| store.find(name))
    }

    /// Sessions matching the sidebar filter (case-insensitive against
    /// name, host, username, folder, and tags). An empty filter matches
    /// everything.
    pub(super) fn filtered_sessions(&self) -> Vec<&SessionProfile> {
        let needle = self.sidebar_filter.trim().to_lowercase();
        let sessions = self
            .store
            .as_ref()
            .map(|store| store.sessions())
            .unwrap_or_default();
        sessions
            .iter()
            .filter(|session| {
                needle.is_empty()
                    || session.name.to_lowercase().contains(&needle)
                    || session.host.to_lowercase().contains(&needle)
                    || session.username.to_lowercase().contains(&needle)
                    || session
                        .folder
                        .as_deref()
                        .is_some_and(|folder| folder.to_lowercase().contains(&needle))
                    || session
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(&needle))
            })
            .collect()
    }

    /// Resolve quick connect's query to a saved session and, when it names
    /// one, clear the query: it has done its job, and left in place it went
    /// on filtering the sessions list, so a session saved afterwards was
    /// nowhere to be seen (found in the keyboard-only pass of #150).
    pub fn take_quick_connect_session(&mut self) -> Option<String> {
        let name = self.quick_connect_session()?;
        self.sidebar_filter.clear();
        Some(name)
    }

    /// Resolve the saved session activated by quick connect. Exact names win;
    /// otherwise use the first match in the same order shown in the sidebar.
    pub fn quick_connect_session(&self) -> Option<String> {
        let query = self.sidebar_filter.trim();
        if query.is_empty() {
            return None;
        }
        self.filtered_sessions()
            .into_iter()
            .find(|session| session.name.eq_ignore_ascii_case(query))
            .map(|session| session.name.clone())
            .or_else(|| {
                self.grouped_sessions()
                    .into_iter()
                    .flat_map(|(_, sessions)| sessions)
                    .next()
                    .map(|(name, _)| name)
            })
    }

    /// Filtered sessions grouped for the sidebar: named folders sorted
    /// alphabetically, then unfoldered sessions under an empty-string
    /// group. Within a group, favorites come first; the stored order is
    /// otherwise preserved. Each entry is `(name, favorite)`.
    pub fn grouped_sessions(&self) -> Vec<(String, Vec<(String, bool)>)> {
        let mut groups: Vec<(String, Vec<(String, bool)>)> = Vec::new();
        for session in self.filtered_sessions() {
            let folder = session.folder.clone().unwrap_or_default();
            let entry = (session.name.clone(), session.favorite);
            match groups.iter_mut().find(|(name, _)| *name == folder) {
                Some((_, members)) => members.push(entry),
                None => groups.push((folder, vec![entry])),
            }
        }
        groups.sort_by(|(a, _), (b, _)| match (a.is_empty(), b.is_empty()) {
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => a.cmp(b),
        });
        for (_, members) in &mut groups {
            members.sort_by_key(|(_, favorite)| !*favorite);
        }
        groups
    }

    /// A saved session's own accent color, ignoring group inheritance.
    pub fn session_own_color(&self, name: &str) -> Option<[u8; 3]> {
        self.store
            .as_ref()
            .and_then(|store| store.find(name))
            .and_then(|profile| profile.color)
    }

    /// The folder (group) a saved session belongs to, if any.
    pub fn session_folder(&self, name: &str) -> Option<String> {
        self.store
            .as_ref()
            .and_then(|store| store.find(name))
            .and_then(|profile| profile.folder.clone())
    }

    /// The distinct group (folder) names in use, sorted.
    pub fn group_names(&self) -> Vec<String> {
        self.store
            .as_ref()
            .map(|store| store.group_names())
            .unwrap_or_default()
    }

    /// Move a session into `folder` (empty ungroups it).
    pub fn set_session_group(&mut self, name: &str, folder: &str) -> Result<(), String> {
        self.store_mut()?
            .set_session_group(name, folder)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Mark whether `name`'s tunnel comes up when OpenXterm starts.
    pub fn set_tunnel_at_launch(&mut self, name: &str, at_launch: bool) -> Result<(), String> {
        self.store_mut()?
            .set_tunnel_at_launch(name, at_launch)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Sessions whose tunnel should come up when OpenXterm starts.
    pub fn tunnels_to_start_at_launch(&self) -> Vec<String> {
        self.store
            .as_ref()
            .map(|store| {
                crate::controllers::tunnel_supervisor::tunnels_to_start_at_launch(store.sessions())
            })
            .unwrap_or_default()
    }

    /// Sessions marked to start at launch whose tunnel was held back because
    /// other computers could use it, with why.
    pub fn tunnels_held_back_at_launch(&self) -> Vec<(String, String)> {
        self.store
            .as_ref()
            .map(|store| {
                crate::controllers::tunnel_supervisor::tunnels_held_back_at_launch(store.sessions())
            })
            .unwrap_or_default()
    }

    /// Reorder `dragged` before/after `target` (adopting its group).
    pub fn move_session(&mut self, dragged: &str, target: &str, after: bool) -> Result<(), String> {
        self.store_mut()?
            .move_session(dragged, target, after)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Group `dragged` with `target`, creating a group named `new_name` if
    /// `target` is ungrouped.
    pub fn group_sessions(
        &mut self,
        dragged: &str,
        target: &str,
        new_name: &str,
    ) -> Result<(), String> {
        self.store_mut()?
            .group_sessions(dragged, target, new_name)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Names of the sessions in group (folder) `folder`, in stored order.
    pub fn sessions_in_group(&self, folder: &str) -> Vec<String> {
        self.store
            .as_ref()
            .map(|store| store.sessions_in_group(folder))
            .unwrap_or_default()
    }

    /// Move every session in group `from` to group `to` (empty ungroups).
    /// Returns how many sessions moved.
    pub fn rename_group(&mut self, from: &str, to: &str) -> Result<usize, String> {
        self.store_mut()?
            .rename_group(from, to)
            .map_err(|error| error.to_string())
    }

    /// Rename a saved session (its display name), preserving all other
    /// fields. Fails if the new name is empty or already taken.
    pub fn rename_session(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        if new.is_empty() {
            return Err("session name cannot be empty".to_string());
        }
        if new == old {
            return Ok(());
        }
        let mut profile = self
            .store
            .as_ref()
            .and_then(|store| store.find(old))
            .cloned()
            .ok_or_else(|| format!("session '{old}' not found"))?;
        profile.name = new.to_string();
        self.store_mut()?
            .update(old, profile)
            .map_err(|error| error.to_string())
    }

    /// A clone of a saved session's profile, by name.
    pub fn session_profile(&self, name: &str) -> Option<SessionProfile> {
        self.store
            .as_ref()
            .and_then(|store| store.find(name))
            .cloned()
    }

    /// A saved session's `user@host:port` endpoint label, for the status bar.
    pub fn session_endpoint(&self, name: &str) -> Option<String> {
        self.store
            .as_ref()
            .and_then(|store| store.find(name))
            .map(|profile| {
                if profile.port == 22 {
                    profile.destination()
                } else {
                    format!("{}:{}", profile.destination(), profile.port)
                }
            })
    }

    pub(super) fn store_mut(&mut self) -> Result<&mut SessionStore, String> {
        self.store
            .as_mut()
            .ok_or_else(|| "session store unavailable".to_string())
    }

    /// Validate the form, save the new session, and clear the form.
    /// Returns the saved session's name.
    pub fn add_session_from_form(&mut self) -> Result<String, String> {
        let profile = self.form.to_profile()?;
        let name = profile.name.clone();
        self.store_mut()?
            .add(profile)
            .map_err(|error| error.to_string())?;
        self.form.clear();
        self.status = format!("Saved session '{name}'");
        Ok(name)
    }

    /// The session name currently being edited, if any.
    pub fn editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    /// Load a saved session into the form for editing.
    pub fn begin_edit(&mut self, name: &str) -> Result<(), String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?
            .clone();
        self.form.name = profile.name.clone();
        self.form.kind = profile.kind;
        self.form.host = profile.host.clone();
        self.form.port = profile.port.to_string();
        self.form.username = profile.username.clone();
        self.form.auth_method = match profile.auth_method {
            AuthMethod::Agent => "agent".to_string(),
            AuthMethod::IdentityFile => "identity".to_string(),
            AuthMethod::Password => "password".to_string(),
        };
        self.form.identity_file = profile.identity_file.clone().unwrap_or_default();
        self.form.credential_ref = profile
            .credential_ref
            .as_ref()
            .map(|reference| reference.as_str().to_string())
            .unwrap_or_default();
        self.form.remote_directory = profile.remote_directory.clone().unwrap_or_default();
        self.form.transfer = crate::controllers::remote_transfer::TransferForm::from_settings(
            &profile.file_transfer,
        );
        if let Some(jump) = profile.jump_host.as_deref() {
            self.form.jump_host = jump.host.clone();
            self.form.jump_username = jump.username.clone();
            self.form.jump_port = jump.port.to_string();
        } else {
            self.form.jump_host.clear();
            self.form.jump_username.clear();
            self.form.jump_port.clear();
        }
        self.form.folder = profile.folder.clone().unwrap_or_default();
        self.form.color = profile.color;
        self.form.tags = profile.tags.join(", ");
        self.form.favorite = profile.favorite;
        self.form.terminal_profile = profile.terminal_profile.clone().unwrap_or_default();
        self.form.keepalive_seconds = profile
            .keepalive_seconds
            .map(|seconds| seconds.to_string())
            .unwrap_or_default();
        self.form.x11_forwarding = match profile.x11_forwarding {
            None => String::new(),
            Some(X11ForwardingMode::Untrusted) => "untrusted".to_string(),
            Some(X11ForwardingMode::Trusted) => "trusted".to_string(),
        };
        self.form.agent_forwarding = profile.agent_forwarding;
        self.form.compression = profile.compression;
        self.form.port_forwards =
            crate::controllers::port_forwards::format_forward_lines(&profile.port_forwards);
        self.form.command = profile.command.clone().unwrap_or_default();
        self.form.keep_shell_after_command = profile.keep_shell_after_command;
        self.form.start_tunnel_at_launch = profile.start_tunnel_at_launch;
        self.form.working_directory = profile.working_directory.clone().unwrap_or_default();
        self.form.device = profile.device.clone().unwrap_or_default();
        self.form.baud = profile
            .baud
            .map(|baud| baud.to_string())
            .unwrap_or_default();
        self.editing = Some(name.to_string());
        self.status = format!("Editing session '{name}'");
        Ok(())
    }

    pub fn cancel_edit(&mut self) {
        // Only an edit that was open was cancelled. Opening the wizard and
        // closing it after a save both come through here too, and saying
        // "Edit cancelled" then contradicted what had just happened.
        if self.editing.take().is_some() {
            self.status = "Edit cancelled".to_string();
        }
        self.form.clear();
    }

    /// Save the form: updates the session being edited, or adds a new one.
    /// Editing preserves jump-host authentication details.
    /// Save the form: a new session, or the one being edited. Returns the
    /// name it was saved under, which an edit may have changed.
    pub fn save_form(&mut self) -> Result<String, String> {
        let Some(original) = self.editing.clone() else {
            return self.add_session_from_form();
        };
        let base = self
            .session(&original)
            .ok_or_else(|| format!("no saved session named '{original}'"))?
            .clone();
        let updated = self.form.apply_to(&base)?;
        let new_name = updated.name.clone();
        self.store_mut()?
            .update(&original, updated)
            .map_err(|error| error.to_string())?;
        self.editing = None;
        self.form.clear();
        self.status = format!("Updated session '{new_name}'");
        Ok(new_name)
    }

    /// Clone a saved session under a fresh "(copy)" name and persist it.
    /// Returns the new session's name.
    pub fn duplicate_session(&mut self, name: &str) -> Result<String, String> {
        let mut copy = self
            .session(name)
            .cloned()
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        let base = copy.name.clone();
        let mut candidate = format!("{base} (copy)");
        let mut counter = 2;
        while self.session(&candidate).is_some() {
            candidate = format!("{base} (copy {counter})");
            counter += 1;
        }
        copy.name = candidate.clone();
        self.store_mut()?
            .add(copy)
            .map_err(|error| error.to_string())?;
        self.status = format!("Duplicated session '{base}' as '{candidate}'");
        Ok(candidate)
    }

    pub fn remove_session(&mut self, name: &str) -> Result<(), String> {
        let removed = self
            .store_mut()?
            .remove(name)
            .map_err(|error| error.to_string())?;
        if removed {
            self.status = format!("Removed session '{name}'");
        }
        Ok(())
    }

    /// The full `ssh` argv (program first) for a saved session.
    /// The argv for `name`'s standalone tunnel; see [`SshCommand::tunnel_argv`].
    pub fn tunnel_argv(&self, name: &str) -> Result<Vec<String>, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        SshCommand::tunnel_argv(profile).map_err(|error| error.to_string())
    }

    pub fn ssh_argv(&self, name: &str) -> Result<Vec<String>, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        let command = SshCommand::from_profile_multiplexed(
            profile,
            self.control_path_for(profile).as_deref(),
        )
        .map_err(|error| format!("{error:?}"))?
        .with_remote_command(profile);
        Ok(command.argv().to_vec())
    }

    /// [`Self::ssh_argv`] with the shell starting in the remote folder `dir`.
    pub fn ssh_argv_in(&self, name: &str, dir: &str) -> Result<Vec<String>, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        if profile.kind != SessionKind::Ssh {
            return Err(format!("'{name}' is not an SSH session"));
        }
        let command = SshCommand::from_profile_multiplexed(
            profile,
            self.control_path_for(profile).as_deref(),
        )
        .map_err(|error| format!("{error:?}"))?
        .starting_in(dir);
        Ok(command.argv().to_vec())
    }

    /// The argv that reads where `name`'s shells are from the remote `/proc`,
    /// or `None` when it has no shared connection to send it over.
    pub fn cwd_probe_argv(&self, name: &str) -> Result<Option<Vec<String>>, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        SshCommand::cwd_probe_argv(profile, self.control_path_for(profile).as_deref())
            .map_err(|error| format!("{error:?}"))
    }

    /// The argv that tests X11 forwarding to `name`, over its shared
    /// connection when it has one.
    pub fn x11_probe_argv(&self, name: &str) -> Result<Vec<String>, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        SshCommand::x11_probe_argv(profile, self.control_path_for(profile).as_deref())
            .map_err(|error| format!("{error:?}"))
    }

    /// A browser plan rooted at a directory the caller already knows, skipping
    /// the remote-home lookup.
    ///
    /// [`Self::live_sftp_browser_plan`] contacts the host to ask where home is.
    /// When the session's own shell has already said where it is - through
    /// OSC 7 - that answer is better *and* free, so this builds the plan around
    /// it directly. Nothing here touches the network.
    pub fn sftp_browser_plan_at(
        &self,
        name: &str,
        remote_dir: &str,
    ) -> Result<SftpBrowserPlan, String> {
        let root = RemotePath::new(remote_dir).map_err(|_| "invalid remote path".to_string())?;
        let connection = self.sftp_connection_plan(name)?;
        Ok(SftpBrowserPlan::new(name.to_string(), root, connection))
    }

    /// Whether a saved session can be browsed over SFTP. Unknown names cannot.
    pub fn supports_sftp(&self, name: &str) -> bool {
        self.session(name)
            .is_some_and(|profile| profile.kind.supports_sftp())
    }

    /// Trust exactly the FTPS certificate with SHA-256 `fingerprint` for
    /// session `name`'s current endpoint, and save it. Step 1 of #162 drops
    /// the pin again whenever the endpoint changes.
    pub fn trust_ftps_certificate(&mut self, name: &str, fingerprint: &str) -> Result<(), String> {
        if fingerprint.len() != 64 || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("not a SHA-256 fingerprint".to_string());
        }
        let mut profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?
            .clone();
        profile.file_transfer.trusted_certificate = Some(fingerprint.to_ascii_lowercase());
        self.store_mut()?
            .update(name, profile)
            .map_err(|error| error.to_string())
    }

    pub fn sftp_connection_plan(&self, name: &str) -> Result<SftpConnectionPlan, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        // A session set to FTP or FTPS is never browsed over SFTP instead:
        // the identity the files are reached as is the one that was chosen.
        let protocol = profile.file_transfer.protocol;
        if protocol != crate::sessions::TransferProtocol::Sftp {
            return Err(format!(
                "'{name}' reaches its files over {}, not SFTP",
                protocol.short_name()
            ));
        }
        SftpConnectionPlan::from_profile_multiplexed(
            profile,
            self.control_path_for(profile).as_deref(),
        )
        .map_err(|error| format!("{error:?}"))
    }

    /// The full `sftp` argv (program first) for a saved session.
    ///
    /// Password-auth sessions still pass only the opaque session target to
    /// OpenSSH; no plaintext secret is ever serialized into argv.
    pub fn sftp_argv(&self, name: &str) -> Result<Vec<String>, String> {
        Ok(self.sftp_connection_plan(name)?.argv().to_vec())
    }

    pub fn credential_reference_for_session(&self, name: &str) -> Result<CredentialRef, String> {
        self.session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?
            .credential_ref
            .clone()
            .ok_or_else(|| format!("session '{name}' has no credential reference"))
    }

    pub fn store_credential_from_draft<S>(
        &mut self,
        draft: &mut CredentialDraft,
        store: &mut S,
    ) -> Result<(), String>
    where
        S: CredentialStore,
    {
        let name = draft.session_name.trim();
        let secret = draft.secret.trim_end_matches(['\r', '\n']);
        if secret.is_empty() {
            return Err("credential secret is required".to_string());
        }
        let reference = self.credential_reference_for_session(name)?;
        store
            .store(&reference, CredentialSecret::new(secret.to_string()))
            .map_err(crate::logging::flatten)?;
        draft.secret.clear();
        self.status = format!("Stored credential for '{name}'");
        Ok(())
    }

    pub fn delete_credential_from_draft<S>(
        &mut self,
        draft: &CredentialDraft,
        store: &mut S,
    ) -> Result<bool, String>
    where
        S: CredentialStore,
    {
        let name = draft.session_name.trim();
        let reference = self.credential_reference_for_session(name)?;
        let removed = store.delete(&reference).map_err(crate::logging::flatten)?;
        self.status = if removed {
            format!("Deleted credential for '{name}'")
        } else {
            format!("No credential stored for '{name}'")
        };
        Ok(removed)
    }

    /// Environment variables to set on a spawned ssh/sftp process so a
    /// keyring-stored password is supplied automatically: OpenSSH is told
    /// to route prompts through this binary in askpass mode, which looks
    /// the secret up in the desktop keyring (nothing secret appears in
    /// argv, env, or on disk - only the opaque keyring:// reference).
    pub fn session_env(&self, name: &str) -> Vec<(String, String)> {
        self.session(name)
            .map(crate::credentials::askpass_env)
            .unwrap_or_default()
    }

    /// Build a pure remote SFTP browser plan for a saved session without
    /// touching the network. If no start directory is saved, this falls back
    /// to `/`; user-facing live opens should use
    /// [`NativeWorkstationModel::live_sftp_browser_plan`] so OpenSSH can
    /// resolve the remote account's actual home directory.
    pub fn sftp_browser_plan(&self, name: &str) -> Result<SftpBrowserPlan, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        let home = profile
            .remote_directory
            .as_deref()
            .map(RemotePath::new)
            .transpose()
            .map_err(|_| "invalid remote SFTP start directory".to_string())?
            .unwrap_or_else(|| RemotePath::new("/").expect("root remote path is valid"));
        Ok(SftpBrowserPlan::new(
            name.to_string(),
            home,
            self.sftp_connection_plan(name)?,
        ))
    }

    /// Build a live remote SFTP browser plan, resolving the remote account's
    /// home directory via `pwd` when the saved session has no explicit start
    /// directory. This keeps the UI from opening at `/` for normal accounts
    /// while still honoring configured folders exactly.
    pub fn live_sftp_browser_plan(&self, name: &str) -> Result<SftpBrowserPlan, String> {
        self.live_sftp_browser_plan_with_runner(name, OpenSshSftpBatchRunner)
    }

    pub fn live_sftp_browser_plan_with_runner<R>(
        &self,
        name: &str,
        runner: R,
    ) -> Result<SftpBrowserPlan, String>
    where
        R: SftpBatchRunner,
    {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        if profile.remote_directory.is_some() {
            return self.sftp_browser_plan(name);
        }
        let connection = self.sftp_connection_plan(name)?;
        let home = OpenSshSftpListingProvider::with_runner(connection.clone(), runner)
            .resolve_home_dir()
            .map_err(|error| format!("failed to resolve remote SFTP home: {error}"))?;
        Ok(SftpBrowserPlan::new(name.to_string(), home, connection))
    }

    pub fn sftp_operation_plan(
        &self,
        draft: &SftpOperationDraft,
    ) -> Result<FileOperationPlan, String> {
        let browser = self.sftp_browser_plan(draft.session_name.trim())?;
        self.sftp_operation_plan_for_browser(&browser, draft)
    }

    /// Package an SFTP operation for execution off the UI thread. Builds
    /// without touching the network; the returned job resolves the remote
    /// home itself only when a relative path requires it.
    pub fn sftp_transfer_job(&self, draft: &SftpOperationDraft) -> Result<SftpTransferJob, String> {
        self.transfer_job(draft, None)
    }

    /// The connection the Remote files pane uses for session `name`: SFTP,
    /// or FTP/FTPS with `ftp_password`. `Err(RemoteConnectionNeed::Password)`
    /// when the session uses FTP and no password was given.
    pub fn remote_connection(
        &self,
        name: &str,
        ftp_password: Option<&crate::credentials::CredentialSecret>,
    ) -> Result<crate::remote_files::RemoteConnection, RemoteConnectionNeed> {
        let profile = self.session(name).ok_or_else(|| {
            RemoteConnectionNeed::Error(format!("no saved session named '{name}'"))
        })?;
        match crate::ftp::FtpPlan::for_profile(profile) {
            Some(plan) => match ftp_password {
                Some(password) => Ok(crate::remote_files::RemoteConnection::Ftp(
                    plan,
                    password.clone(),
                )),
                None => Err(RemoteConnectionNeed::Password),
            },
            None => self
                .sftp_connection_plan(name)
                .map(crate::remote_files::RemoteConnection::Sftp)
                .map_err(RemoteConnectionNeed::Error),
        }
    }

    /// [`Self::sftp_transfer_job`] over whichever protocol the session uses.
    pub fn transfer_job(
        &self,
        draft: &SftpOperationDraft,
        ftp_password: Option<&crate::credentials::CredentialSecret>,
    ) -> Result<SftpTransferJob, String> {
        let name = draft.session_name.trim();
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        let home = profile
            .remote_directory
            .as_deref()
            .map(RemotePath::new)
            .transpose()
            .map_err(|_| "invalid remote SFTP start directory".to_string())?;
        Ok(SftpTransferJob {
            session_name: name.to_string(),
            connection: self
                .remote_connection(name, ftp_password)
                .map_err(|need| need.to_string())?,
            home,
            draft: draft.clone(),
        })
    }

    /// Build an SFTP operation plan using the live remote home directory when
    /// the saved session has no explicit SFTP start directory. This keeps
    /// relative operations from unexpectedly targeting `/`.
    pub fn live_sftp_operation_plan_with_runner<R>(
        &self,
        draft: &SftpOperationDraft,
        runner: R,
    ) -> Result<FileOperationPlan, String>
    where
        R: SftpBatchRunner,
    {
        self.sftp_transfer_job(draft)?
            .build_operation_with_runner(runner)
    }

    pub fn live_sftp_operation_preview_with_runner<R>(
        &self,
        draft: &SftpOperationDraft,
        runner: R,
    ) -> Result<String, String>
    where
        R: SftpBatchRunner,
    {
        let operation = self.live_sftp_operation_plan_with_runner(draft, runner)?;
        operation
            .to_sftp_batch_command()
            .map(|batch| batch.trim_end().to_string())
    }

    pub(super) fn sftp_operation_plan_for_browser(
        &self,
        browser: &SftpBrowserPlan,
        draft: &SftpOperationDraft,
    ) -> Result<FileOperationPlan, String> {
        build_sftp_operation(browser.home(), draft)
    }

    pub fn sftp_operation_execution_plan(
        &self,
        draft: &SftpOperationDraft,
    ) -> Result<SftpOperationExecutionPlan, String> {
        let browser = self.sftp_browser_plan(draft.session_name.trim())?;
        self.sftp_operation_execution_plan_for_browser(browser, draft)
    }

    pub fn live_sftp_operation_execution_plan(
        &self,
        draft: &SftpOperationDraft,
    ) -> Result<SftpOperationExecutionPlan, String> {
        self.live_sftp_operation_execution_plan_with_runner(draft, OpenSshSftpBatchRunner)
    }

    pub fn live_sftp_operation_execution_plan_with_runner<R>(
        &self,
        draft: &SftpOperationDraft,
        runner: R,
    ) -> Result<SftpOperationExecutionPlan, String>
    where
        R: SftpBatchRunner,
    {
        let browser = self.live_sftp_browser_plan_with_runner(draft.session_name.trim(), runner)?;
        self.sftp_operation_execution_plan_for_browser(browser, draft)
    }

    pub(super) fn sftp_operation_execution_plan_for_browser(
        &self,
        browser: SftpBrowserPlan,
        draft: &SftpOperationDraft,
    ) -> Result<SftpOperationExecutionPlan, String> {
        let operation = self.sftp_operation_plan_for_browser(&browser, draft)?;
        Ok(SftpOperationExecutionPlan::new(
            browser.session_name().to_string(),
            browser.connection().clone(),
            operation,
        ))
    }

    pub fn transfer_queue_summary_label(&self) -> String {
        self.transfer_queue.summary().label()
    }

    /// Transfers queued or running: the ones quitting would cut off.
    pub fn unfinished_transfer_count(&self) -> usize {
        let summary = self.transfer_queue.summary();
        summary.pending + summary.running
    }

    /// All transfers in enqueue order, for the transfer panel.
    pub fn transfer_entries(&self) -> &[crate::transfer_queue::Transfer] {
        self.transfer_queue.entries()
    }

    /// Mark a queued transfer cancelled (its background process, if any,
    /// is killed separately via its cancellation token).
    pub fn cancel_queued_transfer(&mut self, id: TransferId) {
        let _ = self.transfer_queue.cancel(id);
    }

    /// Drop finished transfers from the panel; running/pending stay.
    pub fn clear_finished_transfers(&mut self) -> usize {
        self.transfer_queue.clear_finished()
    }

    /// Drop one finished transfer from the panel.
    pub fn dismiss_transfer(&mut self, id: TransferId) -> bool {
        self.transfer_queue.dismiss(id)
    }

    /// Record sampled byte progress for a running transfer (best effort:
    /// ignored once the transfer has left the running state).
    pub fn update_queued_transfer_progress(
        &mut self,
        id: TransferId,
        bytes: u64,
        total: Option<u64>,
    ) {
        let _ = self.transfer_queue.update_progress(id, bytes, total);
    }

    /// Export all saved sessions to a JSON file.
    pub fn export_sessions(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("export path is required".to_string());
        }
        let store = self
            .store
            .as_ref()
            .ok_or_else(|| "session store is unavailable".to_string())?;
        let count = store.export_to(path).map_err(|error| error.to_string())?;
        self.status = format!("Exported {count} session(s) to {path}");
        Ok(())
    }

    /// Import sessions from a JSON export, merging by name; existing names
    /// and invalid profiles are skipped.
    pub fn import_sessions(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("import path is required".to_string());
        }
        let store = self
            .store
            .as_mut()
            .ok_or_else(|| "session store is unavailable".to_string())?;
        let (added, skipped) = store.import_from(path).map_err(|error| error.to_string())?;
        self.status = format!("Imported {added} session(s) from {path} ({skipped} skipped)");
        Ok(())
    }

    /// Import `Host` entries from the user's OpenSSH client config as
    /// sessions, merging by name (existing names and invalid entries are
    /// skipped). Reads `$OPENXTERM_SSH_CONFIG` when set (tests), otherwise
    /// `~/.ssh/config`.
    pub fn import_ssh_config(&mut self) -> Result<(), String> {
        let path = std::env::var_os("OPENXTERM_SSH_CONFIG")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| std::path::PathBuf::from(home).join(".ssh").join("config"))
            })
            .ok_or_else(|| "could not locate ~/.ssh/config".to_string())?;
        let contents = std::fs::read_to_string(&path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        let default_user = std::env::var("USER").unwrap_or_default();
        let profiles = crate::ssh_config::parse_ssh_config(&contents, &default_user);
        let store = self
            .store
            .as_mut()
            .ok_or_else(|| "session store is unavailable".to_string())?;
        let (added, skipped) = store
            .import_profiles(profiles)
            .map_err(|error| error.to_string())?;
        self.status = format!(
            "Imported {added} session(s) from {} ({skipped} skipped)",
            path.display()
        );
        Ok(())
    }

    /// Import sessions from a MobaXterm export (`.mxtsessions`) or a
    /// `MobaXterm.ini` at `path`, merging by name like the other importers.
    /// Sessions with no equivalent here are counted and named in the status
    /// line rather than dropped silently. Returns the terminal looks the
    /// imported sessions point at, for the caller to add to the preferences.
    pub fn import_mobaxterm_sessions(
        &mut self,
        path: &str,
    ) -> Result<Vec<crate::mobaxterm_import::TerminalLook>, String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("enter the path of a .mxtsessions file or MobaXterm.ini".into());
        }
        let bytes =
            std::fs::read(path).map_err(|error| format!("could not read {path}: {error}"))?;
        // MobaXterm writes Windows-1252; everything it writes into a session
        // line is ASCII, so a lossy read only affects folder and session names
        // with accented characters.
        let contents = String::from_utf8_lossy(&bytes);
        let default_user = std::env::var("USER").unwrap_or_default();
        let import = crate::mobaxterm_import::parse_mobaxterm_sessions(&contents, &default_user);
        let store = self
            .store
            .as_mut()
            .ok_or_else(|| "session store is unavailable".to_string())?;
        let (added, skipped) = store
            .import_profiles(import.profiles)
            .map_err(|error| error.to_string())?;
        let unsupported = import.skipped.len();
        self.status = format!(
            "Imported {added} MobaXterm session(s) from {path} ({skipped} already present or invalid, {unsupported} without an OpenXterm equivalent)"
        );
        if let Some(first) = import.skipped.first() {
            self.status
                .push_str(&format!(" — e.g. {}: {}", first.name, first.reason));
        }
        if !import.unresolved_credentials.is_empty() {
            let names: Vec<&str> = import
                .unresolved_credentials
                .iter()
                .map(|(session, _)| session.as_str())
                .collect();
            self.status.push_str(&format!(
                ". {} used a MobaXterm saved credential this file does not include, so they \
                 log in as '{default_user}' for now; check: {}",
                names.len(),
                names.join(", ")
            ));
        }
        Ok(import.looks)
    }

    /// Write every saved session MobaXterm can hold to a `.mxtsessions` file
    /// at `path`, for MobaXterm's "Import sessions from file". Sessions it
    /// cannot hold are counted and named in the status line.
    pub fn export_mobaxterm_sessions(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("enter the path to write the .mxtsessions file to".into());
        }
        let store = self
            .store
            .as_ref()
            .ok_or_else(|| "session store is unavailable".to_string())?;
        let export = crate::mobaxterm_export::export_mobaxterm_sessions(store.sessions());
        crate::secure_storage::write_private_atomic(
            std::path::Path::new(path),
            export.text.as_bytes(),
        )
        .map_err(|error| format!("could not write {path}: {error}"))?;
        self.status = format!(
            "Exported {} session(s) to {path} for MobaXterm ({} without a MobaXterm equivalent)",
            export.exported,
            export.skipped.len()
        );
        if let Some(first) = export.skipped.first() {
            self.status
                .push_str(&format!(" \u{2014} e.g. {}: {}", first.name, first.reason));
        }
        Ok(())
    }

    /// Parse the user's ~/.ssh/known_hosts (or `$OPENXTERM_KNOWN_HOSTS`
    /// for tests) into displayable entries.
    pub fn known_hosts(&self) -> Vec<crate::host_keys::KnownHostEntry> {
        let path = std::env::var_os("OPENXTERM_KNOWN_HOSTS")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| {
                    std::path::PathBuf::from(home)
                        .join(".ssh")
                        .join("known_hosts")
                })
            });
        path.and_then(|path| std::fs::read_to_string(path).ok())
            .map(|contents| crate::host_keys::parse_known_hosts(&contents))
            .unwrap_or_default()
    }

    /// Write a scanned first-contact host key into known_hosts
    /// atomically (creating the file and its directory if needed). The
    /// caller is responsible for having shown the fingerprint for
    /// verification first. No-op if an entry for the same pattern and
    /// algorithm already exists.
    pub fn trust_scanned_host_key(
        &mut self,
        host: &str,
        port: u16,
        algorithm: &str,
        key_base64: &str,
    ) -> Result<(), String> {
        let path = Self::known_hosts_path().ok_or("could not locate known_hosts")?;
        let contents = std::fs::read_to_string(&path).unwrap_or_default();
        let Some(updated) =
            crate::host_keys::append_known_host(&contents, host, port, algorithm, key_base64)
        else {
            self.status = format!("known_hosts already trusts {host}:{port} ({algorithm})");
            return Ok(());
        };
        crate::secure_storage::write_private_atomic(&path, updated.as_bytes())
            .map_err(|error| format!("could not replace {}: {error}", path.display()))?;
        self.status = format!("Trusted {host}:{port} ({algorithm}) in known_hosts");
        Ok(())
    }

    /// Raw known_hosts contents (empty when the file is missing), for
    /// pre-connect host-key comparisons.
    pub fn known_hosts_contents(&self) -> String {
        Self::known_hosts_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default()
    }

    /// The known_hosts path used by [`known_hosts`] and
    /// [`remove_known_host_entries`].
    pub(super) fn known_hosts_path() -> Option<std::path::PathBuf> {
        std::env::var_os("OPENXTERM_KNOWN_HOSTS")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| {
                    std::path::PathBuf::from(home)
                        .join(".ssh")
                        .join("known_hosts")
                })
            })
    }

    /// Remove every non-hashed known_hosts entry for `host`, writing the
    /// file atomically and keeping the previous contents as a `.old`
    /// backup (mirroring `ssh-keygen -R`). Returns how many lines were
    /// removed.
    pub fn remove_known_host_entries(&mut self, host: &str) -> Result<usize, String> {
        let path = Self::known_hosts_path().ok_or("could not locate known_hosts")?;
        let contents = std::fs::read_to_string(&path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        let (updated, removed) = crate::host_keys::remove_known_host(&contents, host);
        if removed == 0 {
            return Ok(0);
        }
        let backup = path.with_extension("old");
        crate::secure_storage::write_private_atomic(&backup, contents.as_bytes())
            .map_err(|error| format!("could not write backup {}: {error}", backup.display()))?;
        crate::secure_storage::write_private_atomic(&path, updated.as_bytes())
            .map_err(|error| format!("could not replace {}: {error}", path.display()))?;
        self.status = format!("Removed {removed} known_hosts entr(y/ies) for '{host}'");
        Ok(removed)
    }

    /// Saved sessions that configure port forwards, with human-readable
    /// `-L/-R/-D` specs for display.
    pub fn sessions_with_port_forwards(&self) -> Vec<(String, Vec<String>)> {
        self.store
            .as_ref()
            .map(|store| {
                store
                    .sessions()
                    .iter()
                    .filter(|profile| !profile.port_forwards.is_empty())
                    .map(|profile| {
                        let specs = profile
                            .port_forwards
                            .iter()
                            .map(|forward| format!("{} {}", forward.ssh_flag(), forward.ssh_spec()))
                            .collect();
                        (profile.name.clone(), specs)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// X11/Wayland environment diagnostics for the current desktop session.
    pub fn x11_diagnostic_report(&self) -> Vec<String> {
        use crate::x11::{DesktopSession, RemoteGuiWorkflow, X11Diagnostic};

        let display = std::env::var("DISPLAY").ok();
        let xauthority = std::env::var("XAUTHORITY").ok();
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop_session = if session_type.eq_ignore_ascii_case("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
        {
            DesktopSession::Wayland
        } else if session_type.eq_ignore_ascii_case("x11") || display.is_some() {
            DesktopSession::X11
        } else {
            DesktopSession::Unknown
        };

        let diagnostic =
            X11Diagnostic::inspect(display.as_deref(), xauthority.as_deref(), desktop_session);
        let mut report: Vec<String> = vec![
            format!("DISPLAY: {}", display.as_deref().unwrap_or("(not set)")),
            format!(
                "XAUTHORITY: {}",
                xauthority.as_deref().unwrap_or("(not set)")
            ),
            format!("Desktop session: {desktop_session:?}"),
        ];
        if diagnostic.requires_attention() {
            report.extend(diagnostic.messages().iter().map(ToString::to_string));
        } else {
            report.push("X11 forwarding environment looks ready.".to_string());
        }
        if desktop_session == DesktopSession::Wayland {
            let workflow = RemoteGuiWorkflow::wayland_guidance();
            report.push(format!(
                "{} Helpers: {}.",
                workflow.summary(),
                workflow.helper_tools().join(", ")
            ));
        }
        report
    }

    /// Structured display / X11-forwarding diagnostics for the X11
    /// workspace: classifies `DISPLAY`, notes the session type, and (when
    /// `xauth` is available) checks that a forwarding cookie exists for
    /// the current display.
    pub fn x11_display_diagnostics(&self) -> crate::x11::DisplayDiagnostics {
        use crate::x11::{DesktopSession, DisplayDiagnostics};

        let display = std::env::var("DISPLAY").ok();
        let xauthority = std::env::var("XAUTHORITY").ok();
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let session = if session_type.eq_ignore_ascii_case("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
        {
            DesktopSession::Wayland
        } else if session_type.eq_ignore_ascii_case("x11") || display.is_some() {
            DesktopSession::X11
        } else {
            DesktopSession::Unknown
        };

        // Best-effort `xauth list`; absence is reported as a finding, not
        // an error. Only attempted when a display is actually set.
        let xauth_output = display
            .as_deref()
            .filter(|d| !d.trim().is_empty())
            .and_then(|_| {
                let argv = xauth_list_argv();
                std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .output()
                    .ok()
                    .filter(|out| out.status.success())
                    .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            });

        DisplayDiagnostics::analyze(
            display.as_deref(),
            xauthority.as_deref(),
            session,
            xauth_output.as_deref(),
        )
    }

    /// Record a background transfer as running in the queue.
    /// Add a transfer that is waiting for a slot: it shows as queued until
    /// [`Self::start_pending_transfer`].
    pub fn enqueue_pending_transfer(&mut self, operation: FileOperationPlan) -> TransferId {
        self.transfer_queue.enqueue(operation)
    }

    /// A queued transfer got its slot and is running.
    pub fn start_pending_transfer(&mut self, id: TransferId) {
        let _ = self.transfer_queue.start(id);
    }

    pub fn begin_queued_transfer(&mut self, operation: FileOperationPlan) -> TransferId {
        let id = self.transfer_queue.enqueue(operation);
        self.transfer_queue
            .start(id)
            .expect("freshly enqueued transfer is pending");
        id
    }

    /// Record the outcome of a background transfer started with
    /// [`NativeWorkstationModel::begin_queued_transfer`].
    pub fn finish_queued_transfer(
        &mut self,
        id: TransferId,
        session_name: &str,
        result: Result<(), String>,
    ) {
        match result {
            Ok(()) => {
                let _ = self.transfer_queue.complete(id);
                self.status = format!("File operation done for '{session_name}'");
            }
            Err(message) => {
                let _ = self
                    .transfer_queue
                    .fail(id, TransferFailure::network(message));
            }
        }
    }

    pub fn execute_sftp_operation_with_runner<R>(
        &mut self,
        draft: &SftpOperationDraft,
        runner: R,
    ) -> Result<(), String>
    where
        R: SftpBatchRunner,
    {
        let plan = self.sftp_operation_execution_plan(draft)?;
        self.execute_sftp_operation_plan_with_runner(plan, runner)
    }

    pub fn live_execute_sftp_operation_with_runner<R>(
        &mut self,
        draft: &SftpOperationDraft,
        runner: R,
    ) -> Result<(), String>
    where
        R: SftpBatchRunner + Clone,
    {
        let plan = self.live_sftp_operation_execution_plan_with_runner(draft, runner.clone())?;
        self.execute_sftp_operation_plan_with_runner(plan, runner)
    }

    pub(super) fn execute_sftp_operation_plan_with_runner<R>(
        &mut self,
        plan: SftpOperationExecutionPlan,
        runner: R,
    ) -> Result<(), String>
    where
        R: SftpBatchRunner,
    {
        let transfer_id = self.transfer_queue.enqueue(plan.operation().clone());
        self.transfer_queue
            .start_next()
            .ok_or_else(|| "no pending SFTP transfer to execute".to_string())?;

        match plan.execute_with_runner(runner) {
            Ok(()) => {
                self.transfer_queue
                    .complete(transfer_id)
                    .map_err(|error| format!("failed to complete transfer: {error:?}"))?;
                self.status = format!("File operation done for '{}'", plan.session_name());
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.transfer_queue
                    .fail(transfer_id, TransferFailure::network(message.clone()))
                    .map_err(|queue_error| {
                        format!("failed to record transfer failure: {queue_error:?}")
                    })?;
                Err(message)
            }
        }
    }

    /// Build the external-terminal launch plan that connects to a saved
    /// session (fallback when the embedded terminal cannot start).
    pub fn connect_plan(&self, name: &str) -> Result<ExternalTerminalPlan, String> {
        Ok(TerminalEmulator::detect().plan_for(&self.ssh_argv(name)?))
    }

    /// How to launch the saved session `name`, dispatched on its kind, so a
    /// serial console or a saved local shell opens correctly instead of every
    /// session being handed to `ssh`.
    pub fn session_launch(&self, name: &str) -> Result<SessionLaunch, String> {
        let profile = self
            .session(name)
            .ok_or_else(|| format!("no saved session named '{name}'"))?;
        let port = profile.port.to_string();
        match profile.kind {
            SessionKind::Ssh => Ok(SessionLaunch::terminal(self.ssh_argv(name)?)),
            // SFTP is browsed rather than shelled into; the caller opens the
            // remote file browser for it.
            SessionKind::Sftp => Ok(SessionLaunch::Browser),
            SessionKind::Telnet => Ok(SessionLaunch::terminal(telnet_argv(&profile.host, &port)?)),
            SessionKind::Rsh => Ok(SessionLaunch::terminal(rlogin_argv(
                &profile.host,
                &profile.username,
            )?)),
            SessionKind::RawSocket => Ok(SessionLaunch::terminal(raw_socket_argv(
                &profile.host,
                &port,
            )?)),
            SessionKind::Serial => {
                let device = profile.device.as_deref().unwrap_or_default();
                let baud = profile
                    .baud
                    .map(|baud| baud.to_string())
                    .unwrap_or_default();
                Ok(SessionLaunch::terminal(serial_console_argv(
                    device,
                    &baud,
                    &available_serial_tools(),
                )?))
            }
            SessionKind::Vnc => Ok(SessionLaunch::External(vnc_viewer_argv(
                &profile.host,
                &available_vnc_tools(),
            )?)),
            SessionKind::Rdp => Ok(SessionLaunch::External(rdp_client_argv(
                &profile.host,
                &profile.username,
                &available_rdp_tools(),
            )?)),
            SessionKind::Local => {
                let argv = match profile.command.as_deref().map(str::trim) {
                    Some(command) if !command.is_empty() => split_command_line(command)?,
                    _ => local_shell_argv(),
                };
                Ok(SessionLaunch::Terminal {
                    argv,
                    cwd: profile.working_directory.clone(),
                })
            }
        }
    }

    /// Launch a saved session in an external terminal window.
    pub fn network_diagnostic_plan(
        &self,
        draft: &NetworkDiagnosticDraft,
    ) -> Result<NetworkDiagnosticPlan, String> {
        let target = DiagnosticTarget::new(&draft.target).map_err(|error| format!("{error:?}"))?;
        match draft.action {
            NetworkDiagnosticAction::Ping => {
                let count = draft
                    .ping_count
                    .trim()
                    .parse::<u8>()
                    .map_err(|_| "invalid ping count".to_string())?;
                NetworkDiagnosticPlan::ping(target, count).map_err(|error| format!("{error:?}"))
            }
            NetworkDiagnosticAction::DnsLookup => {
                NetworkDiagnosticPlan::dns_lookup(target).map_err(|error| format!("{error:?}"))
            }
            NetworkDiagnosticAction::TraceRoute => {
                NetworkDiagnosticPlan::trace_route(target).map_err(|error| format!("{error:?}"))
            }
            NetworkDiagnosticAction::Whois => {
                NetworkDiagnosticPlan::whois(target).map_err(|error| format!("{error:?}"))
            }
            NetworkDiagnosticAction::TcpPortCheck => {
                let port = draft
                    .port
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| "invalid TCP port".to_string())?;
                NetworkDiagnosticPlan::tcp_port_check(target, port)
                    .map_err(|error| format!("{error:?}"))
            }
        }
    }

    pub fn network_diagnostic_argv(
        &self,
        draft: &NetworkDiagnosticDraft,
    ) -> Result<Vec<String>, String> {
        Ok(self.network_diagnostic_plan(draft)?.argv().to_vec())
    }

    pub fn detail_text(&self) -> String {
        section_detail_text(self.active_section.as_str(), self.session_names().len())
    }
}
