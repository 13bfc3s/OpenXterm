//! What a remote file pane should be showing while its listing is in flight.
//!
//! Every remote listing is an `sftp` process, so it cannot happen on the frame
//! that asks for it. That turns "show this directory" into three separate
//! facts the shell has to keep straight: which directory was asked for, which
//! request is the current one, and what to draw in the meantime.
//!
//! The second is the one that bites. A listing for `/var` started before the
//! user clicked into `/etc` will still arrive, and arriving later than the
//! `/etc` listing is entirely normal — a big directory over a slow link loses
//! to a small one. Applying it would silently move the pane back. So every
//! request carries a generation, and a reply that does not quote the newest
//! one is dropped. This is the same arbitration
//! [`crate::controllers::ssh_launch`] does for host-key checks, for the same
//! reason.
//!
//! The controller owns no IO and spawns nothing. It is handed a cancellation
//! token to store — created and honoured by the worker — exactly as
//! [`crate::controllers::file_transfer`] is.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::file_browser::DirEntryInfo;

/// Identifies one listing attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListingId {
    session: String,
    generation: u64,
}

impl ListingId {
    pub fn new(session: impl Into<String>, generation: u64) -> Self {
        Self {
            session: session.into(),
            generation,
        }
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// What the remote pane should draw right now.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum LoadState {
    /// No remote browser connected.
    #[default]
    Idle,
    /// A listing is in flight.
    ///
    /// `home_pending` means the worker is still resolving the remote home, so
    /// `path` is provisional and the reply may name a different directory.
    Loading { path: PathBuf, home_pending: bool },
    /// `path` listed successfully.
    Loaded { path: PathBuf },
    /// `path` could not be listed. The pane keeps whatever it last loaded and
    /// adds this message; a blank pane would lose the user their place over
    /// something as ordinary as one unreadable directory.
    Failed { path: PathBuf, message: String },
}

/// A worker's answer to one [`ListingId`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ListingOutcome {
    /// `path` is the directory actually listed — the one requested, or the
    /// remote home when the request asked for it to be resolved.
    Listed {
        path: PathBuf,
        entries: Vec<DirEntryInfo>,
    },
    Failed {
        message: String,
    },
    Cancelled,
}

#[derive(Debug)]
struct Inflight {
    id: ListingId,
    cancel: Arc<AtomicBool>,
}

/// Tracks the newest listing request for one remote pane.
#[derive(Debug, Default)]
pub struct DirectoryLoadController {
    next_generation: u64,
    state: LoadState,
    inflight: Option<Inflight>,
}

impl DirectoryLoadController {
    /// Start a listing, superseding any in flight.
    ///
    /// The previous request's cancellation token is set, so its `sftp` child
    /// is killed rather than left running for a directory nobody is waiting
    /// for. Returns the id the worker must quote back.
    pub fn begin(
        &mut self,
        session: impl Into<String>,
        path: impl Into<PathBuf>,
        home_pending: bool,
        cancel: Arc<AtomicBool>,
    ) -> ListingId {
        self.cancel_inflight();
        self.next_generation = self.next_generation.wrapping_add(1);
        let id = ListingId::new(session, self.next_generation);
        self.state = LoadState::Loading {
            path: path.into(),
            home_pending,
        };
        self.inflight = Some(Inflight {
            id: id.clone(),
            cancel,
        });
        id
    }

    /// Apply a reply.
    ///
    /// Returns `false` and changes nothing when `id` is not the newest request
    /// — the stale-reply guard. `Cancelled` clears the in-flight slot without
    /// disturbing what the pane is showing.
    pub fn complete(&mut self, id: &ListingId, outcome: ListingOutcome) -> bool {
        let Some(inflight) = &self.inflight else {
            return false;
        };
        if &inflight.id != id {
            return false;
        }
        self.inflight = None;
        match outcome {
            ListingOutcome::Listed { path, .. } => {
                self.state = LoadState::Loaded { path };
            }
            ListingOutcome::Failed { message } => {
                let path = self.state_path().unwrap_or_default();
                self.state = LoadState::Failed { path, message };
            }
            ListingOutcome::Cancelled => {}
        }
        true
    }

    /// Cancel whatever is in flight, leaving the displayed state alone.
    pub fn cancel_inflight(&mut self) -> bool {
        match self.inflight.take() {
            Some(inflight) => {
                inflight.cancel.store(true, Ordering::Release);
                true
            }
            None => false,
        }
    }

    /// Cancel and forget everything. For closing a browser or invalidating a
    /// session.
    pub fn reset(&mut self) {
        self.cancel_inflight();
        self.state = LoadState::Idle;
    }

    pub fn state(&self) -> &LoadState {
        &self.state
    }

    /// Whether a request is actually outstanding.
    ///
    /// Both halves matter. Without the in-flight check, a cancelled request
    /// would leave the state at `Loading` with nothing coming, and the pane
    /// would spin forever behind a gate that never reopens.
    pub fn is_loading(&self) -> bool {
        self.inflight.is_some() && matches!(self.state, LoadState::Loading { .. })
    }

    /// Whether the path being shown is a placeholder rather than a real
    /// directory on the host.
    ///
    /// True only while the remote home is still being resolved. Anything that
    /// would act *on* the current directory — uploading into it, creating a
    /// folder in it, naming it in a drop hint — must not run while this holds,
    /// or it acts on the provisional root instead of where the user will
    /// actually be.
    pub fn path_is_provisional(&self) -> bool {
        matches!(
            self.state,
            LoadState::Loading {
                home_pending: true,
                ..
            }
        )
    }

    /// The session the in-flight request belongs to.
    pub fn session(&self) -> Option<&str> {
        self.inflight.as_ref().map(|flight| flight.id.session())
    }

    /// The directory the current state is about, whatever that state is.
    pub fn state_path(&self) -> Option<PathBuf> {
        match &self.state {
            LoadState::Idle => None,
            LoadState::Loading { path, .. }
            | LoadState::Loaded { path }
            | LoadState::Failed { path, .. } => Some(path.clone()),
        }
    }

    /// The directory to re-request when the user clicks Retry, and `None`
    /// unless the pane is actually showing a failure.
    pub fn retry_target(&self) -> Option<&Path> {
        match &self.state {
            LoadState::Failed { path, .. } => Some(path.as_path()),
            _ => None,
        }
    }

    /// The message to show, when the pane is showing a failure.
    pub fn failure(&self) -> Option<&str> {
        match &self.state {
            LoadState::Failed { message, .. } => Some(message.as_str()),
            _ => None,
        }
    }
}
