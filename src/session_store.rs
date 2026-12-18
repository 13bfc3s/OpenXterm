//! Persistent storage for saved SSH session profiles.
//!
//! Sessions are stored as pretty-printed JSON in the user's XDG config
//! directory so they can be inspected and edited by hand.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::secure_storage::write_private_atomic;
use crate::sessions::SessionProfile;

/// File name used inside the OpenXterm config directory.
pub const SESSIONS_FILE_NAME: &str = "sessions.json";

#[derive(Debug)]
pub enum SessionStoreError {
    Io(io::Error),
    Parse(serde_json::Error),
    DuplicateName(String),
    NotFound(String),
    InvalidProfile,
    ConfigDirUnavailable,
}

impl std::fmt::Display for SessionStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "session store I/O error: {error}"),
            Self::Parse(error) => write!(f, "session store is not valid JSON: {error}"),
            Self::DuplicateName(name) => {
                write!(f, "a session named '{name}' already exists")
            }
            Self::NotFound(name) => write!(f, "no saved session named '{name}'"),
            Self::InvalidProfile => write!(f, "session profile failed validation"),
            Self::ConfigDirUnavailable => {
                write!(f, "no config directory: set XDG_CONFIG_HOME or HOME")
            }
        }
    }
}

impl std::error::Error for SessionStoreError {}

impl From<io::Error> for SessionStoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Resolve the default sessions file path from the environment.
///
/// Order: `$OPENXTERM_CONFIG_DIR`, then `$XDG_CONFIG_HOME/openxterm`,
/// then `$HOME/.config/openxterm`.
pub fn default_sessions_path() -> Result<PathBuf, SessionStoreError> {
    if let Some(dir) = std::env::var_os("OPENXTERM_CONFIG_DIR") {
        return Ok(PathBuf::from(dir).join(SESSIONS_FILE_NAME));
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir)
                .join("openxterm")
                .join(SESSIONS_FILE_NAME));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return Ok(PathBuf::from(home)
                .join(".config")
                .join("openxterm")
                .join(SESSIONS_FILE_NAME));
        }
    }
    Err(SessionStoreError::ConfigDirUnavailable)
}

/// A collection of saved session profiles backed by a JSON file.
#[derive(Debug)]
pub struct SessionStore {
    path: PathBuf,
    sessions: Vec<SessionProfile>,
}

impl SessionStore {
    /// Open the store at the default config location, creating an empty
    /// store if the file does not exist yet.
    pub fn open_default() -> Result<Self, SessionStoreError> {
        Self::open(default_sessions_path()?)
    }

    /// Open the store at `path`, creating an empty store if the file does
    /// not exist yet. A file that exists but cannot be parsed is an error;
    /// existing sessions are never silently discarded.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, SessionStoreError> {
        let path = path.into();
        let sessions = match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents).map_err(SessionStoreError::Parse)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        Ok(Self { path, sessions })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn sessions(&self) -> &[SessionProfile] {
        &self.sessions
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<&SessionProfile> {
        self.sessions.iter().find(|session| session.name == name)
    }

    /// Validate and add a profile, then persist. Names must be unique.
    pub fn add(&mut self, profile: SessionProfile) -> Result<(), SessionStoreError> {
        if profile.validate().is_err() {
            return Err(SessionStoreError::InvalidProfile);
        }
        if self.find(&profile.name).is_some() {
            return Err(SessionStoreError::DuplicateName(profile.name));
        }
        self.sessions.push(profile);
        self.save()
    }

    /// Replace the profile currently named `original_name` and persist.
    /// Renames are allowed as long as the new name stays unique.
    pub fn update(
        &mut self,
        original_name: &str,
        profile: SessionProfile,
    ) -> Result<(), SessionStoreError> {
        if profile.validate().is_err() {
            return Err(SessionStoreError::InvalidProfile);
        }
        let Some(position) = self
            .sessions
            .iter()
            .position(|session| session.name == original_name)
        else {
            return Err(SessionStoreError::NotFound(original_name.to_string()));
        };
        if profile.name != original_name && self.find(&profile.name).is_some() {
            return Err(SessionStoreError::DuplicateName(profile.name));
        }
        self.sessions[position] = profile;
        self.save()
    }

    /// Remove the profile with `name` and persist. Returns whether a
    /// profile was removed.
    pub fn remove(&mut self, name: &str) -> Result<bool, SessionStoreError> {
        let before = self.sessions.len();
        self.sessions.retain(|session| session.name != name);
        if self.sessions.len() == before {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }

    /// Export all sessions as pretty-printed JSON to `path`. Returns the
    /// number of sessions written.
    pub fn export_to(&self, path: impl AsRef<Path>) -> Result<usize, SessionStoreError> {
        let json =
            serde_json::to_string_pretty(&self.sessions).map_err(SessionStoreError::Parse)?;
        write_private_atomic(path.as_ref(), json.as_bytes())?;
        Ok(self.sessions.len())
    }

    /// Import sessions from a JSON export at `path`, merging by name:
    /// valid profiles with new names are added, profiles whose names
    /// already exist (or that fail validation) are skipped. Persists once
    /// and returns `(added, skipped)`.
    pub fn import_from(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<(usize, usize), SessionStoreError> {
        let contents = fs::read_to_string(path)?;
        let imported: Vec<SessionProfile> =
            serde_json::from_str(&contents).map_err(SessionStoreError::Parse)?;

        let mut added = 0;
        let mut skipped = 0;
        for profile in imported {
            if profile.validate().is_err() || self.find(&profile.name).is_some() {
                skipped += 1;
            } else {
                self.sessions.push(profile);
                added += 1;
            }
        }
        if added > 0 {
            self.save()?;
        }
        Ok((added, skipped))
    }

    /// Names of the sessions belonging to group (folder) `folder`, in stored
    /// order.
    pub fn sessions_in_group(&self, folder: &str) -> Vec<String> {
        self.sessions
            .iter()
            .filter(|session| session.folder.as_deref() == Some(folder))
            .map(|session| session.name.clone())
            .collect()
    }

    /// Move `dragged` to sit immediately before/after `target` in the stored
    /// order, adopting `target`'s group so a cross-group drop lands in the
    /// right folder. No-op (returns false) if either name is missing or they
    /// are the same.
    pub fn move_session(
        &mut self,
        dragged: &str,
        target: &str,
        after: bool,
    ) -> Result<bool, SessionStoreError> {
        if dragged == target {
            return Ok(false);
        }
        let Some(from) = self.sessions.iter().position(|s| s.name == dragged) else {
            return Ok(false);
        };
        let Some(target_folder) = self
            .sessions
            .iter()
            .find(|s| s.name == target)
            .map(|s| s.folder.clone())
        else {
            return Ok(false);
        };
        let mut session = self.sessions.remove(from);
        session.folder = target_folder;
        // Recompute the target index in the now-shorter list.
        let target_index = self
            .sessions
            .iter()
            .position(|s| s.name == target)
            .expect("target present");
        let insert = if after {
            target_index + 1
        } else {
            target_index
        };
        self.sessions.insert(insert, session);
        self.save()?;
        Ok(true)
    }

    /// Group `dragged` with `target`: join `target`'s group, or - if `target`
    /// is ungrouped - create a group named `new_name` containing both.
    /// Places `dragged` immediately after `target`. No-op (returns false) if
    /// a name is missing, they match, or a needed `new_name` is empty.
    pub fn group_sessions(
        &mut self,
        dragged: &str,
        target: &str,
        new_name: &str,
    ) -> Result<bool, SessionStoreError> {
        if dragged == target || !self.sessions.iter().any(|s| s.name == dragged) {
            return Ok(false);
        }
        let Some(target_index) = self.sessions.iter().position(|s| s.name == target) else {
            return Ok(false);
        };
        let group = match self.sessions[target_index].folder.clone() {
            Some(folder) if !folder.is_empty() => folder,
            _ => {
                let name = new_name.trim();
                if name.is_empty() {
                    return Ok(false);
                }
                self.sessions[target_index].folder = Some(name.to_string());
                name.to_string()
            }
        };
        let from = self
            .sessions
            .iter()
            .position(|s| s.name == dragged)
            .expect("dragged present");
        let mut session = self.sessions.remove(from);
        session.folder = Some(group);
        let target_index = self
            .sessions
            .iter()
            .position(|s| s.name == target)
            .expect("target present");
        self.sessions.insert(target_index + 1, session);
        self.save()?;
        Ok(true)
    }

    /// The distinct group (folder) names in use, sorted alphabetically.
    pub fn group_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .sessions
            .iter()
            .filter_map(|session| session.folder.clone())
            .filter(|folder| !folder.is_empty())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Move the session named `name` into group `folder` (an empty `folder`
    /// ungroups it). Persists and returns whether a session was updated.
    pub fn set_session_group(
        &mut self,
        name: &str,
        folder: &str,
    ) -> Result<bool, SessionStoreError> {
        let folder = folder.trim();
        let target = (!folder.is_empty()).then(|| folder.to_string());
        let Some(session) = self
            .sessions
            .iter_mut()
            .find(|session| session.name == name)
        else {
            return Ok(false);
        };
        if session.folder == target {
            return Ok(false);
        }
        session.folder = target;
        self.save()?;
        Ok(true)
    }

    /// Mark whether the session named `name` brings its tunnel up at
    /// launch. Persists and returns whether a session was updated; a session
    /// with no port forwards cannot be marked.
    pub fn set_tunnel_at_launch(
        &mut self,
        name: &str,
        at_launch: bool,
    ) -> Result<bool, SessionStoreError> {
        let Some(session) = self
            .sessions
            .iter_mut()
            .find(|session| session.name == name)
        else {
            return Ok(false);
        };
        let at_launch = at_launch && !session.port_forwards.is_empty();
        if session.start_tunnel_at_launch == at_launch {
            return Ok(false);
        }
        session.start_tunnel_at_launch = at_launch;
        self.save()?;
        Ok(true)
    }

    /// Move every session in group `from` to group `to` (an empty `to`
    /// ungroups them). Persists once and returns how many were moved.
    pub fn rename_group(&mut self, from: &str, to: &str) -> Result<usize, SessionStoreError> {
        let to = to.trim();
        let target = (!to.is_empty()).then(|| to.to_string());
        let mut moved = 0;
        for session in &mut self.sessions {
            if session.folder.as_deref() == Some(from) {
                session.folder = target.clone();
                moved += 1;
            }
        }
        if moved > 0 {
            self.save()?;
        }
        Ok(moved)
    }

    /// Merge already-parsed profiles by name (used by non-JSON importers
    /// such as `~/.ssh/config`): valid profiles with new names are added,
    /// profiles whose names already exist (or that fail validation) are
    /// skipped. Persists once and returns `(added, skipped)`.
    pub fn import_profiles(
        &mut self,
        profiles: impl IntoIterator<Item = SessionProfile>,
    ) -> Result<(usize, usize), SessionStoreError> {
        let mut added = 0;
        let mut skipped = 0;
        for profile in profiles {
            if profile.validate().is_err() || self.find(&profile.name).is_some() {
                skipped += 1;
            } else {
                self.sessions.push(profile);
                added += 1;
            }
        }
        if added > 0 {
            self.save()?;
        }
        Ok((added, skipped))
    }

    /// Write all sessions to disk atomically (temp file + rename).
    pub fn save(&self) -> Result<(), SessionStoreError> {
        let json =
            serde_json::to_string_pretty(&self.sessions).map_err(SessionStoreError::Parse)?;
        write_private_atomic(&self.path, json.as_bytes())?;
        Ok(())
    }
}
