//! Servicing tunnels and cwd probes.

use super::*;

impl NativeWorkstationApp {
    /// Whether a recorded host-key check forbids connecting to `name`.
    ///
    /// `Some(message)` when the last completed scan for this session found a
    /// key that contradicts a stored one. The engine in `host_keys` had no
    /// production call site at all before this: the scan behind "Check key"
    /// classified and displayed, and `Connect` never consulted the verdict, so
    /// the only thing standing between the user and a changed key was ssh's own
    /// output scrolling past in a pane.
    ///
    /// A session with no completed scan is not refused. See
    /// [`crate::host_keys::preconnect_decision`] for why `Unknown` cannot be
    /// treated as a reason to block — OpenSSH remains the authority for
    /// first contact, which it handles correctly and which it can do for
    /// hashed known_hosts entries that this side cannot read.
    pub(super) fn host_key_refusal(&self, name: &str) -> Option<String> {
        let outcome = self.host_keys.checks.result(name)?.ok()?;
        let decision = crate::host_keys::preconnect_decision(&outcome.report);
        if decision.allows_connection() {
            return None;
        }
        let warnings = crate::host_keys::blocking_warnings(&outcome.report);
        Some(format!(
            "refusing to connect to '{name}': {}",
            if warnings.is_empty() {
                "its host key could not be trusted".to_string()
            } else {
                warnings.join(" ")
            }
        ))
    }

    /// Reap exited tunnels, start the ones that are due, and schedule the
    /// next look. Runs every frame; costs nothing while no tunnel is wanted.
    pub(super) fn service_tunnels(&mut self, ctx: &eframe::egui::Context) {
        if !self.tunnels.supervisor.any_active() {
            return;
        }
        let now = std::time::Instant::now();
        // A tunnel goes with its session: renamed, deleted or emptied of
        // forwards, it has no row left to show or stop it from.
        let owners: Vec<String> = self
            .model
            .sessions_with_port_forwards()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for (name, running) in self.tunnels.supervisor.forget_ownerless(&owners) {
            if let Some(process) = self.tunnels.processes.remove(&name) {
                process.kill();
            }
            if running {
                self.notices.info(format!(
                    "Stopped the tunnel for '{name}': the session was removed or renamed, \
                     or has no port forwards now"
                ));
            }
        }
        let exited: Vec<String> = self
            .tunnels
            .processes
            .iter_mut()
            .filter_map(|(name, process)| {
                (!matches!(process.child.try_wait(), Ok(None))).then(|| name.clone())
            })
            .collect();
        for name in exited {
            if let Some(process) = self.tunnels.processes.remove(&name) {
                let error = process.last_error();
                process.kill();
                self.tunnels.supervisor.exited(&name, error, now);
            }
        }
        for name in self.tunnels.supervisor.due_spawns(now) {
            if let Some(refusal) = self.host_key_refusal(&name) {
                self.tunnels.supervisor.exited(&name, Some(refusal), now);
                continue;
            }
            let spawned = self.model.tunnel_argv(&name).and_then(|argv| {
                TunnelProcess::spawn(&argv, &self.model.session_env(&name))
                    .map_err(|error| format!("could not start ssh: {error}"))
            });
            match spawned {
                Ok(process) => {
                    self.tunnels.processes.insert(name.clone(), process);
                    self.tunnels.supervisor.spawned(&name, now);
                }
                Err(error) => self.tunnels.supervisor.exited(&name, Some(error), now),
            }
        }
        // A tunnel's exit wakes nothing, so look again within a second; sooner
        // when a retry is due.
        let mut wait = std::time::Duration::from_secs(1);
        if let Some(deadline) = self.tunnels.supervisor.next_deadline() {
            wait = wait.min(deadline.saturating_duration_since(now));
        }
        ctx.request_repaint_after(wait);
    }

    /// Collect finished directory probes and start a due one.
    ///
    /// A probe answers where a session shell is; the answer goes through
    /// [`Self::apply_reported_cwds`] exactly as an OSC 7 report would, so
    /// every rule about which browser may move, and when, applies unchanged.
    pub(super) fn service_cwd_probes(&mut self, ctx: &eframe::egui::Context) {
        while let Ok((id, output)) = self.cwd.probe_results.try_recv() {
            self.cwd.probes.finished();
            let marker = self.cwd.markers.get(&id).map(String::as_str);
            let found = output
                .and_then(|output| crate::controllers::remote_cwd::pick_probe_cwd(&output, marker));
            if let Some(path) = found {
                let origin = self.terminals.origin(id).cloned();
                self.apply_reported_cwds(&[(origin, path)]);
            }
        }
        let now = std::time::Instant::now();
        let Some(id) = self.cwd.probes.take_due(now) else {
            if let Some(deadline) = self.cwd.probes.next_deadline() {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
            return;
        };
        // Only for the session whose files are on screen: that is the only
        // browser a directory could move.
        let session = match self.terminals.origin(id) {
            Some(crate::workspace_state::TabOrigin::Session { name })
                if self.transfers.browser.browser_session() == Some(name.as_str()) =>
            {
                name.clone()
            }
            _ => {
                self.cwd.probes.finished();
                return;
            }
        };
        let argv = match self.model.cwd_probe_argv(&session) {
            Ok(Some(argv)) => argv,
            _ => {
                self.cwd.probes.finished();
                return;
            }
        };
        let envs = self.model.session_env(&session);
        let sender = self.cwd.probe_sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let output = run_with_timeout(&argv, &envs, std::time::Duration::from_secs(5));
            let _ = sender.send((id, output));
            ctx.request_repaint();
        });
    }

    pub(super) fn start_tunnel(&mut self, name: &str) {
        self.tunnels.supervisor.start(name);
    }

    pub(super) fn stop_tunnel(&mut self, name: &str) {
        self.tunnels.supervisor.stop(name);
        if let Some(process) = self.tunnels.processes.remove(name) {
            process.kill();
        }
    }
}
