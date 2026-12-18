use openxterm::controllers::transfer_slots::{
    is_transient_failure, needs_slot, retry_delay, retry_is_safe, TransferSlots,
    DEFAULT_PER_SESSION, MAX_PER_SESSION,
};
use openxterm::sftp::{ConflictPolicy, FileOperationPlan, RemotePath};

fn remote(path: &str) -> RemotePath {
    RemotePath::new(path).unwrap()
}

fn download(policy: ConflictPolicy) -> FileOperationPlan {
    FileOperationPlan::download(remote("/srv/a.bin"), "/tmp/a.bin", policy)
}

#[test]
fn a_session_runs_at_most_its_limit_and_others_are_independent() {
    let mut slots = TransferSlots::new(2);
    assert!(slots.try_acquire("web"));
    assert!(slots.try_acquire("web"));
    assert!(!slots.try_acquire("web"), "third waits");
    assert!(slots.try_acquire("db"), "another session has its own slots");
    slots.release("web");
    assert_eq!(slots.running("web"), 1);
    assert!(slots.try_acquire("web"), "a freed slot is taken");
}

#[test]
fn the_limit_is_clamped_and_lowering_it_holds_back_only_new_transfers() {
    assert_eq!(TransferSlots::default().limit(), DEFAULT_PER_SESSION);
    assert_eq!(TransferSlots::new(0).limit(), 1);
    assert_eq!(TransferSlots::new(99).limit(), MAX_PER_SESSION);

    let mut slots = TransferSlots::new(3);
    for _ in 0..3 {
        assert!(slots.try_acquire("web"));
    }
    slots.set_limit(1);
    assert_eq!(slots.running("web"), 3, "running ones keep going");
    slots.release("web");
    slots.release("web");
    assert!(
        !slots.try_acquire("web"),
        "one still running fills a limit of one"
    );
    slots.release("web");
    assert!(slots.try_acquire("web"));
}

#[test]
fn releasing_more_than_was_taken_does_not_underflow() {
    let mut slots = TransferSlots::new(1);
    slots.release("web");
    assert_eq!(slots.running("web"), 0);
    assert!(slots.try_acquire("web"));
}

#[test]
fn only_uploads_and_downloads_wait_for_a_slot() {
    assert!(needs_slot(&download(ConflictPolicy::Overwrite)));
    assert!(needs_slot(&FileOperationPlan::upload(
        "/tmp/a.bin",
        remote("/srv/a.bin"),
        ConflictPolicy::Overwrite
    )));
    assert!(!needs_slot(&FileOperationPlan::delete(remote(
        "/srv/a.bin"
    ))));
}

#[test]
fn connection_failures_are_transient_and_file_failures_are_not() {
    for error in [
        "sftp exited with exit status: 255: Connection closed by 10.0.0.2 port 22",
        "client_loop: send disconnect: Broken pipe",
        "ssh: connect to host example port 22: Connection timed out",
        "sftp ended by SIGPIPE",
    ] {
        assert!(is_transient_failure(error), "{error}");
    }
    for error in [
        "sftp exited with exit status: 1: remote open \"/srv/x\": Permission denied",
        "No such file or directory",
        "Host key verification failed. Connection closed",
        "write: No space left on device",
        "something nobody has seen before",
    ] {
        assert!(!is_transient_failure(error), "{error}");
    }
}

#[test]
fn only_overwriting_or_resuming_transfers_are_retried_and_only_twice() {
    let lost = "Connection reset by peer";
    assert!(retry_is_safe(&download(ConflictPolicy::Overwrite)));
    assert!(retry_is_safe(&download(ConflictPolicy::Resume)));
    assert!(!retry_is_safe(&download(ConflictPolicy::FailIfExists)));
    assert!(!retry_is_safe(&FileOperationPlan::delete(remote("/srv/a"))));

    let plan = download(ConflictPolicy::Overwrite);
    assert_eq!(retry_delay(&plan, lost, 0), Some(2));
    assert_eq!(retry_delay(&plan, lost, 1), Some(5));
    assert_eq!(retry_delay(&plan, lost, 2), None);
    assert_eq!(retry_delay(&plan, "Permission denied", 0), None);
    assert_eq!(
        retry_delay(&download(ConflictPolicy::FailIfExists), lost, 0),
        None
    );
}
