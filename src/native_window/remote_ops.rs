//! SFTP browse/operation plans and remote path algebra.

use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpBrowserPlan {
    pub(super) session_name: String,
    pub(super) home: RemotePath,
    pub(super) connection: SftpConnectionPlan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpOperationExecutionPlan {
    pub(super) session_name: String,
    pub(super) connection: SftpConnectionPlan,
    pub(super) operation: FileOperationPlan,
}

impl SftpOperationExecutionPlan {
    pub(super) fn new(
        session_name: String,
        connection: SftpConnectionPlan,
        operation: FileOperationPlan,
    ) -> Self {
        Self {
            session_name,
            connection,
            operation,
        }
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    pub fn connection(&self) -> &SftpConnectionPlan {
        &self.connection
    }

    pub fn operation(&self) -> &FileOperationPlan {
        &self.operation
    }

    pub fn batch_command(&self) -> Result<String, String> {
        self.operation.to_sftp_batch_command()
    }

    pub fn execute_with_runner<R>(&self, runner: R) -> std::io::Result<()>
    where
        R: SftpBatchRunner,
    {
        OpenSshSftpListingProvider::with_runner(self.connection.clone(), runner)
            .execute_operation(&self.operation)
    }

    pub fn execute(&self) -> std::io::Result<()> {
        self.execute_with_runner(OpenSshSftpBatchRunner)
    }
}

impl SftpBrowserPlan {
    pub(super) fn new(
        session_name: String,
        home: RemotePath,
        connection: SftpConnectionPlan,
    ) -> Self {
        Self {
            session_name,
            home,
            connection,
        }
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    pub fn home(&self) -> &RemotePath {
        &self.home
    }

    pub fn connection(&self) -> &SftpConnectionPlan {
        &self.connection
    }

    pub fn into_file_browser(self) -> FileBrowser {
        let provider = OpenSshSftpListingProvider::new(self.connection);
        FileBrowser::new(Box::new(crate::file_browser::SftpFileSystem::new(
            self.session_name,
            self.home,
            Box::new(provider),
        )))
    }
}

/// A background listing's answer, delivered to the UI thread.
pub(super) struct ListingEvent {
    pub(super) id: crate::controllers::directory_load::ListingId,
    /// Whether this request was the one resolving the remote home, so the
    /// browser can record the answer rather than keep its placeholder.
    pub(super) resolved_home: bool,
    pub(super) outcome: crate::controllers::directory_load::ListingOutcome,
    /// What the pane can act on when the listing failed: an FTPS
    /// certificate to offer trust for, or an FTP login that was refused.
    pub(super) failure: Option<crate::remote_files::RemoteError>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SftpOperationAction {
    #[default]
    Mkdir,
    Delete,
    Rename,
    Upload,
    Download,
    /// Copy `remote_path` to `new_remote_path` on the server; a folder when
    /// `recursive`.
    Copy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpOperationDraft {
    pub session_name: String,
    pub action: SftpOperationAction,
    pub local_path: String,
    pub remote_path: String,
    pub new_remote_path: String,
    pub conflict_policy: ConflictPolicy,
    pub confirmed: bool,
    /// Whether the path being operated on is a directory: upload and download
    /// then recurse into it, and delete uses `rmdir` rather than `rm`.
    pub recursive: bool,
    /// For a delete: remove the directory's contents too.
    ///
    /// Off unless the user explicitly asks. `rmdir` refusing a non-empty
    /// directory is a safety net, and the default should keep it.
    pub recursive_delete: bool,
}

/// A remote file action that cannot run straight off a right-click, because it
/// needs an answer first: a yes/no for something destructive, or a name.
///
/// Download and "edit locally" are deliberately absent - they need neither, so
/// they run from the menu directly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SftpPromptAction {
    /// Delete the entry the menu was opened on.
    Delete,
    /// Rename that entry, keeping it in the same directory.
    Rename,
    /// Create a directory inside the listed directory.
    NewFolder,
}

impl SftpPromptAction {
    /// The menu entry. The trailing ellipsis is the convention for "this opens a
    /// dialog", which is exactly the promise being made.
    pub const fn menu_label(self) -> &'static str {
        match self {
            Self::Delete => "Delete\u{2026}",
            Self::Rename => "Rename\u{2026}",
            Self::NewFolder => "New folder\u{2026}",
        }
    }

    /// The dialog's title.
    pub const fn prompt_title(self) -> &'static str {
        match self {
            Self::Delete => "Delete remote entry?",
            Self::Rename => "Rename remote entry",
            Self::NewFolder => "New remote folder",
        }
    }

    /// The button that commits it.
    pub const fn commit_label(self) -> &'static str {
        match self {
            Self::Delete => "Delete",
            Self::Rename => "Rename",
            Self::NewFolder => "Create",
        }
    }

    /// Whether the dialog asks for a name rather than a yes/no.
    pub const fn needs_name(self) -> bool {
        matches!(self, Self::Rename | Self::NewFolder)
    }

    /// Whether the action destroys remote data, and so must be confirmed against
    /// the specific path rather than merely acknowledged in the abstract.
    pub const fn is_destructive(self) -> bool {
        matches!(self, Self::Delete)
    }
}

/// A remote file action waiting on the user.
///
/// Separate from [`SftpOperationDraft`] because it is a *question*, not a plan:
/// nothing is built until it is answered, and the path it applies to came from
/// the row the menu was opened on rather than from a text field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpEntryPrompt {
    pub session_name: String,
    /// The entry the menu was opened on, or the listed directory for a new
    /// folder. Shown verbatim in the dialog, so there is never any doubt about
    /// which path is about to change.
    pub remote_path: String,
    pub action: SftpPromptAction,
    /// Whether the target is a directory, which decides `rm` versus `rmdir` and
    /// changes what the delete prompt warns about.
    pub directory: bool,
    /// The name being typed, for rename and new folder. Seeded with the current
    /// name for a rename, so the common case is a small edit.
    pub name: String,
    /// For a delete on a directory: remove its contents too.
    ///
    /// Always starts off. Emptying a directory is a much larger action than
    /// removing an empty one, so it is a second, deliberate step rather than
    /// something the dialog assumes.
    pub recursive_delete: bool,
    /// Further entries a Delete applies to, with whether each is a
    /// directory: the rest of a multiple selection.
    pub more: Vec<(String, bool)>,
}

/// Validate a name typed for a rename or a new remote folder.
///
/// A name is one path component. `/` is rejected rather than quietly creating a
/// nested path, and `.`/`..` are rejected because [`RemotePath`] resolves them
/// away - a rename to `..` would move the entry somewhere the user never named.
pub fn validate_remote_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a name is required".to_string());
    }
    if name.contains('/') {
        return Err("a name cannot contain '/'".to_string());
    }
    if name == "." || name == ".." {
        return Err("'.' and '..' are not names".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("a name cannot contain control characters".to_string());
    }
    Ok(name)
}

/// Join a remote directory and one path component.
///
/// A helper rather than an inline `format!("{dir}/{name}")` so a trailing
/// slash - or the root directory, which is nothing but one - does not produce a
/// doubled separator.
pub fn remote_child_path(dir: &str, name: &str) -> String {
    format!("{}/{name}", dir.trim_end_matches('/'))
}

/// The path `remote_path` would have after being renamed to `name`: the same
/// parent directory, with a new last component.
pub fn remote_renamed_path(remote_path: &str, name: &str) -> String {
    let trimmed = remote_path.trim_end_matches('/');
    match trimmed.rfind('/') {
        // Directly under the root, so the parent is the leading slash itself.
        Some(0) => format!("/{name}"),
        Some(index) => format!("{}/{name}", &trimmed[..index]),
        // A bare name, which stays relative to the remote home.
        None => name.to_string(),
    }
}

/// The last component of a remote path, for seeding a rename field.
pub fn remote_base_name(remote_path: &str) -> &str {
    remote_path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(remote_path)
}

/// The prompt for a row action, with the path taken from the row.
///
/// A rename starts from the entry's current name so the common case - fixing a
/// typo or changing an extension - is a small edit rather than retyping.
pub fn entry_prompt(
    session_name: &str,
    action: SftpPromptAction,
    remote_path: &std::path::Path,
    directory: bool,
) -> SftpEntryPrompt {
    let remote_path = remote_path.display().to_string();
    let name = match action {
        SftpPromptAction::Rename => remote_base_name(&remote_path).to_string(),
        SftpPromptAction::Delete | SftpPromptAction::NewFolder => String::new(),
    };
    SftpEntryPrompt {
        session_name: session_name.to_string(),
        remote_path,
        action,
        directory,
        name,
        recursive_delete: false,
        more: Vec::new(),
    }
}

/// The prompt for creating a directory inside `remote_dir`.
pub fn new_folder_prompt(session_name: &str, remote_dir: &std::path::Path) -> SftpEntryPrompt {
    SftpEntryPrompt {
        session_name: session_name.to_string(),
        remote_path: remote_dir.display().to_string(),
        action: SftpPromptAction::NewFolder,
        // The target is the directory being listed, which is what makes a new
        // folder land beside its siblings rather than inside a selected one.
        directory: true,
        name: String::new(),
        recursive_delete: false,
        more: Vec::new(),
    }
}

/// Turn an answered prompt into the operation to run.
///
/// `confirmed` is set here rather than left to a checkbox. Reaching this point
/// means the user answered a dialog that named the exact path, which is the
/// confirmation the plan builder is asking for - a persistent "I understand"
/// tickbox next to five Plan buttons is not.
/// Every operation an answered prompt asks for: one per entry for a Delete
/// over a multiple selection, otherwise the one [`sftp_prompt_operation`]
/// builds. The recursive choice applies to each directory among them.
pub fn sftp_prompt_operations(prompt: &SftpEntryPrompt) -> Result<Vec<SftpOperationDraft>, String> {
    let mut drafts = vec![sftp_prompt_operation(prompt)?];
    if prompt.action == SftpPromptAction::Delete {
        for (remote_path, directory) in &prompt.more {
            drafts.push(sftp_prompt_operation(&SftpEntryPrompt {
                remote_path: remote_path.clone(),
                directory: *directory,
                more: Vec::new(),
                ..prompt.clone()
            })?);
        }
    }
    Ok(drafts)
}

pub fn sftp_prompt_operation(prompt: &SftpEntryPrompt) -> Result<SftpOperationDraft, String> {
    if prompt.session_name.trim().is_empty() {
        return Err("no remote session is bound to the browser".to_string());
    }
    let mut draft = SftpOperationDraft {
        session_name: prompt.session_name.clone(),
        confirmed: true,
        ..SftpOperationDraft::default()
    };
    match prompt.action {
        SftpPromptAction::Delete => {
            draft.action = SftpOperationAction::Delete;
            draft.remote_path = prompt.remote_path.clone();
            draft.recursive = prompt.directory;
            // Only a directory has contents to remove; the flag is meaningless
            // on a file and must not survive onto one.
            draft.recursive_delete = prompt.directory && prompt.recursive_delete;
        }
        SftpPromptAction::Rename => {
            let name = validate_remote_name(&prompt.name)?;
            draft.action = SftpOperationAction::Rename;
            draft.remote_path = prompt.remote_path.clone();
            draft.new_remote_path = remote_renamed_path(&prompt.remote_path, name);
            // Never silently clobber an existing entry: a rename is a
            // rename, and overwriting is a different decision.
            draft.conflict_policy = ConflictPolicy::FailIfExists;
        }
        SftpPromptAction::NewFolder => {
            let name = validate_remote_name(&prompt.name)?;
            draft.action = SftpOperationAction::Mkdir;
            draft.remote_path = remote_child_path(&prompt.remote_path, name);
        }
    }
    Ok(draft)
}

/// Pick a destination name that does not collide, workstation/file-manager
/// style: insert ` (n)` before the extension (`report.txt` becomes
/// `report (1).txt`, extensionless names and directories get a plain
/// suffix) with `n` counting up until `exists` says the name is free.
pub fn conflict_free_name(name: &str, exists: impl Fn(&str) -> bool) -> String {
    let (stem, extension) = match name.rfind('.') {
        // A leading dot (`.bashrc`) is a hidden name, not an extension.
        Some(index) if index > 0 => name.split_at(index),
        _ => (name, ""),
    };
    (1..)
        .map(|n| format!("{stem} ({n}){extension}"))
        .find(|candidate| !exists(candidate))
        .expect("some suffixed name is free")
}

/// Sanitize one path component for use in a local filename: keep
/// `[A-Za-z0-9._-]`, replace everything else (including `/` and `\`) with
/// `_`, and never allow `.`/`..` or an empty result to leak through.
pub(super) fn sanitize_edit_component(component: &str) -> String {
    let mut cleaned: String = component
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        cleaned = "_".to_string();
    }
    cleaned
}

/// Map a remote file to a stable, collision-resistant local path under
/// `base` for "edit locally" round-trips. The returned path is always
/// inside `base/openxterm-edits/<session>/`: the session name and the
/// remote basename are sanitized to safe filename characters (so a
/// hostile remote path cannot escape the edit directory), and a hash of
/// the full remote path disambiguates same-named files in different
/// remote directories. Deterministic for a given (base, session, path).
pub fn remote_edit_local_path(
    base: &std::path::Path,
    session_name: &str,
    remote_path: &str,
) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};

    let basename = remote_path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(remote_path);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    remote_path.hash(&mut hasher);
    let digest = hasher.finish();
    base.join("openxterm-edits")
        .join(sanitize_edit_component(session_name))
        .join(format!(
            "{digest:016x}-{}",
            sanitize_edit_component(basename)
        ))
}

/// The start of the remote-edit staging folder's name in the temporary
/// directory: `openxterm-edits-<pid>-<random>`.
pub(super) const REMOTE_EDIT_STAGING_PREFIX: &str = "openxterm-edits";

/// A remote file opened for local editing: the owning session, the exact
/// remote path to write back to, and the local temp copy under the edit
/// directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RemoteEdit {
    pub(super) session_name: String,
    pub(super) remote_path: String,
    pub(super) local_path: std::path::PathBuf,
}

impl RemoteEdit {
    /// The file as first downloaded, kept to tell whether the server copy
    /// has changed since ([`crate::controllers::remote_edit`]).
    pub(super) fn base_path(&self) -> std::path::PathBuf {
        sibling(&self.local_path, "base")
    }

    /// The server's current copy, fetched just before writing back.
    pub(super) fn server_copy_path(&self) -> std::path::PathBuf {
        sibling(&self.local_path, "server")
    }

    /// Remove every local file this edit made, the edited copy included.
    pub(super) fn remove_files(&self) {
        for path in [
            self.local_path.clone(),
            self.base_path(),
            self.server_copy_path(),
        ] {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// `path` with `.suffix` appended to its whole name.
pub(super) fn sibling(path: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".");
    name.push(suffix);
    std::path::PathBuf::from(name)
}

/// A transfer started for a file open for editing, and which step it is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum EditJob {
    /// Downloading the file to open it in an editor.
    Open(RemoteEdit),
    /// Fetching the server's current copy to compare with the base.
    Check(RemoteEdit),
    /// Uploading the edited copy over the original.
    WriteBack(RemoteEdit),
    /// Uploading the edited copy beside a changed original, to this path.
    SideCopy(RemoteEdit, String),
}

impl EditJob {
    pub(super) fn edit(&self) -> &RemoteEdit {
        match self {
            EditJob::Open(edit)
            | EditJob::Check(edit)
            | EditJob::WriteBack(edit)
            | EditJob::SideCopy(edit, _) => edit,
        }
    }

    /// What a failed or cancelled job leaves behind to remove: its own partial
    /// download, and never the user's edited copy.
    pub(super) fn scratch(&self) -> Option<std::path::PathBuf> {
        match self {
            EditJob::Open(edit) => Some(edit.local_path.clone()),
            EditJob::Check(edit) => Some(edit.server_copy_path()),
            EditJob::WriteBack(_) | EditJob::SideCopy(..) => None,
        }
    }

    pub(super) fn remove_scratch(&self) {
        if let Some(path) = self.scratch() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A button pressed on a file open for editing.
pub(super) enum OpenEditAction {
    Upload(RemoteEdit),
    Done(RemoteEdit),
}

/// How often the files open for editing are checked for a save.
pub(super) const EDIT_SAVE_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

/// The files open for editing, each with Upload edits and Done, in whichever
/// pane is showing them. Draws nothing when none are open.
pub(super) fn open_edits_strip(
    ui: &mut eframe::egui::Ui,
    edits: &[RemoteEdit],
    unsent: impl Fn(&RemoteEdit) -> bool,
) -> Option<OpenEditAction> {
    use eframe::egui::{Label, RichText};

    if edits.is_empty() {
        return None;
    }
    let mut action = None;
    ui.add_space(6.0);
    ui.label("Files open for editing:");
    for edit in edits {
        // Buttons first and the path after, cut to the width left: a long
        // path used to push Upload edits off the panel.
        let saved = unsent(edit);
        ui.horizontal(|ui| {
            let upload = if saved {
                // A save in the editor that the server has not got yet.
                ui.add(
                    eframe::egui::Button::new(RichText::new("Upload edits \u{25cf}").strong())
                        .small(),
                )
                .highlight()
            } else {
                ui.small_button("Upload edits")
            };
            let hover = if saved {
                "Saved, not uploaded yet. Checks the server copy first; if it changed \
                 since you opened it, nothing is overwritten without asking"
            } else {
                "Checks the server copy first; if it changed since you opened it, \
                 nothing is overwritten without asking"
            };
            if upload.on_hover_text(hover).clicked() {
                action = Some(OpenEditAction::Upload(edit.clone()));
            }
            if ui
                .small_button("Done")
                .on_hover_text("Stop editing and remove the local copy")
                .clicked()
            {
                action = Some(OpenEditAction::Done(edit.clone()));
            }
            let full = format!("{} \u{00b7} {}", edit.session_name, edit.remote_path);
            ui.add(Label::new(RichText::new(&full).monospace()).truncate())
                .on_hover_text(full);
        });
    }
    action
}

/// A write-back held because the server copy changed or vanished since the
/// file was opened.
pub(super) struct EditConflict {
    pub(super) edit: RemoteEdit,
    pub(super) kind: crate::controllers::remote_edit::WriteBack,
}

/// Map dropped local file paths to `(local_path, remote_path)` upload
/// targets under `remote_dir`. Each dropped path contributes one target
/// named by its basename joined to the remote directory (a single
/// trailing slash is normalized). Paths without a usable basename are
/// skipped. Used for drag-and-drop uploads onto the SFTP browser.
pub fn dropped_upload_targets(
    paths: &[std::path::PathBuf],
    remote_dir: &str,
) -> Vec<(String, String)> {
    let base = remote_dir.trim_end_matches('/');
    paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy();
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some((path.display().to_string(), format!("{base}/{name}")))
        })
        .collect()
}

/// Show in the remote listing what a finished transfer changed there, ahead
/// of the listing that confirms it: an upload's new entry, a move's entry
/// gone from where it was (and in its new folder, if that is on screen).
pub(super) fn note_finished_transfer(browser: &mut FileBrowser, plan: &FileOperationPlan) {
    fn split(path: &str) -> Option<(&std::path::Path, &str)> {
        let path = std::path::Path::new(path.trim_end_matches('/'));
        Some((path.parent()?, path.file_name()?.to_str()?))
    }
    match plan {
        FileOperationPlan::Upload {
            local_path,
            remote_path,
            recursive,
            ..
        } => {
            let Some((parent, name)) = split(remote_path.as_str()) else {
                return;
            };
            let local = std::fs::metadata(local_path).ok();
            browser.note_entry(
                parent,
                crate::file_browser::DirEntryInfo {
                    name: name.to_string(),
                    kind: if *recursive {
                        EntryKind::Directory
                    } else {
                        EntryKind::File
                    },
                    size: local.as_ref().map_or(0, std::fs::Metadata::len),
                    permissions: None,
                    symlink_target: None,
                    modified: Some(std::time::SystemTime::now()),
                },
            );
        }
        FileOperationPlan::Rename { from, to, .. } => {
            let (Some((from_parent, from_name)), Some((to_parent, to_name))) =
                (split(from.as_str()), split(to.as_str()))
            else {
                return;
            };
            let moved = browser
                .entries()
                .into_iter()
                .find(|entry| entry.name == from_name)
                .cloned();
            browser.forget_entry(from_parent, from_name);
            if let Some(entry) = moved {
                browser.note_entry(
                    to_parent,
                    crate::file_browser::DirEntryInfo {
                        name: to_name.to_string(),
                        ..entry
                    },
                );
            }
        }
        // The copy beside its source, when that folder is on screen; the
        // listing that follows fills in what the server says about it.
        FileOperationPlan::Copy { from, to } | FileOperationPlan::CopyTree { from, to, .. } => {
            let (Some((_, from_name)), Some((to_parent, to_name))) =
                (split(from.as_str()), split(to.as_str()))
            else {
                return;
            };
            let source = browser
                .entries()
                .into_iter()
                .find(|entry| entry.name == from_name)
                .cloned();
            let directory = matches!(plan, FileOperationPlan::CopyTree { .. });
            browser.note_entry(
                to_parent,
                crate::file_browser::DirEntryInfo {
                    name: to_name.to_string(),
                    kind: if directory {
                        EntryKind::Directory
                    } else {
                        EntryKind::File
                    },
                    size: source.as_ref().map_or(0, |entry| entry.size),
                    permissions: None,
                    symlink_target: None,
                    modified: Some(std::time::SystemTime::now()),
                },
            );
        }
        _ => {}
    }
}

/// A transfer as one short line for the files sidebar: an arrow for the
/// direction and the name being moved, which is what tells two transfers
/// apart there (the full paths are in the SFTP workspace's panel).
pub fn transfer_short_label(plan: &FileOperationPlan) -> String {
    fn name(path: &str) -> &str {
        let trimmed = path.trim_end_matches('/');
        trimmed
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or(path)
    }
    match plan {
        FileOperationPlan::Upload { local_path, .. } => {
            format!("{} {}", egui_phosphor::regular::ARROW_UP, name(local_path))
        }
        FileOperationPlan::Download { remote_path, .. } => format!(
            "{} {}",
            egui_phosphor::regular::ARROW_DOWN,
            name(remote_path.as_str())
        ),
        other => other.describe(),
    }
}

/// How much of a transfer is done, 0 to 1, when its size is known.
pub fn transfer_fraction(bytes: u64, total: Option<u64>) -> Option<f32> {
    match total? {
        0 => None,
        total => Some((bytes as f64 / total as f64).clamp(0.0, 1.0) as f32),
    }
}

/// Rebuild an executable operation draft from a queued transfer's plan,
/// for retrying a failed transfer. The original action, paths,
/// recursion, and conflict policy are restored; destructive actions are
/// pre-confirmed because the user already confirmed the original run.
pub fn draft_from_plan(session_name: &str, plan: &FileOperationPlan) -> SftpOperationDraft {
    let mut draft = SftpOperationDraft {
        session_name: session_name.to_string(),
        confirmed: true,
        ..SftpOperationDraft::default()
    };
    if let Some(policy) = plan.conflict_policy() {
        draft.conflict_policy = policy;
    }
    match plan {
        FileOperationPlan::Upload {
            local_path,
            remote_path,
            recursive,
            ..
        } => {
            draft.action = SftpOperationAction::Upload;
            draft.local_path = local_path.clone();
            draft.remote_path = remote_path.as_str().to_string();
            draft.recursive = *recursive;
        }
        FileOperationPlan::Download {
            remote_path,
            local_path,
            recursive,
            ..
        } => {
            draft.action = SftpOperationAction::Download;
            draft.remote_path = remote_path.as_str().to_string();
            draft.local_path = local_path.clone();
            draft.recursive = *recursive;
        }
        FileOperationPlan::Delete {
            remote_path,
            directory,
        } => {
            draft.action = SftpOperationAction::Delete;
            draft.remote_path = remote_path.as_str().to_string();
            draft.recursive = *directory;
        }
        // Retrying re-walks the tree rather than reusing the enumerated paths:
        // by then some of them are gone, and the survivors may not be the same
        // set. The root is what the user asked to delete, so that is what the
        // draft carries.
        FileOperationPlan::DeleteTree { root, .. } => {
            draft.action = SftpOperationAction::Delete;
            draft.remote_path = root.as_str().to_string();
            draft.recursive = true;
            draft.recursive_delete = true;
        }
        FileOperationPlan::Rename { from, to, .. } => {
            draft.action = SftpOperationAction::Rename;
            draft.remote_path = from.as_str().to_string();
            draft.new_remote_path = to.as_str().to_string();
        }
        FileOperationPlan::Mkdir { remote_path } => {
            draft.action = SftpOperationAction::Mkdir;
            draft.remote_path = remote_path.as_str().to_string();
        }
        FileOperationPlan::Copy { from, to } => {
            draft.action = SftpOperationAction::Copy;
            draft.remote_path = from.as_str().to_string();
            draft.new_remote_path = to.as_str().to_string();
        }
        // Re-walked on retry, for the same reason as a delete tree.
        FileOperationPlan::CopyTree { from, to, .. } => {
            draft.action = SftpOperationAction::Copy;
            draft.remote_path = from.as_str().to_string();
            draft.new_remote_path = to.as_str().to_string();
            draft.recursive = true;
        }
    }
    draft
}

/// A finished pre-connect host-key scan: the classification report plus
/// the raw scanned keys so a first-contact key can be trusted (written
/// to known_hosts) directly from the result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct HostKeyCheckOutcome {
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) report: Vec<crate::host_keys::HostKeyState>,
    /// `(algorithm, base64 key)` pairs from the scan.
    pub(super) keys: Vec<(String, String)>,
}

/// A dual-pane transfer whose destination already exists, held until the
/// user picks overwrite, rename, or skip.
pub(super) struct PendingDualPaneTransfer {
    /// The drafted transfer as requested (would overwrite).
    pub(super) operation: SftpOperationDraft,
    /// The same transfer aimed at a non-colliding destination name.
    pub(super) renamed: SftpOperationDraft,
    /// The conflicting destination name, for display.
    pub(super) destination: String,
    /// The alternative destination name, for display.
    pub(super) renamed_destination: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CredentialDraft {
    pub session_name: String,
    pub secret: SecretEntry,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NetworkDiagnosticAction {
    #[default]
    Ping,
    DnsLookup,
    TraceRoute,
    Whois,
    TcpPortCheck,
}

impl NetworkDiagnosticAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ping => "Ping",
            Self::DnsLookup => "DNS lookup",
            Self::TraceRoute => "Trace route",
            Self::Whois => "Whois",
            Self::TcpPortCheck => "TCP port check",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkDiagnosticDraft {
    pub action: NetworkDiagnosticAction,
    pub target: String,
    pub port: String,
    pub ping_count: String,
}

impl Default for NetworkDiagnosticDraft {
    fn default() -> Self {
        Self {
            action: NetworkDiagnosticAction::Ping,
            target: String::new(),
            port: String::new(),
            ping_count: "4".to_string(),
        }
    }
}

impl Default for SftpOperationDraft {
    fn default() -> Self {
        Self {
            session_name: String::new(),
            action: SftpOperationAction::Mkdir,
            local_path: String::new(),
            remote_path: String::new(),
            new_remote_path: String::new(),
            conflict_policy: ConflictPolicy::FailIfExists,
            confirmed: false,
            recursive: false,
            recursive_delete: false,
        }
    }
}

impl SftpOperationDraft {
    pub fn apply_browser_selection(&mut self, browser: &FileBrowser) {
        if let Some(path) = browser.selected_path() {
            self.remote_path = path.display().to_string();
        }
    }

    /// Whether this draft removes a directory and everything under it.
    pub fn is_recursive_delete(&self) -> bool {
        self.action == SftpOperationAction::Delete && self.recursive_delete
    }

    /// Whether building this operation needs the remote home directory
    /// (i.e. any used remote path is relative).
    pub(super) fn needs_remote_home(&self) -> bool {
        let relative = |path: &str| !path.trim().starts_with('/');
        relative(&self.remote_path)
            || (matches!(
                self.action,
                SftpOperationAction::Rename | SftpOperationAction::Copy
            ) && relative(&self.new_remote_path))
    }
}

pub(super) fn resolve_sftp_remote_path(
    home: &RemotePath,
    path: &str,
) -> Result<RemotePath, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("remote path is required".to_string());
    }
    if path.starts_with('/') {
        return RemotePath::new(path).map_err(|_| "invalid remote path".to_string());
    }
    let separator = if home.as_str() == "/" { "" } else { "/" };
    RemotePath::new(format!("{}{separator}{path}", home.as_str()))
        .map_err(|_| "invalid remote path".to_string())
}

pub(super) fn build_sftp_operation(
    home: &RemotePath,
    draft: &SftpOperationDraft,
) -> Result<FileOperationPlan, String> {
    let remote_path = resolve_sftp_remote_path(home, &draft.remote_path)?;
    let operation = match draft.action {
        SftpOperationAction::Mkdir => FileOperationPlan::mkdir(remote_path),
        // A recursive delete is the one operation that cannot be planned
        // without asking the remote host what is there, so it never reaches
        // this pure builder. Refused loudly rather than silently downgraded to
        // an `rmdir` that would fail, or to an empty plan that would not.
        SftpOperationAction::Delete if draft.recursive_delete => {
            return Err(
                "a recursive delete must be expanded against the remote listing first".to_string(),
            )
        }
        SftpOperationAction::Delete if draft.recursive => {
            FileOperationPlan::delete_directory(remote_path)
        }
        SftpOperationAction::Delete => FileOperationPlan::delete(remote_path),
        SftpOperationAction::Rename => FileOperationPlan::rename(
            remote_path,
            resolve_sftp_remote_path(home, &draft.new_remote_path)?,
            draft.conflict_policy,
        ),
        // A folder copy is planned from a walk of the tree, like a recursive
        // delete, and so never reaches this pure builder.
        SftpOperationAction::Copy if draft.recursive => {
            return Err(
                "a folder copy must be expanded against the remote listing first".to_string(),
            )
        }
        SftpOperationAction::Copy => FileOperationPlan::copy(
            remote_path,
            resolve_sftp_remote_path(home, &draft.new_remote_path)?,
        ),
        SftpOperationAction::Upload => {
            let local_path = draft.local_path.trim();
            if local_path.is_empty() {
                return Err("local upload path is required".to_string());
            }
            let plan = FileOperationPlan::upload(local_path, remote_path, draft.conflict_policy);
            if draft.recursive {
                plan.with_recursive()
            } else {
                plan
            }
        }
        SftpOperationAction::Download => {
            let local_path = draft.local_path.trim();
            if local_path.is_empty() {
                return Err("local download path is required".to_string());
            }
            let plan = FileOperationPlan::download(remote_path, local_path, draft.conflict_policy);
            if draft.recursive {
                plan.with_recursive()
            } else {
                plan
            }
        }
    };

    if operation.requires_confirmation() && !draft.confirmed {
        return Err("SFTP operation requires confirmation".to_string());
    }

    Ok(operation)
}

/// Everything a background worker needs to run one SFTP operation off the
/// UI thread: the connection, the draft, and the home directory when it is
/// known statically. When `home` is `None` and the draft uses relative
/// paths, the worker resolves the remote home over the network itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpTransferJob {
    pub(super) session_name: String,
    pub(super) connection: crate::remote_files::RemoteConnection,
    pub(super) home: Option<RemotePath>,
    pub(super) draft: SftpOperationDraft,
}

impl SftpTransferJob {
    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    /// Resolve paths (contacting the remote host only when a relative path
    /// requires the remote home) and build the concrete operation.
    pub fn build_operation_with_runner<R>(&self, runner: R) -> Result<FileOperationPlan, String>
    where
        R: SftpBatchRunner,
    {
        let home = match (&self.home, self.draft.needs_remote_home()) {
            (Some(home), _) => home.clone(),
            (None, false) => RemotePath::new("/").expect("root remote path is valid"),
            (None, true) => match &self.connection {
                crate::remote_files::RemoteConnection::Sftp(plan) => {
                    OpenSshSftpListingProvider::with_runner(plan.clone(), runner)
                        .resolve_home_dir()
                        .map_err(|error| format!("failed to resolve remote SFTP home: {error}"))?
                }
                ftp => ftp
                    .resolve_home_cancellable(&std::sync::atomic::AtomicBool::new(false))
                    .map_err(|error| format!("failed to resolve the remote home: {error}"))?
                    .ok_or_else(|| "cancelled".to_string())?,
            },
        };
        build_sftp_operation(&home, &self.draft)
    }

    /// Build the concrete operation while allowing session invalidation to
    /// cancel any remote-home lookup before or during endpoint contact.
    pub fn build_operation_cancellable(
        &self,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<FileOperationPlan>, String> {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Ok(None);
        }
        let home = match (&self.home, self.draft.needs_remote_home()) {
            (Some(home), _) => home.clone(),
            (None, false) => RemotePath::new("/").expect("root remote path is valid"),
            (None, true) => match self
                .connection
                .resolve_home_cancellable(cancel)
                .map_err(|error| format!("failed to resolve the remote home: {error}"))?
            {
                Some(home) => home,
                None => return Ok(None),
            },
        };
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Ok(None);
        }
        if self.draft.is_recursive_delete() {
            return self.build_delete_tree(&home, cancel);
        }
        if self.draft.action == SftpOperationAction::Copy && self.draft.recursive {
            return self.build_copy_tree(&home, cancel);
        }
        build_sftp_operation(&home, &self.draft).map(Some)
    }

    /// Expand a recursive delete into the concrete list of paths to remove.
    ///
    /// Kept out of [`build_sftp_operation`] because it is the one operation that
    /// needs the remote host to plan at all: sftp has no recursive remove, so
    /// the tree is enumerated and then torn down leaf-first. That costs one
    /// round trip per directory, which is why it only happens when the user has
    /// explicitly asked for the contents to go too.
    pub(super) fn build_delete_tree(
        &self,
        home: &RemotePath,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<FileOperationPlan>, String> {
        let root = resolve_sftp_remote_path(home, &self.draft.remote_path)?;
        if root.as_str() == "/" {
            return Err("refusing to recursively delete the remote root".to_string());
        }
        if !self.draft.confirmed {
            return Err("SFTP operation requires confirmation".to_string());
        }
        let cancelled = || cancel.load(std::sync::atomic::Ordering::Acquire);
        let tree = crate::sftp::walk_remote_tree(
            &root,
            |directory| self.connection.list_dir(directory),
            &cancelled,
        )?;
        Ok(tree.map(|tree| FileOperationPlan::DeleteTree {
            root,
            files: tree.files,
            directories: tree.directories,
        }))
    }

    /// Expand a folder copy into the folders to make and files to copy, from
    /// a walk of the source; see [`crate::sftp::copy_tree_plan`].
    pub(super) fn build_copy_tree(
        &self,
        home: &RemotePath,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<FileOperationPlan>, String> {
        let from = resolve_sftp_remote_path(home, &self.draft.remote_path)?;
        let to = resolve_sftp_remote_path(home, &self.draft.new_remote_path)?;
        let cancelled = || cancel.load(std::sync::atomic::Ordering::Acquire);
        let tree = crate::sftp::walk_remote_tree(
            &from,
            |directory| self.connection.list_dir(directory),
            &cancelled,
        )?;
        tree.map(|tree| crate::sftp::copy_tree_plan(from, to, tree))
            .transpose()
    }

    pub fn execute_operation_with_runner<R>(
        &self,
        operation: &FileOperationPlan,
        runner: R,
    ) -> std::io::Result<()>
    where
        R: SftpBatchRunner,
    {
        match &self.connection {
            crate::remote_files::RemoteConnection::Sftp(plan) => {
                OpenSshSftpListingProvider::with_runner(plan.clone(), runner)
                    .execute_operation(operation)
            }
            ftp => ftp
                .execute_cancellable(
                    operation,
                    &std::sync::atomic::AtomicBool::new(false),
                    |_| {},
                )
                .map(|_| ()),
        }
    }

    /// Execute the operation through the real sftp client, polling
    /// `cancel` so the transfer can be interrupted mid-flight, and calling
    /// `on_tick` with the sftp process's id each poll iteration so the
    /// caller can sample progress.
    pub fn execute_operation_cancellable<F>(
        &self,
        operation: &FileOperationPlan,
        cancel: &std::sync::atomic::AtomicBool,
        on_tick: F,
    ) -> std::io::Result<BatchOutcome>
    where
        F: FnMut(crate::remote_files::Tick),
    {
        self.connection
            .execute_cancellable(operation, cancel, on_tick)
    }
}

/// An FTP password held for a session.
pub(super) struct FtpPassword {
    pub(super) secret: CredentialSecret,
    /// The desktop keyring has it too, so it can be read from there again.
    pub(super) in_keyring: bool,
}

/// The FTP password dialog: asked when a session's files are first opened
/// over FTP or FTPS and the keyring has nothing for it.
pub(super) struct FtpPasswordPrompt {
    pub(super) session: String,
    /// What the Remote files connect was for: the full workspace or the pane.
    pub(super) open_workspace: bool,
    /// Typed so far. Cleared when the dialog closes.
    pub(super) password: SecretEntry,
    pub(super) remember: bool,
    /// Why it is being asked again ("login refused"), if it is.
    pub(super) reason: Option<String>,
}

impl FtpPasswordPrompt {
    pub(super) fn new(session: &str, open_workspace: bool, reason: Option<String>) -> Self {
        Self {
            session: session.to_string(),
            open_workspace,
            password: SecretEntry::default(),
            remember: true,
            reason,
        }
    }
}

/// A refused FTPS certificate, and the offer to trust exactly that one.
pub(super) struct CertificatePrompt {
    pub(super) session: String,
    pub(super) endpoint: crate::controllers::remote_transfer::TransferEndpoint,
    pub(super) problem: crate::ftp::CertificateProblem,
}

/// What is missing before a session's files can be reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteConnectionNeed {
    /// The session uses FTP or FTPS and its password is not known yet.
    Password,
    Error(String),
}

impl std::fmt::Display for RemoteConnectionNeed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password => formatter.write_str("the FTP password is needed"),
            Self::Error(error) => formatter.write_str(error),
        }
    }
}
