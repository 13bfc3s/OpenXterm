//! Self-update state machine shown in the update window.

use super::*;

/// A message from the update worker thread to the UI.
pub(super) enum UpdateEvent {
    /// A line of git or cargo output, shown verbatim.
    Line(String),
    /// The stage changed.
    Stage(UpdateStage),
}

/// Update pop-over state, plus the channel to whatever worker is running.
///
/// git and cargo both take long enough to freeze the UI, so they run on a
/// thread and report back. The state survives the window being closed, so a
/// build is never abandoned half-done just because the user looked away.
pub(super) struct UpdateState {
    pub(super) kind: crate::updater::InstallKind,
    pub(super) checkout: Option<std::path::PathBuf>,
    /// Cargo's record of a `cargo install --git` install.
    pub(super) cargo: Option<crate::updater::CargoInstall>,
    /// The release installer's record, for an `install.sh` installation.
    pub(super) release: Option<crate::controllers::release_install::ReleaseInstall>,
    pub(super) stage: UpdateStage,
    pub(super) log: Vec<String>,
    pub(super) events: Option<std::sync::mpsc::Receiver<UpdateEvent>>,
    /// The running installer's process group, so Cancel can stop it and
    /// whatever it started (curl, gpg, tar).
    pub(super) installer_group: std::sync::Arc<std::sync::Mutex<Option<i32>>>,
    /// Set by Cancel, so the worker reports a cancellation rather than a
    /// failure.
    pub(super) cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl UpdateState {
    pub(super) fn new(installation: crate::self_update::Installation) -> Self {
        Self {
            kind: installation.kind,
            checkout: installation.checkout,
            cargo: installation.cargo,
            release: installation.release,
            stage: UpdateStage::Idle,
            log: Vec::new(),
            events: None,
            installer_group: Default::default(),
            cancelled: Default::default(),
        }
    }

    /// Run the release installer, `--check` only or for real, on a worker:
    /// its output streams into the log, the phase lines it prints move the
    /// stage, and its exit status decides the outcome
    /// ([`crate::controllers::update_flow`]).
    pub(super) fn start_release_run(&mut self, check: bool) {
        let Some(release) = self.release.clone() else {
            self.stage = UpdateStage::Failed("no release installation found".to_string());
            return;
        };
        let installer = crate::controllers::release_install::installer_path(&release);
        let argv = crate::launchers::release_installer_argv(&installer, &release.prefix, check);
        self.log.clear();
        self.stage = if check {
            UpdateStage::Checking
        } else {
            UpdateStage::Release(crate::updater::ReleasePhase::Fetching)
        };
        self.cancelled
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let group = self.installer_group.clone();
        let cancelled = self.cancelled.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.events = Some(rx);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            // A check says what it found; its command is of no use to the reader.
            if !check {
                let _ = tx.send(UpdateEvent::Line(format!("$ {}", argv.join(" "))));
            }
            let mut command = std::process::Command::new(&argv[0]);
            // Its own group, so Cancel reaches curl and gpg too.
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            let spawned = command
                .args(&argv[1..])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();
            let mut child = match spawned {
                Ok(child) => child,
                Err(error) => {
                    let _ = tx.send(UpdateEvent::Stage(UpdateStage::Failed(format!(
                        "could not run {}: {error}",
                        installer.display()
                    ))));
                    return;
                }
            };
            *group.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(child.id() as i32);
            let output = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let mut readers = Vec::new();
            for stream in [
                child
                    .stdout
                    .take()
                    .map(|out| Box::new(out) as Box<dyn std::io::Read + Send>),
                child
                    .stderr
                    .take()
                    .map(|err| Box::new(err) as Box<dyn std::io::Read + Send>),
            ]
            .into_iter()
            .flatten()
            {
                let tx = tx.clone();
                let output = output.clone();
                readers.push(std::thread::spawn(move || {
                    for line in BufReader::new(stream).lines().map_while(Result::ok) {
                        if !check {
                            if let Some(phase) =
                                crate::controllers::update_flow::installer_phase(&line)
                            {
                                let _ = tx.send(UpdateEvent::Stage(UpdateStage::Release(phase)));
                            }
                        }
                        if let Ok(mut text) = output.lock() {
                            text.push_str(&line);
                            text.push('\n');
                        }
                        let _ = tx.send(UpdateEvent::Line(line));
                    }
                }));
            }
            for reader in readers {
                let _ = reader.join();
            }
            let status = child.wait();
            *group.lock().unwrap_or_else(|poison| poison.into_inner()) = None;
            let text = output.lock().map(|text| text.clone()).unwrap_or_default();
            let code = status.ok().and_then(|status| status.code());
            let stage = if cancelled.load(std::sync::atomic::Ordering::SeqCst) && code != Some(0) {
                UpdateStage::Failed("cancelled; the installation was not changed".to_string())
            } else if check {
                crate::controllers::update_flow::release_check_stage(code, &text)
            } else {
                crate::controllers::update_flow::release_install_stage(code, &text)
            };
            let _ = tx.send(UpdateEvent::Stage(stage));
        });
    }

    /// Stop a running installer while it has not begun replacing files.
    pub(super) fn cancel_release_run(&mut self) {
        if !crate::controllers::update_flow::can_cancel(&self.stage) {
            return;
        }
        let group = *self
            .installer_group
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(group) = group {
            self.cancelled
                .store(true, std::sync::atomic::Ordering::SeqCst);
            #[cfg(unix)]
            // SAFETY: kill(2) on our own child's process group; no memory is
            // involved.
            unsafe {
                libc::kill(-group, libc::SIGTERM);
            }
            // The installer is a shell script, which Windows does not run.
            #[cfg(not(unix))]
            let _ = group;
        }
    }

    /// Drain whatever the worker has sent since the last frame.
    pub(super) fn pump(&mut self) {
        let Some(events) = self.events.as_ref() else {
            return;
        };
        let mut disconnected = false;
        loop {
            match events.try_recv() {
                Ok(UpdateEvent::Line(line)) => {
                    // Bounded so a long build cannot grow the log without limit.
                    if self.log.len() >= 500 {
                        self.log.remove(0);
                    }
                    self.log.push(line);
                }
                Ok(UpdateEvent::Stage(stage)) => self.stage = stage,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            self.events = None;
            // A worker that died without reporting a terminal stage would leave
            // the UI spinning forever.
            if self.stage.is_busy() {
                self.stage = UpdateStage::Failed("the update worker stopped".to_string());
            }
        }
    }

    /// Ask git whether upstream has moved.
    pub(super) fn start_check(&mut self) {
        if self.kind == crate::updater::InstallKind::ReleaseInstall {
            self.start_release_run(true);
            return;
        }
        if self.kind == crate::updater::InstallKind::CargoInstall {
            if let Some(install) = self.cargo.clone() {
                self.start_cargo_check(install);
                return;
            }
        }
        let Some(root) = self.checkout.clone() else {
            self.stage = UpdateStage::Failed("no git checkout found".to_string());
            return;
        };
        self.log.clear();
        self.stage = UpdateStage::Checking;
        let (tx, rx) = std::sync::mpsc::channel();
        self.events = Some(rx);
        std::thread::spawn(move || {
            let send = |event| {
                let _ = tx.send(event);
            };
            let run = |argv: &[&str]| -> Result<String, String> {
                std::process::Command::new(argv[0])
                    .args(&argv[1..])
                    .current_dir(&root)
                    .output()
                    .map_err(|error| format!("{}: {error}", argv[0]))
                    .and_then(|out| {
                        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                        if out.status.success() {
                            Ok(stdout)
                        } else {
                            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
                        }
                    })
            };

            if let Err(error) = run(&["git", "fetch", "--quiet"]) {
                send(UpdateEvent::Stage(UpdateStage::Failed(error)));
                return;
            }
            match run(&["git", "status", "--porcelain"]) {
                Ok(status) if !crate::updater::working_tree_is_clean(&status) => {
                    send(UpdateEvent::Line(status));
                    send(UpdateEvent::Stage(UpdateStage::Failed(
                        "the checkout has uncommitted changes; commit or stash them first"
                            .to_string(),
                    )));
                    return;
                }
                Err(error) => {
                    send(UpdateEvent::Stage(UpdateStage::Failed(error)));
                    return;
                }
                Ok(_) => {}
            }
            match run(&["git", "rev-list", "--count", "HEAD..@{upstream}"]) {
                Ok(output) => match crate::updater::parse_commits_behind(&output) {
                    Some(0) => send(UpdateEvent::Stage(UpdateStage::UpToDate)),
                    Some(behind) => send(UpdateEvent::Stage(UpdateStage::Behind(behind))),
                    None => send(UpdateEvent::Stage(UpdateStage::Failed(format!(
                        "could not read the commit count from git: {}",
                        output.trim()
                    )))),
                },
                Err(error) => send(UpdateEvent::Stage(UpdateStage::Failed(error))),
            }
        });
    }

    /// Ask the repository a `cargo install` came from whether its branch
    /// has moved past the installed commit.
    pub(super) fn start_cargo_check(&mut self, install: crate::updater::CargoInstall) {
        self.log.clear();
        self.stage = UpdateStage::Checking;
        let (tx, rx) = std::sync::mpsc::channel();
        self.events = Some(rx);
        std::thread::spawn(move || {
            let stage = match crate::self_update::latest_commit(&install) {
                Ok(latest) if latest == install.rev => UpdateStage::UpToDate,
                Ok(latest) => UpdateStage::NewerCommit(install.rev.clone(), latest),
                Err(error) => UpdateStage::Failed(error),
            };
            let _ = tx.send(UpdateEvent::Stage(stage));
        });
    }

    /// Install the newest commit over a `cargo install`, streaming cargo's
    /// output.
    pub(super) fn start_cargo_update(&mut self, install: crate::updater::CargoInstall) {
        self.log.clear();
        let total = crate::self_update::expected_crates();
        self.stage = UpdateStage::Building(0, total, String::new());
        let (tx, rx) = std::sync::mpsc::channel();
        self.events = Some(rx);
        std::thread::spawn(move || {
            let mut compiled = 0usize;
            let progress = tx.clone();
            let result = crate::self_update::reinstall(
                &install,
                |line| {
                    let _ = tx.send(UpdateEvent::Line(line.to_string()));
                },
                |name| {
                    compiled += 1;
                    let _ = progress.send(UpdateEvent::Stage(UpdateStage::Building(
                        compiled,
                        total,
                        name.to_string(),
                    )));
                },
            );
            let _ = tx.send(UpdateEvent::Stage(match result {
                Ok(()) => UpdateStage::Ready,
                Err(error) => UpdateStage::Failed(error),
            }));
        });
    }

    /// Fast-forward the checkout and rebuild, streaming cargo's output.
    pub(super) fn start_update(&mut self) {
        if self.kind == crate::updater::InstallKind::ReleaseInstall {
            self.start_release_run(false);
            return;
        }
        if self.kind == crate::updater::InstallKind::CargoInstall {
            if let Some(install) = self.cargo.clone() {
                self.start_cargo_update(install);
                return;
            }
        }
        let Some(root) = self.checkout.clone() else {
            self.stage = UpdateStage::Failed("no git checkout found".to_string());
            return;
        };
        self.log.clear();
        self.stage = UpdateStage::Pulling;
        let (tx, rx) = std::sync::mpsc::channel();
        self.events = Some(rx);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let send = |event| {
                let _ = tx.send(event);
            };

            send(UpdateEvent::Line("$ git pull --ff-only".to_string()));
            let git = git_fast_forward_argv();
            match std::process::Command::new(&git[0])
                .args(&git[1..])
                .current_dir(&root)
                .output()
            {
                Ok(out) => {
                    for stream in [&out.stdout, &out.stderr] {
                        for line in String::from_utf8_lossy(stream).lines() {
                            send(UpdateEvent::Line(line.to_string()));
                        }
                    }
                    if !out.status.success() {
                        send(UpdateEvent::Stage(UpdateStage::Failed(
                            "git pull could not fast-forward; the checkout has diverged"
                                .to_string(),
                        )));
                        return;
                    }
                }
                Err(error) => {
                    send(UpdateEvent::Stage(UpdateStage::Failed(format!(
                        "git: {error}"
                    ))));
                    return;
                }
            }

            // Cargo announces no total when its output is piped, so the
            // lockfile's package count stands in as the denominator.
            let total = std::fs::read_to_string(root.join("Cargo.lock"))
                .map(|text| crate::updater::lockfile_package_count(&text))
                .unwrap_or(0);
            send(UpdateEvent::Line(
                "$ cargo build --release --locked".to_string(),
            ));
            send(UpdateEvent::Stage(UpdateStage::Building(
                0,
                total,
                String::new(),
            )));
            let build = cargo_release_build_argv();
            let spawned = std::process::Command::new(&build[0])
                .args(&build[1..])
                .current_dir(&root)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();
            let mut child = match spawned {
                Ok(child) => child,
                Err(error) => {
                    send(UpdateEvent::Stage(UpdateStage::Failed(format!(
                        "cargo: {error} (is the Rust toolchain installed?)"
                    ))));
                    return;
                }
            };
            // Cargo reports progress on stderr, not stdout.
            if let Some(stderr) = child.stderr.take() {
                let mut compiled = 0usize;
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if let Some(name) = crate::updater::cargo_compiling_crate(&line) {
                        compiled += 1;
                        send(UpdateEvent::Stage(UpdateStage::Building(
                            compiled,
                            total,
                            name.to_string(),
                        )));
                    }
                    send(UpdateEvent::Line(line));
                }
            }
            match child.wait() {
                Ok(status) if status.success() => send(UpdateEvent::Stage(UpdateStage::Ready)),
                Ok(_) => send(UpdateEvent::Stage(UpdateStage::Failed(
                    "cargo build failed; see the output below".to_string(),
                ))),
                Err(error) => send(UpdateEvent::Stage(UpdateStage::Failed(format!(
                    "cargo: {error}"
                )))),
            }
        });
    }
}

// The updater is a shell script.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::updater::InstallKind;

    fn finished(installation: crate::self_update::Installation, check: bool) -> UpdateState {
        let mut state = UpdateState::new(installation);
        if check {
            state.start_check();
        } else {
            state.start_update();
        }
        for _ in 0..500 {
            state.pump();
            if !state.stage.is_busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        state
    }

    fn commands(state: &UpdateState) -> Vec<&String> {
        state.log.iter().filter(|l| l.starts_with("$ ")).collect()
    }

    #[test]
    fn a_check_shows_what_it_found_and_not_the_command_it_ran() {
        let root = std::env::temp_dir().join(format!("ox-update-{}", std::process::id()));
        let share = root.join("share/openxterm");
        std::fs::create_dir_all(&share).unwrap();
        std::fs::write(
            share.join("install.sh"),
            "case \"$*\" in *--check*) echo 'OpenXterm 9.9.9 is up to date';; *) exit 1;; esac\n",
        )
        .unwrap();
        let release = || crate::self_update::Installation {
            kind: InstallKind::ReleaseInstall,
            checkout: None,
            cargo: None,
            release: Some(crate::controllers::release_install::ReleaseInstall {
                prefix: root.clone(),
                version: "9.9.9".to_string(),
                verified: String::new(),
            }),
        };
        let checked = finished(release(), true);
        assert_eq!(checked.stage, UpdateStage::UpToDate);
        assert_eq!(checked.log, ["OpenXterm 9.9.9 is up to date"]);
        // An update that fails is easier to look into with its command.
        assert_eq!(commands(&finished(release(), false)).len(), 1);

        // Neither folder is a repository, so both checks end without one.
        let cargo = finished(
            crate::self_update::Installation {
                kind: InstallKind::CargoInstall,
                checkout: None,
                cargo: Some(crate::updater::CargoInstall {
                    root: root.clone(),
                    git_url: root.join("none").display().to_string(),
                    branch: None,
                    rev: "0".repeat(40),
                }),
                release: None,
            },
            true,
        );
        let checkout = finished(
            crate::self_update::Installation {
                kind: InstallKind::SourceCheckout,
                checkout: Some(root.clone()),
                cargo: None,
                release: None,
            },
            true,
        );
        std::fs::remove_dir_all(&root).unwrap();
        for state in [cargo, checkout] {
            assert!(matches!(state.stage, UpdateStage::Failed(_)));
            assert!(commands(&state).is_empty(), "{:?}", state.log);
        }
    }
}
