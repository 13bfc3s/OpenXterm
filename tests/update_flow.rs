use openxterm::controllers::quit_guard::QuitActivity;
use openxterm::controllers::update_flow::{
    can_cancel, installer_phase, release_check_stage, release_install_stage, restart_consequences,
    update_blockers, updates_in_window,
};
use openxterm::updater::{InstallKind, ReleasePhase, UpdateStage};

#[test]
fn only_installations_with_an_updater_update_in_the_window() {
    assert!(updates_in_window(InstallKind::SourceCheckout));
    assert!(updates_in_window(InstallKind::CargoInstall));
    assert!(updates_in_window(InstallKind::ReleaseInstall));
    // The package manager's file, and a loose binary with nothing to update it.
    assert!(!updates_in_window(InstallKind::SystemPackage));
    assert!(!updates_in_window(InstallKind::Standalone));
}

#[test]
fn a_check_reads_the_installers_exit_status_and_names_the_release() {
    assert_eq!(
        release_check_stage(
            Some(0),
            "OpenXterm 0.2.0 is up to date (latest release: v0.2.0).\n"
        ),
        UpdateStage::UpToDate
    );
    assert_eq!(
        release_check_stage(
            Some(10),
            "OpenXterm 0.1.0 is installed; v0.2.0 is available. Run this installer again (or `openxterm --update`) to install it.\n"
        ),
        UpdateStage::ReleaseAvailable("v0.2.0".to_string())
    );
    assert_eq!(
        release_check_stage(
            Some(10),
            "OpenXterm 0.2.0-rc.1 is installed; v0.2.0-rc.2 is available.\n"
        ),
        UpdateStage::ReleaseAvailable("v0.2.0-rc.2".to_string())
    );
    // 10 without a release named is not trusted as "available".
    assert!(matches!(
        release_check_stage(Some(10), "something\n"),
        UpdateStage::Failed(_)
    ));
}

#[test]
fn a_failure_shows_the_installers_own_explanation() {
    let output = "Fetching OpenXterm v0.2.0...\nopenxterm install: could not reach https://github.com/13bfc3s/OpenXterm/releases\n";
    assert_eq!(
        release_check_stage(Some(1), output),
        UpdateStage::Failed(
            "could not reach https://github.com/13bfc3s/OpenXterm/releases".to_string()
        )
    );
    assert_eq!(
        release_check_stage(Some(2), ""),
        UpdateStage::Failed("the installer exited with status 2".to_string())
    );
    assert_eq!(
        release_install_stage(None, ""),
        UpdateStage::Failed("the installer was stopped".to_string())
    );
}

#[test]
fn success_is_claimed_only_on_status_zero_and_a_reported_update() {
    let updated = "Fetching OpenXterm v0.2.0...\nVerifying OpenXterm v0.2.0...\nInstalling OpenXterm 0.2.0 into /home/me/.local/bin...\nUpdated OpenXterm 0.1.0 to 0.2.0 in /home/me/.local/bin.\nIntegrity: checksum and signature (key 019C…) verified.\n";
    assert_eq!(release_install_stage(Some(0), updated), UpdateStage::Ready);
    // The same text with a failing status is a failure: never "installed".
    assert!(matches!(
        release_install_stage(Some(1), updated),
        UpdateStage::Failed(_)
    ));
    assert!(matches!(
        release_install_stage(None, updated),
        UpdateStage::Failed(_)
    ));
    assert_eq!(
        release_install_stage(
            Some(0),
            "OpenXterm 0.2.0 is already installed under /home/me/.local.\n"
        ),
        UpdateStage::UpToDate
    );
    assert!(matches!(
        release_install_stage(Some(0), ""),
        UpdateStage::Failed(_)
    ));
    let rolled_back = "Installing OpenXterm 0.2.0 into /x/bin...\nopenxterm install: the new binary would not run in place; the previous one is restored\n";
    assert_eq!(
        release_install_stage(Some(1), rolled_back),
        UpdateStage::Failed(
            "the new binary would not run in place; the previous one is restored".to_string()
        )
    );
}

#[test]
fn cancel_is_offered_only_until_files_start_being_replaced() {
    assert_eq!(
        installer_phase("Fetching OpenXterm v0.2.0..."),
        Some(ReleasePhase::Fetching)
    );
    assert_eq!(
        installer_phase("Verifying OpenXterm v0.2.0..."),
        Some(ReleasePhase::Verifying)
    );
    assert_eq!(
        installer_phase("Installing OpenXterm 0.2.0 into /x/bin..."),
        Some(ReleasePhase::Installing)
    );
    assert_eq!(installer_phase("Integrity: checksum verified."), None);

    assert!(can_cancel(&UpdateStage::Release(ReleasePhase::Fetching)));
    assert!(can_cancel(&UpdateStage::Release(ReleasePhase::Verifying)));
    assert!(!can_cancel(&UpdateStage::Release(ReleasePhase::Installing)));
    assert!(!can_cancel(&UpdateStage::Ready));
    assert!(!can_cancel(&UpdateStage::Building(1, 2, String::new())));

    for phase in [
        ReleasePhase::Fetching,
        ReleasePhase::Verifying,
        ReleasePhase::Installing,
    ] {
        let stage = UpdateStage::Release(phase);
        assert!(stage.is_busy(), "{stage:?}");
        assert!(
            stage.progress().is_some_and(|p| p > 0.0 && p < 1.0),
            "{stage:?}"
        );
        assert!(!stage.label().is_empty());
    }
    assert_eq!(
        UpdateStage::ReleaseAvailable("v0.2.0".into()).label(),
        "OpenXterm v0.2.0 is available."
    );
}

#[test]
fn transfers_and_unsent_edits_block_an_update_and_say_so() {
    assert!(update_blockers(QuitActivity::default()).is_empty());
    // Sessions and tunnels do not block installing; only restarting ends them.
    let connected = QuitActivity {
        connections: 2,
        tunnels: 1,
        ..QuitActivity::default()
    };
    assert!(update_blockers(connected).is_empty());
    let consequences = restart_consequences(connected);
    assert!(
        consequences
            .iter()
            .any(|line| line.contains("2 remote sessions")),
        "{consequences:?}"
    );
    assert!(
        consequences.iter().any(|line| line.contains("tunnel")),
        "{consequences:?}"
    );
    assert!(restart_consequences(QuitActivity::default()).is_empty());

    let busy = QuitActivity {
        transfers: 1,
        unsaved_edits: 3,
        ..QuitActivity::default()
    };
    let blockers = update_blockers(busy);
    assert_eq!(blockers.len(), 2, "{blockers:?}");
    assert!(
        blockers[0].starts_with("1 file transfer is still running"),
        "{blockers:?}"
    );
    assert!(
        blockers[1].starts_with("3 edited remote files are not uploaded"),
        "{blockers:?}"
    );
}
