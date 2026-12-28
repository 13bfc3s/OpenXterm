//! Persisted workspace layout (`workspace.json` in the OpenXterm config
//! directory): which terminal tabs were open when the app last exited,
//! recorded as non-secret metadata (tab kind plus session/profile name)
//! so the layout can be reopened on demand. No credentials, hosts, or
//! terminal contents are ever written here.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const WORKSPACE_FILE_NAME: &str = "workspace.json";

/// How a terminal tab was opened, with just enough metadata to reopen it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TabOrigin {
    /// A local shell tab, optionally launched through a terminal profile.
    Local { profile: Option<String> },
    /// An SSH terminal for a saved session, referenced by name.
    Session { name: String },
    /// An interactive SFTP terminal for a saved session.
    Sftp { name: String },
}

/// How panes are arranged inside a restorable terminal tab.
///
/// The variant names and the words on the wire deliberately disagree. A split
/// was a *direction* when this file format was written — panes went right, or
/// they went down — and every workspace.json in existence spells it that way.
/// A grid has no side, so the runtime concept became an orientation and
/// "right"/"down" became "columns"/"rows", which is what they always meant.
///
/// Renaming the wire words too would cost more than it buys: [`WorkspaceState::load`]
/// falls back to an *empty* workspace on any parse error, so one unreadable
/// variant loses every tab silently rather than the one it could not read.
/// Keeping the old spellings primary means a file this version writes still
/// loads in one that predates the rename, unless it actually contains a grid —
/// which is new information no older version could have restored anyway. The
/// new spellings are accepted as aliases so the choice can be revisited without
/// stranding files written in between.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceSplitOrientation {
    #[default]
    #[serde(rename = "right", alias = "columns")]
    Columns,
    #[serde(rename = "down", alias = "rows")]
    Rows,
    Grid,
}

/// Secret-free pane topology for one restorable terminal tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceTabLayout {
    pub panes: Vec<TabOrigin>,
    pub active_pane: usize,
    pub split_direction: WorkspaceSplitOrientation,
}

impl Default for WorkspaceTabLayout {
    fn default() -> Self {
        Self {
            panes: Vec::new(),
            active_pane: 0,
            split_direction: WorkspaceSplitOrientation::Columns,
        }
    }
}

impl WorkspaceTabLayout {
    pub fn active_pane_index(&self) -> usize {
        self.active_pane.min(self.panes.len().saturating_sub(1))
    }
}

/// A terminal that was open, named so that a pane can refer to it.
///
/// Terminals are written once and referred to by id, rather than a spawn
/// recipe being written into every place a terminal appears. That is forced by
/// what a pane became: a viewport, not an owner. Two panes naming the same
/// recipe used to mean two shells on restore; naming the same id means the
/// model's own invariant — a terminal is a tab, or one pane, never both — is
/// something the file can express rather than something restore has to hope for.
///
/// The id is the saved run's `TerminalId`. It is meaningless across runs and is
/// re-allocated on restore; it exists to join the panes to the terminals inside
/// one file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTerminal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_id: Option<u64>,
    pub id: u64,
    #[serde(flatten)]
    pub origin: TabOrigin,
}

/// One pane of a saved split: what it showed, and whether it was excluded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspacePane {
    /// The terminal this pane showed, or `None` for a blank cell. A grid keeps
    /// its shape across a restart only if the blanks are written down.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub broadcast_excluded: bool,
}

/// One entry of the saved tab strip, in strip order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkspaceTab {
    /// A terminal shown full-bleed.
    Terminal { terminal: u64 },
    /// A layout of viewports, owning no terminal of its own.
    Split {
        orientation: WorkspaceSplitOrientation,
        panes: Vec<WorkspacePane>,
        #[serde(default)]
        active_pane: usize,
        /// Each pane's share of the split axis. Empty means "share evenly",
        /// which is what a migrated file and a freshly opened split both want.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fractions: Vec<f32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        broadcast: bool,
    },
}

/// The set of restorable tabs from the last run, in tab order.
///
/// Three generations of the format live here at once, and every one of them
/// still loads. That matters more than it looks: [`WorkspaceState::load`] falls
/// back to an *empty* workspace on any parse error, so a field this version
/// cannot read costs the user every tab rather than the one it could not read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceState {
    /// Legacy single-pane tab list, retained for backward compatibility.
    pub tabs: Vec<TabOrigin>,
    /// Pane topology as one spawn recipe per pane, written before terminals
    /// outlived the panes showing them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<WorkspaceTabLayout>,
    /// The terminals that were open, once each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<WorkspaceTerminal>,
    /// The tab strip, referring to those terminals by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<WorkspaceTab>,
}

/// Resolve the workspace file path from the environment, mirroring the
/// preferences lookup order.
pub fn default_workspace_path() -> Option<PathBuf> {
    crate::ui_prefs::config_file_path(WORKSPACE_FILE_NAME)
}

impl WorkspaceState {
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty() && self.layouts.is_empty() && self.views.is_empty()
    }

    /// Return full layouts when available, or promote each legacy tab to
    /// a single-pane layout for backward-compatible restore.
    pub fn effective_layouts(&self) -> Vec<WorkspaceTabLayout> {
        if !self.layouts.is_empty() {
            return self.layouts.clone();
        }
        self.tabs
            .iter()
            .cloned()
            .map(|origin| WorkspaceTabLayout {
                panes: vec![origin],
                ..WorkspaceTabLayout::default()
            })
            .collect()
    }

    /// Load the last saved workspace, falling back to an empty one on any
    /// problem (missing file, unreadable JSON, no config directory).
    pub fn load() -> Self {
        default_workspace_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|contents| serde_json::from_str(&contents).ok())
            .unwrap_or_default()
    }

    /// Persist atomically (temp file + rename), mirroring the preferences
    /// store. A missing config directory environment is not an error.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = default_workspace_path() else {
            return Ok(());
        };
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::secure_storage::write_private_atomic(&path, json.as_bytes())
    }
}
