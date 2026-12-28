//! Reading a saved workspace, whichever generation wrote it.
//!
//! The file has been three shapes. `tabs` was a flat list of spawn recipes,
//! one per tab. `layouts` added panes, still as recipes: one per *pane*, which
//! is exactly what a pane was then — a thing that owned a process. `views` plus
//! `terminals` is the shape the rest of this feature forced, because a pane
//! became a viewport: the terminals are written once and the panes name them.
//!
//! All three still load, and that is not politeness. `WorkspaceState::load`
//! falls back to an *empty* workspace on any parse or shape error, so a
//! generation this code cannot read costs the user every tab rather than the
//! one it could not read. Promotion happens here, in one place, so the restore
//! path sees a single shape and the older ones are a fact about the file rather
//! than a branch in the shell.
//!
//! What promotion cannot invent, it leaves out: an older file records no
//! blanks, no dragged fractions and no broadcast state, because those concepts
//! did not exist when it was written. It restores as what it meant at the time.

use crate::workspace_state::{
    TabOrigin, WorkspacePane, WorkspaceState, WorkspaceTab, WorkspaceTerminal,
};

/// A saved workspace in the one shape the restore path reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RestorePlan {
    /// Every terminal to reopen, once each, in the order they were saved.
    pub terminals: Vec<WorkspaceTerminal>,
    /// The tab strip, referring to those terminals by their saved id.
    pub views: Vec<WorkspaceTab>,
}

impl RestorePlan {
    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// How many tabs a restore will try to open. What the progress notice counts.
    pub fn tab_count(&self) -> usize {
        self.views.len()
    }
}

/// Read `state` as a [`RestorePlan`], promoting whichever generation wrote it.
///
/// Newest wins: a file carrying `views` is read as written and the legacy
/// fields are ignored, because a version that writes `views` also writes the
/// legacy ones for older builds to find, and those are the lossy copy.
pub fn restore_plan(state: &WorkspaceState) -> RestorePlan {
    if !state.views.is_empty() {
        return RestorePlan {
            terminals: state.terminals.clone(),
            views: state.views.clone(),
        };
    }
    if !state.layouts.is_empty() {
        return promote_layouts(state);
    }
    promote_tabs(&state.tabs)
}

/// `tabs`: one recipe per tab, one terminal each.
fn promote_tabs(tabs: &[TabOrigin]) -> RestorePlan {
    let mut plan = RestorePlan::default();
    for (index, origin) in tabs.iter().enumerate() {
        let id = index as u64;
        plan.terminals.push(WorkspaceTerminal {
            recovery_id: None,
            id,
            origin: origin.clone(),
        });
        plan.views.push(WorkspaceTab::Terminal { terminal: id });
    }
    plan
}

/// `layouts`: one recipe per pane.
///
/// A one-pane layout was a terminal shown full-bleed, and becomes one. A
/// multi-pane layout was several panes sharing an axis, which is what a split
/// tab is now — so it becomes one, and the direction it recorded is the
/// orientation. Every pane of an older file was bound to something (a blank
/// pane could not be expressed), so no blanks appear and no exclusions do
/// either; broadcast was a global mode and belonged to no tab, so it restores
/// off.
fn promote_layouts(state: &WorkspaceState) -> RestorePlan {
    let mut plan = RestorePlan::default();
    let mut next_id = 0u64;
    for layout in &state.layouts {
        if layout.panes.is_empty() {
            continue;
        }
        let first = next_id;
        for origin in &layout.panes {
            plan.terminals.push(WorkspaceTerminal {
                recovery_id: None,
                id: next_id,
                origin: origin.clone(),
            });
            next_id += 1;
        }
        if layout.panes.len() == 1 {
            plan.views.push(WorkspaceTab::Terminal { terminal: first });
            continue;
        }
        plan.views.push(WorkspaceTab::Split {
            orientation: layout.split_direction,
            panes: (first..next_id)
                .map(|id| WorkspacePane {
                    terminal: Some(id),
                    broadcast_excluded: false,
                })
                .collect(),
            active_pane: layout.active_pane_index(),
            // Nothing recorded the dragged sizes, so the panes share evenly —
            // which is what they did before this field existed.
            fractions: Vec::new(),
            broadcast: false,
        });
    }
    plan
}

/// Where each saved pane's terminal ended up, given which saved ids actually
/// reopened.
///
/// A terminal can fail to reopen — its session was deleted, its profile is
/// gone, the shell is not there any more. Under the old format that dropped a
/// *pane*, and every pane after it shifted; the tab came back a different
/// shape. A pane is a slot now, so the answer is a **blank pane in the same
/// place**: the grid keeps its shape, and what is missing is visible rather
/// than silently closed up.
pub fn bound_pane<T: Copy>(
    pane: &WorkspacePane,
    reopened: &impl Fn(u64) -> Option<T>,
) -> Option<T> {
    pane.terminal.and_then(reopened)
}

/// How many of `panes` name a terminal that did not reopen.
///
/// What the "restored N of M" notice counts. A pane that was saved blank is
/// not a loss — it came back exactly as saved.
pub fn lost_panes<T: Copy>(panes: &[WorkspacePane], reopened: &impl Fn(u64) -> Option<T>) -> usize {
    panes
        .iter()
        .filter(|pane| pane.terminal.is_some() && bound_pane(pane, reopened).is_none())
        .count()
}

/// Which pane a restored split should focus.
///
/// The saved index, clamped — a pane cannot be focused past the end of the
/// layout, and unlike the old path there is nothing to renumber: panes keep
/// their positions whether or not their terminals came back.
pub fn restored_active_pane(saved: usize, pane_count: usize) -> usize {
    saved.min(pane_count.saturating_sub(1))
}

/// Whether a restored split is worth keeping.
///
/// A layout whose every pane came back blank is not a layout the user
/// arranged; it is the shape of what used to be there. Restoring it would
/// offer an empty grid in place of the sessions it promised.
pub fn split_is_worth_keeping<T: Copy>(
    panes: &[WorkspacePane],
    reopened: &impl Fn(u64) -> Option<T>,
) -> bool {
    panes
        .iter()
        .any(|pane| bound_pane(pane, reopened).is_some())
}
