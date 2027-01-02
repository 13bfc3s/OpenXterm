//! Update checks and the update window.

use super::*;

impl NativeWorkstationApp {
    /// Run the opt-in upstream check once per launch, off the UI thread, and
    /// remember the result for the status bar.
    ///
    /// Deliberately not a dialog: a modal on every start would be the kind of
    /// nagging that gets update checks switched off. It surfaces as one
    /// dismissible chip in the status bar instead.
    pub(super) fn poll_launch_update_check(&mut self) {
        if !self.updates.launch_check_started {
            self.updates.launch_check_started = true;
            if self.prefs.check_updates_on_launch {
                let installation = crate::self_update::detect();
                // Nothing to check for an installation that cannot update
                // itself, so no network call is made for one.
                if crate::controllers::update_flow::updates_in_window(installation.kind) {
                    let mut state = UpdateState::new(installation);
                    state.start_check();
                    self.updates.launch_check = Some(state);
                }
            }
        }
        let Some(state) = self.updates.launch_check.as_mut() else {
            return;
        };
        state.pump();
        match &state.stage {
            UpdateStage::Behind(behind) => {
                self.updates.update_available = Some(*behind);
                self.updates.launch_check = None;
            }
            // A cargo install knows a newer commit exists, not how many; a
            // release installation knows which release, shown in the window.
            UpdateStage::NewerCommit(..) | UpdateStage::ReleaseAvailable(_) => {
                self.updates.update_available = Some(0);
                self.updates.launch_check = None;
            }
            // Up to date, or the check failed. A failed background check stays
            // silent: the user did not ask for it right now, and an error chip
            // for something they did not initiate is just noise. Help > Check
            // for updates reports the failure properly.
            UpdateStage::UpToDate | UpdateStage::Failed(_) => self.updates.launch_check = None,
            _ => {}
        }
    }

    /// Open the update pop-over and start an upstream check.
    pub(super) fn open_update_window(&mut self) {
        let mut state = UpdateState::new(crate::self_update::detect());
        if crate::controllers::update_flow::updates_in_window(state.kind) {
            state.start_check();
        }
        self.updates.manual = Some(state);
    }

    /// The update pop-over: what this installation can do, how far behind it
    /// is, a progress bar while it works, and the git/cargo output verbatim.
    pub(super) fn show_update_window(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, RichText, ScrollArea, Window};

        if self.updates.manual.is_none() {
            return;
        }
        // What an update would disturb, and what a restart would end. Read
        // only while this window is open.
        let activity = self.quit_activity();
        let blockers = crate::controllers::update_flow::update_blockers(activity);
        let consequences = crate::controllers::update_flow::restart_consequences(activity);
        let Some(state) = self.updates.manual.as_mut() else {
            return;
        };
        state.pump();
        let mut open = true;
        let mut start_update = false;
        let mut restart = false;
        let mut cancel = false;

        Window::new("Check for updates")
            .collapsible(false)
            .resizable(true)
            .movable(true)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .default_width(560.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Installed: OpenXterm {}",
                    env!("CARGO_PKG_VERSION")
                ));
                ui.label(RichText::new(state.kind.advice()).weak());
                ui.separator();
                ui.label(RichText::new(state.stage.label()).strong());
                if let Some(fraction) = state.stage.progress() {
                    ui.add(eframe::egui::ProgressBar::new(fraction).show_percentage());
                }
                if state.stage.is_busy() {
                    // Keep repainting so the bar advances while the worker runs.
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                }
                let release = state.kind == crate::updater::InstallKind::ReleaseInstall;
                let found = matches!(
                    state.stage,
                    UpdateStage::Behind(_)
                        | UpdateStage::NewerCommit(..)
                        | UpdateStage::ReleaseAvailable(_)
                );
                // Said before the buttons, so a disabled one is explained.
                if !blockers.is_empty() && (found || state.stage == UpdateStage::Ready) {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{} Not now:", egui_phosphor::regular::WARNING))
                            .strong(),
                    );
                    for blocker in &blockers {
                        ui.label(format!("\u{2022} {blocker}"));
                    }
                } else if state.stage == UpdateStage::Ready && !consequences.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Restarting will end these, as quitting does:").weak());
                    for consequence in &consequences {
                        ui.label(RichText::new(format!("\u{2022} {consequence}")).weak());
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let update_label = match &state.stage {
                        UpdateStage::ReleaseAvailable(tag) => format!("Install {tag}"),
                        _ if release => "Install update".to_string(),
                        _ => "Update and rebuild".to_string(),
                    };
                    if ui
                        .add_enabled(
                            found && blockers.is_empty(),
                            eframe::egui::Button::new(update_label),
                        )
                        .on_disabled_hover_text(if blockers.is_empty() {
                            "Available once a check finds something newer"
                        } else {
                            "Finish the transfers and edits listed above first"
                        })
                        .clicked()
                    {
                        start_update = true;
                    }
                    if crate::controllers::update_flow::can_cancel(&state.stage)
                        && ui
                            .button("Cancel")
                            .on_hover_text(
                                "Stop before anything is replaced; the installation stays as it is",
                            )
                            .clicked()
                    {
                        cancel = true;
                    }
                    if ui
                        .add_enabled(
                            state.stage == UpdateStage::Ready && blockers.is_empty(),
                            eframe::egui::Button::new("Restart now"),
                        )
                        .on_disabled_hover_text(if state.stage == UpdateStage::Ready {
                            "Finish the transfers and edits listed above first"
                        } else {
                            "Available once the update is installed"
                        })
                        .clicked()
                    {
                        restart = true;
                    }
                    if ui
                        .add_enabled(
                            !state.stage.is_busy()
                                && crate::controllers::update_flow::updates_in_window(state.kind),
                            eframe::egui::Button::new("Check again"),
                        )
                        .clicked()
                    {
                        state.start_check();
                    }
                });
                if !state.log.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Output").weak());
                    ScrollArea::vertical()
                        .max_height(200.0)
                        .stick_to_bottom(true)
                        .id_salt("update-log")
                        .show(ui, |ui| {
                            for line in &state.log {
                                ui.label(RichText::new(line).monospace().size(11.0));
                            }
                        });
                }
            });

        if ctx.input(|input| input.key_pressed(eframe::egui::Key::Escape)) {
            open = false;
        }
        if start_update {
            state.start_update();
        }
        if cancel {
            state.cancel_release_run();
        }
        // A build keeps running if the window is closed; reopening reattaches
        // to it rather than starting a second one.
        // Capture what a restart needs before the state can be cleared below.
        let restart_binary = restart
            .then(|| match (&state.cargo, &state.release) {
                (_, Some(release)) if state.kind == crate::updater::InstallKind::ReleaseInstall => {
                    Some(release.prefix.join("bin").join("openxterm"))
                }
                (Some(install), _) if state.kind == crate::updater::InstallKind::CargoInstall => {
                    Some(crate::self_update::installed_binary(install))
                }
                _ => state
                    .checkout
                    .as_ref()
                    .map(|root| root.join("target").join("release").join("openxterm")),
            })
            .flatten();
        if !open && !state.stage.is_busy() {
            self.updates.manual = None;
        }
        // Restart last: it borrows `self` again, and on success never returns.
        if let Some(binary) = restart_binary {
            self.restart_into_new_build(&binary);
        }
    }

    /// What leaving this process has to do, whether it exits or restarts
    /// into a new build ([`Self::restart_into_new_build`]).
    pub(super) fn release_for_exit(&mut self) {
        // Tunnels are this window's: they do not outlive it.
        for (_, process) in self.tunnels.processes.drain() {
            process.kill();
        }
        // Shared connections do not outlive the window either: an idle one
        // closes now rather than after ControlPersist, so nothing logged in
        // is left behind.
        stop_control_masters(self.model.master_stop_commands());
        // And any other master this instance started: one for a session that
        // was renamed or deleted while it ran is no longer in that list.
        if let Some(dir) = self.model.instance_socket_dir() {
            stop_control_masters(socket_exit_commands(&dir));
            let _ = std::fs::remove_dir_all(dir);
        }
        // The layout is already written as it changes, so this is not the only
        // chance to record it — it is the one that catches a change made inside
        // the last autosave interval. A clean exit loses nothing; an unclean
        // one now loses at most a couple of seconds of arrangement instead of
        // the whole workspace.
        let layout = self.workspace_snapshot();
        if self.may_save_layout(&layout) {
            let _ = layout.save();
        }
        if self.persistence.prefs_save_deadline.is_some() {
            let _ = self.prefs.save();
            self.persistence.prefs_save_deadline = None;
        }
    }

    /// Replace this process with the freshly built binary.
    ///
    /// exec runs no destructors, so everything quitting would end is ended
    /// here first, the same way: the workspace and settings saved, tunnels and
    /// shared connections closed, terminals' processes stopped, local copies
    /// of remote files removed. The new process restores the workspace as a
    /// fresh start does.
    pub(super) fn restart_into_new_build(&mut self, binary: &std::path::Path) {
        if !binary.is_file() {
            self.notices
                .error(format!("built binary not found at {}", binary.display()));
            return;
        }
        // Prove the new binary starts before giving anything up.
        match std::process::Command::new(binary)
            .arg("--version")
            .stdin(std::process::Stdio::null())
            .output()
        {
            Ok(output) if output.status.success() => {}
            _ => {
                self.notices.error(format!(
                    "{} does not run; not restarting into it",
                    binary.display()
                ));
                return;
            }
        }
        self.release_for_exit();
        self.terminals.entries.clear();
        self.remote_edit.staging = None;
        // exec replaces this process, so there is never a moment with two
        // copies running and no window flicker between them.
        let mut command = std::process::Command::new(binary);
        #[cfg(unix)]
        let error = std::os::unix::process::CommandExt::exec(&mut command);
        #[cfg(not(unix))]
        let error = match command.spawn() {
            Ok(_) => std::process::exit(0),
            Err(error) => error,
        };
        self.notices
            .error(format!("could not restart {}: {error}", binary.display()));
    }
}
