//! Updating from the window: which installations can, what a run of the
//! release installer ended in, and what has to stop an update or a restart.
//!
//! The release installer (`packaging/install.sh`) does the work and decides
//! nothing here; this reads its exit status and the lines it prints. Its exit
//! codes: 0 done or current, 1 failed with the installation left as it was,
//! 2 bad usage or unsupported machine, 10 an update exists (`--check`).

use crate::controllers::quit_guard::{quit_prompt, QuitActivity};
use crate::updater::{InstallKind, ReleasePhase, UpdateStage};

/// Whether Help › Check for updates can both check and update this
/// installation. A package manager's binary is the package manager's, and a
/// loose binary has nothing to update it with: those only get advice.
pub const fn updates_in_window(kind: InstallKind) -> bool {
    matches!(
        kind,
        InstallKind::SourceCheckout | InstallKind::CargoInstall | InstallKind::ReleaseInstall
    )
}

/// The stage a finished `install.sh --check` leaves. `code` is `None` when it
/// was killed by a signal.
pub fn release_check_stage(code: Option<i32>, output: &str) -> UpdateStage {
    match code {
        Some(0) => UpdateStage::UpToDate,
        Some(10) => match available_tag(output) {
            Some(tag) => UpdateStage::ReleaseAvailable(tag),
            None => UpdateStage::Failed(
                "the installer reported an update but not which release".to_string(),
            ),
        },
        _ => UpdateStage::Failed(installer_error(code, output)),
    }
}

/// The stage a finished `install.sh` run (no `--check`) leaves. Success is
/// only ever read from exit status 0 *and* the installer saying it replaced
/// the binary; anything else is not reported as installed.
pub fn release_install_stage(code: Option<i32>, output: &str) -> UpdateStage {
    match code {
        Some(0)
            if output
                .lines()
                .any(|line| line.starts_with("Updated OpenXterm ")) =>
        {
            UpdateStage::Ready
        }
        Some(0) if output.contains("is already installed") => UpdateStage::UpToDate,
        Some(0) => UpdateStage::Failed(
            "the installer finished without saying it installed anything".to_string(),
        ),
        _ => UpdateStage::Failed(installer_error(code, output)),
    }
}

/// The phase a line of installer output announces, if it announces one.
pub fn installer_phase(line: &str) -> Option<ReleasePhase> {
    if line.starts_with("Fetching OpenXterm ") {
        Some(ReleasePhase::Fetching)
    } else if line.starts_with("Verifying OpenXterm ") {
        Some(ReleasePhase::Verifying)
    } else if line.starts_with("Installing OpenXterm ") {
        Some(ReleasePhase::Installing)
    } else {
        None
    }
}

/// Whether a running installer may still be cancelled with nothing changed:
/// until it starts replacing files.
pub fn can_cancel(stage: &UpdateStage) -> bool {
    matches!(
        stage,
        UpdateStage::Release(ReleasePhase::Fetching | ReleasePhase::Verifying)
    )
}

/// What stops an update from starting, one line each; empty when nothing
/// does. Work an update would disturb: a transfer writes files the restart
/// would cut off, and an unsent edit's local copy is removed on restart.
/// Open sessions and tunnels do not block installing, only restarting
/// ([`restart_consequences`]).
pub fn update_blockers(activity: QuitActivity) -> Vec<String> {
    let mut blockers = Vec::new();
    if activity.transfers > 0 {
        blockers.push(format!(
            "{} still running; wait for {} to finish or cancel {}",
            count(activity.transfers, "file transfer is", "file transfers are"),
            them(activity.transfers),
            them(activity.transfers)
        ));
    }
    if activity.unsaved_edits > 0 {
        blockers.push(format!(
            "{} not uploaded; upload or discard {} first",
            count(
                activity.unsaved_edits,
                "edited remote file is",
                "edited remote files are"
            ),
            them(activity.unsaved_edits)
        ));
    }
    blockers
}

/// What restarting into the new version would end, as quitting would: the
/// same lines the quit confirmation shows. Empty when nothing would.
pub fn restart_consequences(activity: QuitActivity) -> Vec<String> {
    quit_prompt(activity, true)
        .map(|prompt| prompt.consequences)
        .unwrap_or_default()
}

/// The release tag in `… v0.2.0 is available.`.
fn available_tag(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let before = line.split(" is available").next()?;
        if before.len() == line.len() {
            return None;
        }
        let tag = before.rsplit(' ').next()?;
        let valid = tag.starts_with('v')
            && tag.len() > 1
            && tag[1..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        valid.then(|| tag.to_string())
    })
}

/// The installer's own explanation (its last `openxterm install:` line), or
/// what is known without one.
fn installer_error(code: Option<i32>, output: &str) -> String {
    let said = output
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("openxterm install: "))
        .map(str::trim)
        .filter(|text| !text.is_empty());
    match (said, code) {
        (Some(text), _) => text.to_string(),
        (None, Some(code)) => format!("the installer exited with status {code}"),
        (None, None) => "the installer was stopped".to_string(),
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn them(n: usize) -> &'static str {
    if n == 1 {
        "it"
    } else {
        "them"
    }
}
