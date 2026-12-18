use std::io;

use crate::sftp::{ConflictPolicy, FileOperationPlan, OpenSshSftpListingProvider, SftpBatchRunner};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransferQueue {
    transfers: Vec<Transfer>,
    next_id: u64,
    retry_policy: RetryPolicy,
}

impl Default for TransferQueue {
    fn default() -> Self {
        Self {
            transfers: Vec::new(),
            next_id: 1,
            retry_policy: RetryPolicy::default(),
        }
    }
}

impl TransferQueue {
    pub fn with_retry_policy(retry_policy: RetryPolicy) -> Self {
        Self {
            retry_policy,
            ..Self::default()
        }
    }

    pub fn enqueue(&mut self, plan: FileOperationPlan) -> TransferId {
        let id = TransferId(self.next_id);
        self.next_id += 1;
        self.transfers.push(Transfer {
            id,
            plan,
            status: TransferStatus::Pending,
            progress: TransferProgress::new(0, None),
            attempts: 0,
            last_failure: None,
        });
        id
    }

    /// Mark a specific pending transfer as running.
    pub fn start(&mut self, id: TransferId) -> Result<(), TransferQueueError> {
        let transfer = self.transfer_mut(id)?;
        if transfer.status != TransferStatus::Pending {
            return Err(TransferQueueError::NotPending);
        }
        transfer.status = TransferStatus::Running;
        Ok(())
    }

    pub fn start_next(&mut self) -> Option<TransferId> {
        let transfer = self
            .transfers
            .iter_mut()
            .find(|transfer| transfer.status == TransferStatus::Pending)?;
        transfer.status = TransferStatus::Running;
        Some(transfer.id)
    }

    pub fn execute_next(&mut self, executor: &impl SftpOperationExecutor) -> Option<TransferId> {
        let id = self.start_next()?;
        let plan = self.transfer(id)?.plan().clone();
        match executor.execute_operation(&plan) {
            Ok(()) => self.complete(id).expect("started transfer should complete"),
            Err(error) => self
                .fail(id, TransferFailure::network(error.to_string()))
                .expect("started transfer should record failure"),
        }
        Some(id)
    }

    pub fn transfer(&self, id: TransferId) -> Option<&Transfer> {
        self.transfers.iter().find(|transfer| transfer.id == id)
    }

    pub fn summary(&self) -> TransferQueueSummary {
        let mut summary = TransferQueueSummary {
            total: self.transfers.len(),
            ..TransferQueueSummary::default()
        };
        for transfer in &self.transfers {
            match transfer.status {
                TransferStatus::Pending => summary.pending += 1,
                TransferStatus::Running => {
                    summary.running += 1;
                    if summary.running_progress.is_none() {
                        summary.running_progress = Some(transfer.progress);
                    }
                }
                TransferStatus::Completed => summary.completed += 1,
                TransferStatus::Failed => summary.failed += 1,
                TransferStatus::Cancelled => summary.cancelled += 1,
            }
        }
        summary
    }

    pub fn update_progress(
        &mut self,
        id: TransferId,
        bytes_transferred: u64,
        total_bytes: Option<u64>,
    ) -> Result<(), TransferQueueError> {
        let transfer = self.transfer_mut(id)?;
        if transfer.status != TransferStatus::Running {
            return Err(TransferQueueError::NotRunning);
        }
        transfer.progress = TransferProgress::new(bytes_transferred, total_bytes);
        Ok(())
    }

    pub fn complete(&mut self, id: TransferId) -> Result<(), TransferQueueError> {
        let transfer = self.transfer_mut(id)?;
        if transfer.status != TransferStatus::Running {
            return Err(TransferQueueError::NotRunning);
        }
        transfer.status = TransferStatus::Completed;
        Ok(())
    }

    pub fn fail(
        &mut self,
        id: TransferId,
        failure: TransferFailure,
    ) -> Result<(), TransferQueueError> {
        let retry_policy = self.retry_policy;
        let transfer = self.transfer_mut(id)?;
        if transfer.status != TransferStatus::Running {
            return Err(TransferQueueError::NotRunning);
        }
        transfer.attempts += 1;
        transfer.last_failure = Some(failure);
        transfer.status = if retry_policy.should_retry_after(transfer.attempts) {
            TransferStatus::Pending
        } else {
            TransferStatus::Failed
        };
        Ok(())
    }

    pub fn cancel(&mut self, id: TransferId) -> Result<(), TransferQueueError> {
        let transfer = self.transfer_mut(id)?;
        if matches!(
            transfer.status,
            TransferStatus::Completed | TransferStatus::Failed | TransferStatus::Cancelled
        ) {
            return Err(TransferQueueError::AlreadyFinished);
        }
        transfer.status = TransferStatus::Cancelled;
        Ok(())
    }

    /// All transfers in enqueue order, for rendering the transfer panel.
    pub fn entries(&self) -> &[Transfer] {
        &self.transfers
    }

    /// Drop every finished (completed, failed, or cancelled) transfer
    /// from the panel, keeping pending and running ones. Returns how many
    /// entries were removed.
    pub fn clear_finished(&mut self) -> usize {
        let before = self.transfers.len();
        self.transfers.retain(|transfer| {
            matches!(
                transfer.status,
                TransferStatus::Pending | TransferStatus::Running
            )
        });
        before - self.transfers.len()
    }

    /// Drop one finished transfer from the panel, as Dismiss does. A pending
    /// or running one stays: it has to be cancelled first. Returns whether
    /// it was removed.
    pub fn dismiss(&mut self, id: TransferId) -> bool {
        let before = self.transfers.len();
        self.transfers.retain(|transfer| {
            transfer.id != id
                || matches!(
                    transfer.status,
                    TransferStatus::Pending | TransferStatus::Running
                )
        });
        before != self.transfers.len()
    }

    fn transfer_mut(&mut self, id: TransferId) -> Result<&mut Transfer, TransferQueueError> {
        self.transfers
            .iter_mut()
            .find(|transfer| transfer.id == id)
            .ok_or(TransferQueueError::UnknownTransfer)
    }
}

pub trait SftpOperationExecutor {
    fn execute_operation(&self, operation: &FileOperationPlan) -> io::Result<()>;
}

impl<R> SftpOperationExecutor for OpenSshSftpListingProvider<R>
where
    R: SftpBatchRunner,
{
    fn execute_operation(&self, operation: &FileOperationPlan) -> io::Result<()> {
        OpenSshSftpListingProvider::execute_operation(self, operation)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transfer {
    id: TransferId,
    plan: FileOperationPlan,
    status: TransferStatus,
    progress: TransferProgress,
    attempts: u32,
    last_failure: Option<TransferFailure>,
}

impl Transfer {
    pub fn id(&self) -> TransferId {
        self.id
    }

    /// A short human-readable description of the underlying operation.
    pub fn describe(&self) -> String {
        self.plan.describe()
    }

    pub fn status(&self) -> TransferStatus {
        self.status
    }

    pub fn progress(&self) -> TransferProgress {
        self.progress
    }

    pub fn plan(&self) -> &FileOperationPlan {
        &self.plan
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_failure.as_ref().map(TransferFailure::message)
    }

    pub fn conflict(&self) -> Option<TransferConflict> {
        self.plan.conflict_policy().map(TransferConflict::from)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferConflict {
    FailIfExists,
    Overwrite,
    Resume,
}

impl From<ConflictPolicy> for TransferConflict {
    fn from(policy: ConflictPolicy) -> Self {
        match policy {
            ConflictPolicy::FailIfExists => Self::FailIfExists,
            ConflictPolicy::Overwrite => Self::Overwrite,
            ConflictPolicy::Resume => Self::Resume,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct TransferId(u64);

impl TransferId {
    /// The stable numeric identifier, used to key per-transfer state
    /// (cancellation tokens) shared with background threads.
    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TransferQueueSummary {
    pub pending: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub total: usize,
    running_progress: Option<TransferProgress>,
}

impl TransferQueueSummary {
    pub fn running_progress_percent(&self) -> Option<u8> {
        let progress = self.running_progress?;
        let total = progress.total_bytes?;
        if total == 0 {
            return Some(0);
        }
        Some(((progress.bytes_transferred.saturating_mul(100)) / total).min(100) as u8)
    }

    pub fn label(&self) -> String {
        if self.total == 0 {
            return "Transfers: idle".to_string();
        }

        let mut parts = Vec::new();
        if self.running > 0 {
            match self.running_progress_percent() {
                Some(percent) => parts.push(format!("{} running ({percent}%)", self.running)),
                None => parts.push(format!("{} running", self.running)),
            }
        }
        if self.pending > 0 {
            parts.push(format!("{} pending", self.pending));
        }
        if self.completed > 0 {
            parts.push(format!("{} complete", self.completed));
        }
        if self.failed > 0 {
            parts.push(format!("{} failed", self.failed));
        }
        if self.cancelled > 0 {
            parts.push(format!("{} cancelled", self.cancelled));
        }

        format!("Transfers: {}", parts.join(", "))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransferProgress {
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
}

impl TransferProgress {
    pub fn new(bytes_transferred: u64, total_bytes: Option<u64>) -> Self {
        Self {
            bytes_transferred,
            total_bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RetryPolicy {
    max_retries: u32,
}

impl RetryPolicy {
    pub fn new(max_retries: u32) -> Self {
        Self { max_retries }
    }

    fn should_retry_after(self, attempts: u32) -> bool {
        attempts <= self.max_retries
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransferFailure {
    Network { message: String },
}

impl TransferFailure {
    pub fn network(message: impl Into<String>) -> Self {
        Self::Network {
            message: message.into(),
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Network { message } => message,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferQueueError {
    UnknownTransfer,
    NotPending,
    NotRunning,
    AlreadyFinished,
}
