use openxterm::controllers::file_transfer::{
    contextual_remote_session, remote_file_drop_session, FileBrowserProvenance,
    FileTransferController,
};
use openxterm::workspace_state::TabOrigin;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[test]
fn local_browser_provenance_never_grants_remote_session_authority() {
    assert_eq!(
        remote_file_drop_session(Some("prod"), Some(FileBrowserProvenance::Local)),
        None
    );
    assert_eq!(
        contextual_remote_session(None, true, Some("prod"), Some(FileBrowserProvenance::Local),),
        None
    );
}

#[test]
fn active_remote_origin_owns_context_independently_of_workspace_browser() {
    let origin = TabOrigin::Session {
        name: "prod".to_string(),
    };
    assert_eq!(
        contextual_remote_session(
            Some(&origin),
            false,
            Some("other"),
            Some(FileBrowserProvenance::Remote),
        ),
        Some("prod")
    );
}

#[test]
fn transfer_jobs_keep_session_cancel_and_remote_edit_authority_together() {
    let mut controller = FileTransferController::<u64, String>::default();
    let cancel = Arc::new(AtomicBool::new(false));

    controller.authorize_job(7, "prod", cancel.clone());
    assert!(controller.start_job(7, 42, "prod", cancel.clone()));
    controller.stage_remote_edit(7, "draft".to_string());

    assert_eq!(controller.transfer_for_job(7), Some(42));
    assert_eq!(controller.session_for_transfer(42), Some("prod"));
    assert!(Arc::ptr_eq(
        controller.cancel_for_transfer(42).unwrap(),
        &cancel
    ));
    assert_eq!(
        controller.finish_job(7),
        Some((42, Some("draft".to_string())))
    );
    assert!(controller.cancel_for_transfer(42).is_none());
}

#[test]
fn browser_context_is_invalidated_only_for_its_owner() {
    let mut controller = FileTransferController::<u64, ()>::default();
    controller.bind_remote_browser("prod");

    assert!(!controller.invalidate_browser_for("other"));
    assert_eq!(controller.browser_session(), Some("prod"));
    assert!(controller.invalidate_browser_for("prod"));
    assert_eq!(controller.browser_session(), None);
    assert_eq!(controller.browser_provenance(), None);
}

#[test]
fn session_mutation_revokes_pending_and_retry_transfer_authority() {
    let mut controller = FileTransferController::<u64, String>::default();
    let pending_cancel = Arc::new(AtomicBool::new(false));
    controller.authorize_job(7, "prod", pending_cancel.clone());
    assert!(controller.permit_job(7, "prod", &pending_cancel));
    controller.stage_remote_edit(7, "draft".to_string());

    controller.invalidate_session("prod");

    assert!(pending_cancel.load(Ordering::Acquire));
    assert!(!controller.permit_job(7, "prod", &pending_cancel));
    assert!(!controller.start_job(7, 42, "prod", pending_cancel));
    assert!(controller.take_staged_edit(7).is_none());

    let retry_cancel = Arc::new(AtomicBool::new(false));
    controller.authorize_job(8, "prod", retry_cancel.clone());
    assert!(controller.start_job(8, 43, "prod", retry_cancel));
    assert_eq!(controller.finish_job(8), Some((43, None)));
    controller.invalidate_session("prod");
    assert!(controller.session_for_transfer(43).is_none());

    let cancel = Arc::new(AtomicBool::new(false));
    controller.authorize_job(9, "prod", cancel.clone());
    assert!(controller.start_job(9, 44, "prod", cancel.clone()));
    controller.invalidate_session("prod");
    assert!(cancel.load(Ordering::Acquire));
    assert!(controller.session_for_transfer(44).is_none());
}

#[test]
fn a_folder_upload_adds_up_finished_files_and_the_one_in_flight() {
    use openxterm::controllers::file_transfer::TreeProgress;
    use std::path::Path;

    let mut progress = TreeProgress::default();
    assert_eq!(progress.observe(None), 0);
    assert_eq!(progress.observe(Some((Path::new("/d/a"), 40, 100))), 40);
    assert_eq!(progress.observe(Some((Path::new("/d/a"), 100, 100))), 100);
    // On to the next file: the first is done whatever was last seen of it.
    assert_eq!(progress.observe(Some((Path::new("/d/b"), 10, 50))), 110);
    // Between files nothing is open; the last one counts as sent.
    assert_eq!(progress.observe(None), 150);
    assert_eq!(progress.observe(None), 150);
    // Read-ahead past a file's end never counts more than the file.
    assert_eq!(progress.observe(Some((Path::new("/d/c"), 900, 20))), 170);
}

#[test]
fn the_remote_pane_pauses_once_its_session_has_ended() {
    use openxterm::controllers::file_transfer::{remote_pane_mode, RemotePaneMode};

    // Running: browse.
    assert_eq!(
        remote_pane_mode(false, false, false),
        RemotePaneMode::Browse
    );
    // Ended with nothing else connected: pause.
    assert_eq!(remote_pane_mode(true, false, false), RemotePaneMode::Ended);
    // Ended, but another tab on the same session is still connected.
    assert_eq!(remote_pane_mode(true, true, false), RemotePaneMode::Browse);
    // Ended, and the user asked to keep browsing.
    assert_eq!(remote_pane_mode(true, false, true), RemotePaneMode::Browse);
}

#[test]
fn transfer_errors_are_summarised_by_cause() {
    use openxterm::controllers::file_transfer::transfer_error_summary;
    assert_eq!(
        transfer_error_summary(
            "sftp exited with exit status: 1: remote open \"/srv/secret\": Permission denied"
        ),
        "Permission denied"
    );
    assert_eq!(
        transfer_error_summary(
            "sftp exited with exit status: 1: stat /srv/x: No such file or directory"
        ),
        "Not found"
    );
    assert_eq!(
        transfer_error_summary("write: No space left on device"),
        "No space left on the destination"
    );
    assert_eq!(
        transfer_error_summary("Connection closed by 10.0.0.1 port 22"),
        "Connection lost"
    );
    // What a transfer reports when its shared connection is killed under it
    // (both seen against a live server).
    assert_eq!(
        transfer_error_summary("sftp exited with signal: 13 (SIGPIPE): "),
        "Connection lost"
    );
    assert_eq!(
        transfer_error_summary("sftp exited with exit status: 255: Connection closed"),
        "Connection lost"
    );
    assert_eq!(
        transfer_error_summary("Connection to files.internal closed by remote host."),
        "Connection lost"
    );
}

#[test]
fn an_unknown_transfer_error_keeps_its_own_words() {
    use openxterm::controllers::file_transfer::transfer_error_summary;
    assert_eq!(
        transfer_error_summary("sftp exited with exit status: 1: Couldn't rename: Failure"),
        "Couldn't rename: Failure"
    );
    assert_eq!(transfer_error_summary("  something odd  "), "something odd");
}
