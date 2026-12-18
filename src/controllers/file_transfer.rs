use crate::workspace_state::TabOrigin;
use std::{
    collections::HashMap,
    hash::Hash,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileBrowserProvenance {
    Local,
    Remote,
}

#[derive(Debug)]
struct PendingJob {
    session: String,
    cancel: Arc<AtomicBool>,
}

/// `T` names a running transfer, `E` what a staged edit job carries, and `A`
/// a file open for editing. `A` defaults to `E`; they differ when a job has
/// more to say than which file it is about (downloading it to edit, checking
/// the server copy, writing it back).
#[derive(Debug)]
pub struct FileTransferController<T, E, A = E> {
    browser_session: Option<String>,
    browser_provenance: Option<FileBrowserProvenance>,
    pending: HashMap<u64, PendingJob>,
    running: HashMap<u64, T>,
    cancels: HashMap<T, Arc<AtomicBool>>,
    sessions: HashMap<T, String>,
    edit_downloads: HashMap<u64, E>,
    active_edits: Vec<A>,
}

impl<T, E, A> Default for FileTransferController<T, E, A> {
    fn default() -> Self {
        Self {
            browser_session: None,
            browser_provenance: None,
            pending: HashMap::new(),
            running: HashMap::new(),
            cancels: HashMap::new(),
            sessions: HashMap::new(),
            edit_downloads: HashMap::new(),
            active_edits: Vec::new(),
        }
    }
}

impl<T: Copy + Eq + Hash, E, A> FileTransferController<T, E, A> {
    pub fn bind_remote_browser(&mut self, session: impl Into<String>) {
        self.browser_session = Some(session.into());
        self.browser_provenance = Some(FileBrowserProvenance::Remote);
    }

    pub fn bind_local_browser(&mut self) {
        self.browser_session = None;
        self.browser_provenance = Some(FileBrowserProvenance::Local);
    }

    pub fn clear_browser(&mut self) {
        self.browser_session = None;
        self.browser_provenance = None;
    }

    pub fn invalidate_browser_for(&mut self, session: &str) -> bool {
        if self.browser_session.as_deref() != Some(session) {
            return false;
        }
        self.clear_browser();
        true
    }

    pub fn browser_session(&self) -> Option<&str> {
        self.browser_session.as_deref()
    }

    pub const fn browser_provenance(&self) -> Option<FileBrowserProvenance> {
        self.browser_provenance
    }

    pub fn authorize_job(&mut self, job: u64, session: impl Into<String>, cancel: Arc<AtomicBool>) {
        self.pending.insert(
            job,
            PendingJob {
                session: session.into(),
                cancel,
            },
        );
    }

    pub fn permit_job(&self, job: u64, session: &str, cancel: &Arc<AtomicBool>) -> bool {
        self.pending.get(&job).is_some_and(|pending| {
            pending.session == session
                && Arc::ptr_eq(&pending.cancel, cancel)
                && !pending.cancel.load(Ordering::Acquire)
        })
    }

    pub fn start_job(
        &mut self,
        job: u64,
        transfer: T,
        session: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> bool {
        let session = session.into();
        let authorized = self.pending.remove(&job).is_some_and(|pending| {
            pending.session == session
                && Arc::ptr_eq(&pending.cancel, &cancel)
                && !pending.cancel.load(Ordering::Acquire)
        });
        if !authorized {
            cancel.store(true, Ordering::Release);
            return false;
        }
        self.running.insert(job, transfer);
        self.cancels.insert(transfer, cancel);
        self.sessions.insert(transfer, session);
        true
    }

    pub fn transfer_for_job(&self, job: u64) -> Option<T> {
        self.running.get(&job).copied()
    }

    pub fn session_for_transfer(&self, transfer: T) -> Option<&str> {
        self.sessions.get(&transfer).map(String::as_str)
    }

    pub fn cancel_for_transfer(&self, transfer: T) -> Option<&Arc<AtomicBool>> {
        self.cancels.get(&transfer)
    }

    pub fn stage_remote_edit(&mut self, job: u64, edit: E) {
        self.edit_downloads.insert(job, edit);
    }

    pub fn take_staged_edit(&mut self, job: u64) -> Option<E> {
        self.edit_downloads.remove(&job)
    }

    pub fn reject_job(&mut self, job: u64) -> Option<E> {
        self.pending.remove(&job);
        self.edit_downloads.remove(&job)
    }

    pub fn finish_job(&mut self, job: u64) -> Option<(T, Option<E>)> {
        let transfer = self.running.remove(&job)?;
        self.cancels.remove(&transfer);
        Some((transfer, self.edit_downloads.remove(&job)))
    }

    pub fn clear_transfer(&mut self, transfer: T) {
        self.cancels.remove(&transfer);
        self.sessions.remove(&transfer);
    }

    pub fn invalidate_session(&mut self, session: &str) -> Vec<E> {
        let mut jobs = self
            .pending
            .iter()
            .filter_map(|(job, pending)| (pending.session == session).then_some(*job))
            .collect::<Vec<_>>();
        for job in &jobs {
            if let Some(pending) = self.pending.remove(job) {
                pending.cancel.store(true, Ordering::Release);
            }
        }

        let transfers = self
            .sessions
            .iter()
            .filter_map(|(transfer, owner)| (owner == session).then_some(*transfer))
            .collect::<Vec<_>>();
        jobs.extend(
            self.running
                .iter()
                .filter_map(|(job, transfer)| transfers.contains(transfer).then_some(*job)),
        );
        for transfer in transfers {
            self.sessions.remove(&transfer);
            if let Some(cancel) = self.cancels.get(&transfer) {
                cancel.store(true, Ordering::Release);
            }
        }

        jobs.sort_unstable();
        jobs.dedup();
        jobs.into_iter()
            .filter_map(|job| self.edit_downloads.remove(&job))
            .collect()
    }

    pub fn invalidate_all_sessions(&mut self) -> Vec<E> {
        for pending in self.pending.drain().map(|(_, pending)| pending) {
            pending.cancel.store(true, Ordering::Release);
        }
        self.sessions.clear();
        for cancel in self.cancels.values() {
            cancel.store(true, Ordering::Release);
        }
        self.edit_downloads.drain().map(|(_, edit)| edit).collect()
    }

    /// Keep the staged edit jobs `keep_job` accepts and the open edits
    /// `keep_active` accepts.
    pub fn retain_edits(
        &mut self,
        mut keep_job: impl FnMut(&E) -> bool,
        mut keep_active: impl FnMut(&A) -> bool,
    ) {
        self.edit_downloads.retain(|_, edit| keep_job(edit));
        self.active_edits.retain(|edit| keep_active(edit));
    }

    pub fn active_edits(&self) -> &[A] {
        &self.active_edits
    }

    pub fn active_edits_mut(&mut self) -> &mut Vec<A> {
        &mut self.active_edits
    }
}

pub const fn has_remote_file_browser(provenance: Option<FileBrowserProvenance>) -> bool {
    matches!(provenance, Some(FileBrowserProvenance::Remote))
}

pub fn active_pane_origin(
    pane_origins: &[Option<TabOrigin>],
    active_pane: usize,
) -> Option<&TabOrigin> {
    let index = active_pane.min(pane_origins.len().checked_sub(1)?);
    pane_origins.get(index).and_then(Option::as_ref)
}

pub fn remote_file_drop_target_session(
    pane_origins: &[Option<TabOrigin>],
    target_pane: usize,
) -> Option<&str> {
    match active_pane_origin(pane_origins, target_pane) {
        Some(TabOrigin::Session { name }) | Some(TabOrigin::Sftp { name }) => Some(name),
        Some(TabOrigin::Local { .. }) | None => None,
    }
}

pub fn contextual_remote_session<'a>(
    active_origin: Option<&'a TabOrigin>,
    workspace_active: bool,
    browser_session: Option<&'a str>,
    provenance: Option<FileBrowserProvenance>,
) -> Option<&'a str> {
    match active_origin {
        Some(TabOrigin::Session { name }) | Some(TabOrigin::Sftp { name }) => Some(name.as_str()),
        Some(TabOrigin::Local { .. }) => None,
        None if workspace_active && has_remote_file_browser(provenance) => browser_session,
        None => None,
    }
}

/// What the Remote files pane shows for the session behind the focused
/// terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemotePaneMode {
    /// List and follow as usual.
    Browse,
    /// The session has ended: say so and offer a restart rather than keep
    /// listing. Every listing after the shared connection expires is a fresh
    /// sign-in, and one nobody asked for is not something to do quietly.
    Ended,
}

/// The pane's mode. It keeps browsing while the focused terminal runs, while
/// another terminal on the same session still does (that connection is live
/// and deliberate), or when the user chose "Browse anyway" for this ended
/// terminal.
pub fn remote_pane_mode(
    terminal_ended: bool,
    other_terminal_live: bool,
    browse_anyway: bool,
) -> RemotePaneMode {
    if terminal_ended && !other_terminal_live && !browse_anyway {
        RemotePaneMode::Ended
    } else {
        RemotePaneMode::Browse
    }
}

pub fn contextual_browser_matches(
    session_name: &str,
    browser_session: Option<&str>,
    provenance: Option<FileBrowserProvenance>,
) -> bool {
    has_remote_file_browser(provenance) && browser_session == Some(session_name)
}

pub fn remote_file_drop_session(
    browser_session: Option<&str>,
    provenance: Option<FileBrowserProvenance>,
) -> Option<&str> {
    if !has_remote_file_browser(provenance) {
        return None;
    }
    browser_session.filter(|session_name| !session_name.trim().is_empty())
}

/// Bytes sent so far by a whole-folder upload, pieced together from the one
/// file sftp has open at a time.
///
/// `put -r` sends files one after another, so the progress is the sizes of
/// the files it has finished plus how far into the current one it is. A file
/// counts as finished once sftp is seen on a different file, or on none.
#[derive(Clone, Debug, Default)]
pub struct TreeProgress {
    done: u64,
    current: Option<(std::path::PathBuf, u64)>,
}

impl TreeProgress {
    /// Note what sftp has open now: the file, how far it has read, and the
    /// file's size. Returns the bytes sent so far.
    pub fn observe(&mut self, open: Option<(&std::path::Path, u64, u64)>) -> u64 {
        let same = |(path, _): &(std::path::PathBuf, u64)| {
            open.is_some_and(|(open_path, _, _)| path.as_path() == open_path)
        };
        if !self.current.as_ref().is_some_and(same) {
            if let Some((_, size)) = self.current.take() {
                self.done += size;
            }
            self.current = open.map(|(path, _, size)| (path.to_path_buf(), size));
        }
        match open {
            Some((_, position, size)) => self.done + position.min(size),
            None => self.done,
        }
    }
}

/// A failed transfer's reason in a few words, for a narrow pane; the full
/// message goes on hover.
///
/// `sftp` reports `sftp exited with exit status: 1: remote open "/srv/x":
/// Permission denied`, and the part people act on is the last few words. The
/// common causes are named; anything else keeps its own text without the
/// exit-status preamble.
pub fn transfer_error_summary(error: &str) -> String {
    let lowered = error.to_ascii_lowercase();
    let known = [
        ("permission denied", "Permission denied"),
        ("no such file", "Not found"),
        ("not found", "Not found"),
        ("no space left", "No space left on the destination"),
        ("disk quota", "Disk quota exceeded"),
        ("connection closed", "Connection lost"),
        ("connection reset", "Connection lost"),
        ("broken pipe", "Connection lost"),
        // The connection under sftp died mid-transfer: measured in
        // tests/live_ssh.rs, sftp then ends by SIGPIPE with nothing on stderr,
        // or ssh reports the peer closing.
        ("sigpipe", "Connection lost"),
        ("closed by remote host", "Connection lost"),
        ("timed out", "Timed out"),
        (
            "host key verification failed",
            "Host key verification failed",
        ),
    ];
    if let Some((_, summary)) = known.iter().find(|(needle, _)| lowered.contains(needle)) {
        return (*summary).to_string();
    }
    let trimmed = error.trim();
    match trimmed.strip_prefix("sftp exited with exit status: ") {
        Some(rest) => rest
            .split_once(": ")
            .map_or(rest, |(_, reason)| reason)
            .to_string(),
        None => trimmed.to_string(),
    }
}
