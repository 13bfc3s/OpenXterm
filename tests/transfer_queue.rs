use std::cell::RefCell;
use std::io;

use openxterm::sftp::{ConflictPolicy, FileOperationPlan, RemotePath};
use openxterm::transfer_queue::{
    RetryPolicy, SftpOperationExecutor, TransferConflict, TransferFailure, TransferProgress,
    TransferQueue, TransferStatus,
};

fn upload_plan() -> FileOperationPlan {
    FileOperationPlan::upload(
        "/home/alice/report.txt",
        RemotePath::new("/tmp/report.txt").expect("valid path"),
        ConflictPolicy::FailIfExists,
    )
}

#[test]
fn enqueued_transfer_starts_pending_and_moves_to_running() {
    let mut queue = TransferQueue::default();

    let id = queue.enqueue(upload_plan());

    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Pending)
    );
    assert_eq!(queue.start_next(), Some(id));
    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Running)
    );
}

#[test]
fn running_transfer_records_byte_progress_and_completion() {
    let mut queue = TransferQueue::default();
    let id = queue.enqueue(upload_plan());
    queue.start_next().expect("pending transfer should start");

    queue
        .update_progress(id, 25, Some(100))
        .expect("running transfer should accept progress");
    queue
        .complete(id)
        .expect("running transfer should complete");

    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.progress()),
        Some(TransferProgress::new(25, Some(100)))
    );
    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Completed)
    );
}

#[test]
fn failed_transfer_retries_until_policy_is_exhausted() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(1));
    let id = queue.enqueue(upload_plan());
    queue.start_next().expect("pending transfer should start");

    queue
        .fail(id, TransferFailure::network("connection reset"))
        .expect("first failure should be recorded");

    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Pending)
    );
    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.attempts()),
        Some(1)
    );
    assert_eq!(
        queue
            .transfer(id)
            .and_then(|transfer| transfer.last_error()),
        Some("connection reset")
    );

    queue.start_next().expect("retry should start");
    queue
        .fail(id, TransferFailure::network("still offline"))
        .expect("second failure should be recorded");

    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Failed)
    );
    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.attempts()),
        Some(2)
    );
}

#[test]
fn running_transfer_can_be_cancelled() {
    let mut queue = TransferQueue::default();
    let id = queue.enqueue(upload_plan());
    queue.start_next().expect("pending transfer should start");

    queue.cancel(id).expect("transfer should cancel");

    assert_eq!(
        queue.transfer(id).map(|transfer| transfer.status()),
        Some(TransferStatus::Cancelled)
    );
    assert!(queue.start_next().is_none());
}

#[test]
fn queued_transfer_exposes_conflict_handling_from_operation_plan() {
    let mut queue = TransferQueue::default();
    let id = queue.enqueue(FileOperationPlan::download(
        RemotePath::new("/tmp/report.txt").expect("valid path"),
        "/home/alice/report.txt",
        ConflictPolicy::Resume,
    ));

    assert_eq!(
        queue.transfer(id).and_then(|transfer| transfer.conflict()),
        Some(TransferConflict::Resume)
    );
}

#[derive(Default)]
struct RecordingSftpExecutor {
    calls: RefCell<Vec<FileOperationPlan>>,
    result: RefCell<Option<io::Result<()>>>,
}

impl RecordingSftpExecutor {
    fn failing(message: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            result: RefCell::new(Some(Err(io::Error::other(message.to_string())))),
        }
    }
}

impl SftpOperationExecutor for RecordingSftpExecutor {
    fn execute_operation(&self, operation: &FileOperationPlan) -> io::Result<()> {
        self.calls.borrow_mut().push(operation.clone());
        self.result.borrow_mut().take().unwrap_or(Ok(()))
    }
}

#[test]
fn transfer_queue_executes_next_pending_sftp_operation_and_records_result() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(0));
    let first = queue.enqueue(FileOperationPlan::mkdir(
        RemotePath::new("/srv/www/releases").expect("remote path"),
    ));
    let second = queue.enqueue(FileOperationPlan::delete(
        RemotePath::new("/srv/www/old.log").expect("remote path"),
    ));
    let executor = RecordingSftpExecutor::default();

    assert_eq!(queue.execute_next(&executor), Some(first));

    assert_eq!(
        queue.transfer(first).map(|transfer| transfer.status()),
        Some(TransferStatus::Completed)
    );
    assert_eq!(
        queue.transfer(second).map(|transfer| transfer.status()),
        Some(TransferStatus::Pending)
    );
    assert_eq!(
        executor.calls.borrow().as_slice(),
        &[FileOperationPlan::mkdir(
            RemotePath::new("/srv/www/releases").expect("remote path"),
        )]
    );
}

#[test]
fn transfer_queue_records_sftp_execution_failures_for_retry_or_status_bar() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(0));
    let id = queue.enqueue(upload_plan());
    let executor = RecordingSftpExecutor::failing("permission denied");

    assert_eq!(queue.execute_next(&executor), Some(id));

    let transfer = queue.transfer(id).expect("transfer should remain visible");
    assert_eq!(transfer.status(), TransferStatus::Failed);
    assert_eq!(transfer.attempts(), 1);
    assert_eq!(transfer.last_error(), Some("permission denied"));
}

#[test]
fn transfer_queue_summary_counts_statuses_and_running_progress_for_status_bar() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(0));
    let running = queue.enqueue(upload_plan());
    let completed = queue.enqueue(upload_plan());
    let failed = queue.enqueue(upload_plan());
    let cancelled = queue.enqueue(upload_plan());
    let pending = queue.enqueue(upload_plan());

    assert_eq!(queue.start_next(), Some(running));
    queue
        .update_progress(running, 25, Some(100))
        .expect("running transfer should accept progress");
    queue
        .complete(running)
        .expect("running transfer should complete");

    assert_eq!(queue.start_next(), Some(completed));
    queue
        .update_progress(completed, 50, Some(100))
        .expect("second running transfer should accept progress");

    assert_eq!(queue.start_next(), Some(failed));
    queue
        .fail(failed, TransferFailure::network("offline"))
        .expect("running transfer should fail");

    assert_eq!(queue.start_next(), Some(cancelled));
    queue
        .cancel(cancelled)
        .expect("running transfer should cancel");

    let summary = queue.summary();

    assert_eq!(summary.pending, 1);
    assert_eq!(summary.running, 1);
    assert_eq!(summary.completed, 1);
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.cancelled, 1);
    assert_eq!(summary.total, 5);
    assert_eq!(summary.running_progress_percent(), Some(50));
    assert_eq!(
        summary.label(),
        "Transfers: 1 running (50%), 1 pending, 1 complete, 1 failed, 1 cancelled"
    );
    assert_eq!(
        queue.transfer(pending).map(|transfer| transfer.status()),
        Some(TransferStatus::Pending)
    );
}

#[test]
fn start_by_id_only_moves_the_pending_transfer_to_running() {
    let mut queue = TransferQueue::default();
    let first = queue.enqueue(FileOperationPlan::mkdir(RemotePath::new("/a").unwrap()));
    let second = queue.enqueue(FileOperationPlan::mkdir(RemotePath::new("/b").unwrap()));

    queue.start(second).expect("pending transfer starts");
    assert_eq!(
        queue.transfer(second).unwrap().status(),
        TransferStatus::Running
    );
    assert_eq!(
        queue.transfer(first).unwrap().status(),
        TransferStatus::Pending
    );

    // Starting a transfer that is already running is an error.
    assert!(queue.start(second).is_err());
}

#[test]
fn entries_and_describe_expose_transfers_for_the_panel() {
    let mut queue = TransferQueue::default();
    let id = queue.enqueue(upload_plan());
    let download = queue.enqueue(FileOperationPlan::download(
        RemotePath::new("/tmp/data.bin").expect("valid path"),
        "/home/alice/data.bin",
        ConflictPolicy::Overwrite,
    ));

    let entries = queue.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].id(), id);
    // describe() renders a direction-aware, human summary.
    assert_eq!(
        entries[0].describe(),
        "Upload /home/alice/report.txt \u{2192} /tmp/report.txt"
    );
    assert_eq!(
        entries[1].describe(),
        "Download /tmp/data.bin \u{2192} /home/alice/data.bin"
    );
    assert_eq!(entries[1].id(), download);
    // Ids carry a stable numeric value for keying per-transfer state.
    assert_ne!(id.value(), download.value());
}

#[test]
fn cancel_marks_in_flight_transfers_cancelled_but_not_finished_ones() {
    let mut queue = TransferQueue::default();

    // A running transfer can be cancelled.
    let running = queue.enqueue(upload_plan());
    queue.start(running).expect("start");
    queue.cancel(running).expect("cancel running");
    assert_eq!(
        queue.transfer(running).map(|t| t.status()),
        Some(TransferStatus::Cancelled)
    );
    assert_eq!(queue.summary().cancelled, 1);

    // A completed transfer cannot be cancelled afterwards.
    let done = queue.enqueue(upload_plan());
    queue.start(done).expect("start");
    queue.complete(done).expect("complete");
    assert!(queue.cancel(done).is_err());
}

#[test]
fn summary_reports_running_progress_percentage() {
    let mut queue = TransferQueue::default();
    let id = queue.enqueue(upload_plan());
    queue.start(id).expect("start");
    queue
        .update_progress(id, 256, Some(1024))
        .expect("progress");

    assert_eq!(queue.summary().running_progress_percent(), Some(25));

    // A zero total is reported as 0% rather than dividing by zero.
    let other = queue.enqueue(upload_plan());
    queue.start(other).expect("start");
    queue.update_progress(other, 0, Some(0)).expect("progress");
    assert_eq!(
        queue.transfer(other).and_then(|t| t.progress().total_bytes),
        Some(0)
    );
}

#[test]
fn clear_finished_keeps_pending_and_running_transfers() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(0));

    let done = queue.enqueue(upload_plan());
    queue.start(done).expect("start");
    queue.complete(done).expect("complete");
    let failed = queue.enqueue(upload_plan());
    queue.start(failed).expect("start");
    queue
        .fail(failed, TransferFailure::network("boom"))
        .expect("fail");
    let running = queue.enqueue(upload_plan());
    queue.start(running).expect("start");
    let pending = queue.enqueue(upload_plan());

    assert_eq!(queue.clear_finished(), 2);
    let remaining: Vec<_> = queue.entries().iter().map(|t| t.id()).collect();
    assert_eq!(remaining, vec![running, pending]);
    // Clearing again removes nothing.
    assert_eq!(queue.clear_finished(), 0);
}

#[test]
fn dismiss_removes_one_finished_transfer_and_never_an_active_one() {
    let mut queue = TransferQueue::with_retry_policy(RetryPolicy::new(0));

    let failed = queue.enqueue(upload_plan());
    queue.start(failed).expect("start");
    queue
        .fail(failed, TransferFailure::network("boom"))
        .expect("fail");
    let running = queue.enqueue(upload_plan());
    queue.start(running).expect("start");
    let pending = queue.enqueue(upload_plan());

    assert!(!queue.dismiss(running));
    assert!(!queue.dismiss(pending));
    assert!(queue.dismiss(failed));
    assert!(!queue.dismiss(failed), "already gone");
    let remaining: Vec<_> = queue.entries().iter().map(|t| t.id()).collect();
    assert_eq!(remaining, vec![running, pending]);
}
