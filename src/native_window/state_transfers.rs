//! File transfer and listing workers: the browser's transfer queue, the
//! channels workers report on, directory-load state and the job counter.

use super::*;

pub(super) struct Transfers {
    /// How many transfers each session runs at once, shared with the
    /// worker threads, which wait on the condvar for a free slot.
    pub(super) slots: std::sync::Arc<(
        std::sync::Mutex<crate::controllers::transfer_slots::TransferSlots>,
        std::sync::Condvar,
    )>,
    pub(super) browser:
        crate::controllers::file_transfer::FileTransferController<TransferId, EditJob, RemoteEdit>,
    pub(super) sender: std::sync::mpsc::Sender<TransferEvent>,
    pub(super) events: std::sync::mpsc::Receiver<TransferEvent>,
    pub(super) listing_sender: std::sync::mpsc::Sender<ListingEvent>,
    pub(super) listing_events: std::sync::mpsc::Receiver<ListingEvent>,
    /// Which remote directory the browser is waiting on, and what to draw
    /// until it arrives.
    pub(super) directory_load: crate::controllers::directory_load::DirectoryLoadController,
    pub(super) next_job: u64,
}

impl Default for Transfers {
    fn default() -> Self {
        let (transfer_sender, transfer_events) = std::sync::mpsc::channel();
        let (listing_sender, listing_events) = std::sync::mpsc::channel();
        Self {
            slots: Default::default(),
            browser: Default::default(),
            sender: transfer_sender,
            events: transfer_events,
            listing_sender,
            listing_events,
            directory_load: Default::default(),
            next_job: 1,
        }
    }
}
