//! Host-key and transfer event processing; credentials.

use super::*;

impl NativeWorkstationApp {
    /// Run a bounded background `ssh-keyscan` for a saved session and
    /// classify the presented keys against known_hosts.
    /// Start a "Test X11 forwarding" run for `name` on a worker thread.
    pub(super) fn test_session_x11(&mut self, name: &str) {
        if !self.x11_tests.running.insert(name.to_string()) {
            return;
        }
        let argv = match self.model.x11_probe_argv(name) {
            Ok(argv) => argv,
            Err(error) => {
                self.x11_tests.running.remove(name);
                self.notices.error(error);
                return;
            }
        };
        self.model.status = format!("Testing X11 forwarding to '{name}'\u{2026}");
        let sender = self.x11_tests.sender.clone();
        let name = name.to_string();
        let ctx = self.repaint_ctx.clone();
        std::thread::spawn(move || {
            let local_display = std::env::var("DISPLAY").ok();
            let verdict = match std::process::Command::new(&argv[0])
                .args(&argv[1..])
                .stdin(std::process::Stdio::null())
                .output()
            {
                Ok(output) => crate::controllers::x11_probe::verdict(
                    local_display.as_deref(),
                    &String::from_utf8_lossy(&output.stdout),
                    &String::from_utf8_lossy(&output.stderr),
                ),
                Err(error) => crate::controllers::x11_probe::X11Verdict::CouldNotConnect(format!(
                    "could not run ssh: {error}"
                )),
            };
            let _ = sender.send((name, verdict));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    /// Report finished X11 tests.
    pub(super) fn service_x11_tests(&mut self) {
        while let Ok((name, verdict)) = self.x11_tests.results.try_recv() {
            self.x11_tests.running.remove(&name);
            let message = verdict.message(&name);
            let severity = if verdict.works() {
                crate::notices::Severity::Info
            } else {
                crate::notices::Severity::Warning
            };
            self.model.status = message.clone();
            self.notices.push(severity, message);
        }
    }

    pub(super) fn check_session_host_key(&mut self, ctx: &eframe::egui::Context, name: &str) {
        let Some((host, port)) = self
            .model
            .session(name)
            .map(|profile| (profile.host.clone(), profile.port))
        else {
            self.notices
                .error(format!("no saved session named '{name}'"));
            return;
        };
        let known_hosts = self.model.known_hosts_contents();
        let check_id = self.host_keys.checks.begin(name);
        let sender = self.host_keys.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let argv = crate::host_keys::keyscan_argv(&host, port);
            let result = std::process::Command::new(&argv[0])
                .args(&argv[1..])
                .output()
                .map_err(|error| format!("could not run ssh-keyscan: {error}"))
                .and_then(|output| {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let report = crate::host_keys::preconnect_report(
                        &stdout,
                        &known_hosts,
                        &host,
                        port,
                    );
                    if report.is_empty() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(format!(
                            "ssh-keyscan returned no keys for {host}:{port} (host down or port closed?) {}",
                            stderr.lines().last().unwrap_or_default()
                        ))
                    } else {
                        Ok(HostKeyCheckOutcome {
                            host: host.clone(),
                            port,
                            report,
                            keys: crate::host_keys::parse_keyscan_keys(&stdout),
                        })
                    }
                });
            let _ = sender.send((check_id, result));
            ctx.request_repaint();
        });
    }

    /// Apply finished background host-key checks.
    pub(super) fn process_hostkey_events(&mut self) {
        while let Ok((check_id, result)) = self.host_keys.events.try_recv() {
            self.host_keys.checks.complete(check_id, result);
        }
    }

    /// Apply progress reported by background transfer threads.
    pub(super) fn process_transfer_events(&mut self, ctx: &eframe::egui::Context) {
        while let Ok(event) = self.transfers.events.try_recv() {
            match event {
                TransferEvent::Preflight {
                    job,
                    session_name,
                    cancel,
                    reply,
                } => {
                    let permitted = self
                        .transfers
                        .browser
                        .permit_job(job, &session_name, &cancel);
                    let _ = reply.send(permitted);
                }
                TransferEvent::Started {
                    job,
                    session_name,
                    operation,
                    cancel,
                    queued,
                } => {
                    // A folder going up shows in the listing from the start:
                    // it may be a while before the upload ends, and the drop
                    // should visibly have landed somewhere.
                    if matches!(
                        operation,
                        FileOperationPlan::Upload {
                            recursive: true,
                            ..
                        }
                    ) {
                        if let Some(browser) = self.sftp.file_browser.as_mut() {
                            note_finished_transfer(browser, &operation);
                        }
                    }
                    let id = if queued {
                        self.model.enqueue_pending_transfer(operation)
                    } else {
                        self.model.begin_queued_transfer(operation)
                    };
                    if !self
                        .transfers
                        .browser
                        .start_job(job, id, session_name, cancel)
                    {
                        self.model.cancel_queued_transfer(id);
                    }
                }
                TransferEvent::Running { job } => {
                    if let Some(id) = self.transfers.browser.transfer_for_job(job) {
                        self.model.start_pending_transfer(id);
                    }
                }
                TransferEvent::Progress { job, bytes, total } => {
                    if let Some(id) = self.transfers.browser.transfer_for_job(job) {
                        self.model.update_queued_transfer_progress(id, bytes, total);
                    }
                }
                TransferEvent::Cancelled { job } => {
                    if let Some((id, edit)) = self.transfers.browser.finish_job(job) {
                        self.model.cancel_queued_transfer(id);
                        if let Some(job) = edit {
                            job.remove_scratch();
                        }
                        self.relist_remote_folder();
                    }
                }
                TransferEvent::Finished {
                    job,
                    session_name,
                    result,
                } => {
                    let Some((id, edit)) = self.transfers.browser.finish_job(job) else {
                        continue;
                    };
                    let succeeded = result.is_ok();
                    // An edit job reports its own outcome: a check that finds
                    // the file gone is a question for the user, not an error.
                    if edit.is_none() {
                        if let Err(error) = &result {
                            self.notices.error(error.clone());
                        }
                    }
                    let plan = self
                        .model
                        .transfer_entries()
                        .iter()
                        .find(|transfer| transfer.id() == id)
                        .map(|transfer| transfer.plan().clone());
                    self.model
                        .finish_queued_transfer(id, &session_name, result.clone());
                    if let Some(job) = edit {
                        self.finish_edit_job(ctx, job, &result);
                    } else if succeeded {
                        // Both sides: a download lands in the local folder, an
                        // upload in the remote one. The refresh that ran when
                        // the transfer *started* came before the file existed,
                        // so a finished download never appeared in the local
                        // pane until it was refreshed by hand.
                        //
                        // A remote browser that lists through the background
                        // worker has nothing to refresh in place (`refresh` on
                        // it does nothing), so it is asked for its own folder
                        // again, the way its Refresh button does it.
                        //
                        // That listing is another round trip, so what the
                        // transfer changed is shown at once in the meantime.
                        match self.sftp.file_browser.as_mut() {
                            Some(browser) if browser.is_direct() => browser.refresh(),
                            Some(browser) => {
                                if let Some(plan) = &plan {
                                    note_finished_transfer(browser, plan);
                                }
                                let here = browser.path().to_path_buf();
                                self.navigate_remote_to(here);
                            }
                            None => {}
                        }
                        if let Some(local) = self.sftp.local_browser.as_mut() {
                            local.refresh();
                        }
                    } else {
                        // A folder upload shows from its start; one that
                        // failed may have left all, part or none of it.
                        self.relist_remote_folder();
                    }
                }
                TransferEvent::Aborted { job } => {
                    if let Some(job) = self.transfers.browser.reject_job(job) {
                        job.remove_scratch();
                    }
                }
                TransferEvent::Rejected { job, error } => {
                    if let Some(job) = self.transfers.browser.reject_job(job) {
                        job.remove_scratch();
                    }
                    self.notices.error(error);
                }
            }
        }
    }

    pub(super) fn store_credential(&mut self) {
        let mut store = KeyringCredentialStore::new();
        match self
            .model
            .store_credential_from_draft(&mut self.connect.credential, &mut store)
        {
            Ok(()) => self.notices.acknowledge_all(),
            Err(error) => self.notices.error(error),
        }
    }

    pub(super) fn delete_credential(&mut self) {
        let mut store = KeyringCredentialStore::new();
        match self
            .model
            .delete_credential_from_draft(&self.connect.credential, &mut store)
        {
            Ok(_) => self.notices.acknowledge_all(),
            Err(error) => self.notices.error(error),
        }
    }
}
