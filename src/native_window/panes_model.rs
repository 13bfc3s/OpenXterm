//! Terminal store, panes, tabs and the pane divider.

use super::*;

/// A terminal and the facts that describe the process rather than the slot
/// showing it.
pub(super) struct TerminalEntry {
    pub recovery: Option<crate::persistent_shell::Session>,
    pub(super) terminal: EmbeddedTerminal,
    /// Runtime protocol identity. Describes the process, not the slot showing
    /// it — which is why it stopped being a vector indexed by pane.
    pub(super) kind: TabKind,
    /// How the terminal was opened, when that is restorable across runs.
    pub(super) origin: Option<crate::workspace_state::TabOrigin>,
    /// The command it was started with, for restarting a finished terminal
    /// that has no `origin` to reopen it from.
    pub(super) launch: Option<TerminalLaunch>,
}

/// A quit waiting on the user's answer.
pub(super) struct PendingQuit {
    pub(super) prompt: crate::controllers::quit_guard::QuitPrompt,
    pub(super) stop_asking: bool,
}

/// What a terminal was spawned with: enough to spawn it again.
#[derive(Clone)]
pub(super) struct TerminalLaunch {
    pub(super) title: String,
    pub(super) argv: Vec<String>,
    pub(super) envs: Vec<(String, String)>,
    pub(super) cwd: Option<String>,
}

/// Every live terminal, owned here rather than by the panes that show them.
///
/// A pane used to hold its `EmbeddedTerminal` by value, so removing the pane
/// dropped the terminal and `Drop` killed the child. Ownership lives here now,
/// which is what lets a pane stop showing a terminal without ending it — and
/// what will let one terminal be shown from somewhere other than the tab that
/// spawned it.
///
/// This is the shell's, not a controller's: it owns ptys and child processes,
/// and that is IO. The decisions about ids and reachability are in
/// `controllers::terminal_store`, which this defers to.
#[derive(Default)]
pub(super) struct TerminalStore {
    pub(super) entries: std::collections::BTreeMap<TerminalId, TerminalEntry>,
    pub(super) ids: TerminalIdAllocator,
}

impl TerminalStore {
    /// Take ownership of a terminal and hand back the id that now names it.
    pub(super) fn insert(
        &mut self,
        terminal: EmbeddedTerminal,
        kind: TabKind,
        origin: Option<crate::workspace_state::TabOrigin>,
    ) -> TerminalId {
        let id = self.ids.allocate();
        self.entries.insert(
            id,
            TerminalEntry {
                terminal,
                kind,
                origin,
                launch: None,
                recovery: None,
            },
        );
        id
    }

    /// What protocol this terminal speaks, for the tab badge.
    pub(super) fn kind(&self, id: TerminalId) -> TabKind {
        self.entries
            .get(&id)
            .map_or(TabKind::Terminal, |entry| entry.kind)
    }

    pub(super) fn origin(&self, id: TerminalId) -> Option<&crate::workspace_state::TabOrigin> {
        self.entries
            .get(&id)
            .and_then(|entry| entry.origin.as_ref())
    }

    pub(super) fn launch(&self, id: TerminalId) -> Option<&TerminalLaunch> {
        self.entries
            .get(&id)
            .and_then(|entry| entry.launch.as_ref())
    }

    pub(super) fn set_launch(&mut self, id: TerminalId, launch: TerminalLaunch) {
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.launch = Some(launch);
        }
    }

    /// Forget a terminal's saved-session binding, without forgetting the
    /// terminal. Used when the session it names is renamed or deleted.
    pub(super) fn clear_origin(&mut self, id: TerminalId) {
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.origin = None;
        }
    }

    /// One origin per pane of `panes`, in pane order — the shape the workspace
    /// snapshot and the pane-origin controllers still speak in.
    pub(super) fn origins_for(
        &self,
        panes: &[TerminalId],
    ) -> Vec<Option<crate::workspace_state::TabOrigin>> {
        panes.iter().map(|id| self.origin(*id).cloned()).collect()
    }

    pub(super) fn get(&self, id: TerminalId) -> Option<&EmbeddedTerminal> {
        self.entries.get(&id).map(|entry| &entry.terminal)
    }

    pub(super) fn get_mut(&mut self, id: TerminalId) -> Option<&mut EmbeddedTerminal> {
        self.entries.get_mut(&id).map(|entry| &mut entry.terminal)
    }

    /// Drop a terminal, killing its child. The only path that ends a process:
    /// every other removal unbinds a slot and leaves the terminal here.
    pub(super) fn remove(&mut self, id: TerminalId) -> Option<EmbeddedTerminal> {
        let entry = self.entries.remove(&id)?;
        if let Some(session) = entry.recovery {
            session.close();
        }
        Some(entry.terminal)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (TerminalId, &EmbeddedTerminal)> {
        self.entries
            .iter()
            .map(|(id, entry)| (*id, &entry.terminal))
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = (TerminalId, &mut EmbeddedTerminal)> {
        self.entries
            .iter_mut()
            .map(|(id, entry)| (*id, &mut entry.terminal))
    }
}

/// One cell of a split tab's layout: what it shows, and whether a broadcast
/// from that tab skips it.
///
/// Exclusion travels *with* the pane rather than in a vector beside it. Every
/// pane-indexed vector has to be remapped in step at each insert, remove and
/// move, and an edit that updates some and not others compiles and draws and
/// is silently wrong — the class of bug `controllers::pane_layout` exists to
/// prevent, and one fewer parallel vector is one fewer way into it.
///
/// It also travels with the pane rather than the terminal, which is where it
/// used to live. The feature asks to exclude *panes*; and a terminal that goes
/// back to the strip and is later bound into some other layout should not
/// still be carrying a decision the user made about a slot it has left.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Pane {
    pub(super) bound: Option<TerminalId>,
    pub(super) broadcast_excluded: bool,
}

impl Pane {
    /// A slot with nothing in it. What (+) adds and what the X leaves behind.
    pub(super) const fn blank() -> Self {
        Self {
            bound: None,
            broadcast_excluded: false,
        }
    }

    /// A pane showing `terminal`, included in broadcast until told otherwise.
    pub(super) const fn showing(terminal: TerminalId) -> Self {
        Self {
            bound: Some(terminal),
            broadcast_excluded: false,
        }
    }

    /// What the fan-out rule needs to see. Pairs rather than this type so
    /// `controllers::broadcast_targets` names none of the shell's types.
    pub(super) const fn broadcast_slot(&self) -> (Option<TerminalId>, bool) {
        (self.bound, self.broadcast_excluded)
    }
}

/// One terminal tab holding one or more panes in a shared split direction.
pub(super) struct TerminalTab {
    /// What each pane shows. `None` is a blank pane — a slot in the layout
    /// with no terminal bound to it, which grid orientation needs when the
    /// pane count does not fill the grid.
    pub(super) panes: Vec<Pane>,
    pub(super) active_pane: usize,
    pub(super) orientation: SplitOrientation,
    /// Each pane's share of the split axis (same length as `panes`,
    /// summing to 1.0), adjusted by dragging the dividers between panes.
    pub(super) split_fractions: Vec<f32>,
    /// While true, only the focused pane of a multi-pane tab is rendered,
    /// tmux-zoom style; the split layout is untouched underneath.
    pub(super) maximized: bool,
    /// Output generation last seen while this tab was active; a
    /// background tab whose panes have produced more output shows an
    /// activity indicator (tmux monitor-activity style).
    pub(super) seen_output: u64,
    /// User-chosen tab title overriding the pane's own title.
    pub(super) custom_title: Option<String>,
    /// Terminal profile applied to this tab's appearance, if any.
    pub(super) profile: Option<String>,
    /// Whether typed input, pastes and snippets go to every bound,
    /// non-excluded pane of this tab rather than to the focused one alone.
    ///
    /// Per tab, not per application. A split tab is already a set of sessions
    /// deliberately arranged together, which is exactly the set a broadcast
    /// wants to address — so "broadcast to everything" stops being a mode and
    /// becomes a layout with the sessions bound into it.
    pub(super) broadcast: bool,
    /// A split tab is a layout of viewports and owns no terminal of its own:
    /// its panes name terminals that would otherwise be tabs in the strip.
    /// A session tab is the opposite — one terminal, shown full-bleed.
    pub(super) is_split: bool,
}

impl TerminalTab {
    pub(super) fn new(terminal: TerminalId) -> Self {
        Self {
            panes: vec![Pane::showing(terminal)],
            active_pane: 0,
            orientation: SplitOrientation::Columns,
            split_fractions: vec![1.0],
            maximized: false,
            seen_output: 0,
            custom_title: None,
            profile: None,
            broadcast: false,
            is_split: false,
        }
    }

    /// An empty split tab: `panes` blank cells in `orientation`, owning nothing.
    ///
    /// It starts blank on purpose. Splitting no longer spawns a shell — the
    /// panes are filled by picking terminals that already exist, which is what
    /// makes the tab strip and the splits a partition rather than two places
    /// the same session can be.
    pub(super) fn new_split(orientation: SplitOrientation, panes: usize) -> Self {
        let panes = pane_count_for(orientation, panes);
        Self {
            panes: vec![Pane::blank(); panes],
            active_pane: 0,
            orientation,
            split_fractions: equal_split_fractions(panes),
            maximized: false,
            seen_output: 0,
            custom_title: None,
            profile: None,
            broadcast: false,
            is_split: true,
        }
    }

    pub(super) fn active_pane_index(&self) -> usize {
        self.active_pane.min(self.panes.len().saturating_sub(1))
    }

    /// The terminal the tab's focused pane names, if the tab has any panes.
    ///
    /// Returns an id, not a terminal: resolving it needs the store, which the
    /// tab does not and should not hold.
    pub(super) fn active_terminal(&self) -> Option<TerminalId> {
        self.panes
            .get(self.active_pane_index())
            .and_then(|pane| pane.bound)
    }

    /// The terminals this tab's panes name, skipping blank panes.
    ///
    /// Most callers want this rather than `panes`: they are asking about
    /// processes, and a blank pane has none.
    pub(super) fn bound(&self) -> Vec<TerminalId> {
        self.panes.iter().filter_map(|pane| pane.bound).collect()
    }

    /// The strip label. Takes the store because the title belongs to the
    /// terminal, which the tab now only names.
    pub(super) fn tab_label(&self, terminals: &TerminalStore) -> String {
        let title = match &self.custom_title {
            Some(custom) => custom.clone(),
            // A split tab owns no terminal, so nothing can name it after one.
            None if self.is_split => "Split".to_string(),
            None => self
                .active_terminal()
                .and_then(|id| terminals.get(id))
                .map_or_else(String::new, EmbeddedTerminal::display_title),
        };
        tab_label_text(&title, self.panes.len())
    }
}

pub fn pane_size_for_split(
    orientation: SplitOrientation,
    available: eframe::egui::Vec2,
    pane_count: usize,
) -> eframe::egui::Vec2 {
    let panes = pane_count.max(1);
    let divisor = panes as f32;
    match orientation {
        SplitOrientation::Columns => eframe::egui::vec2(available.x / divisor, available.y),
        SplitOrientation::Rows => eframe::egui::vec2(available.x, available.y / divisor),
        // A grid divides both axes, so its cell is smaller than either
        // one-axis answer for the same count — which is the whole reason the
        // size has to ask the orientation rather than assume an axis.
        SplitOrientation::Grid => {
            let (rows, columns) = grid_dims(panes);
            eframe::egui::vec2(available.x / columns as f32, available.y / rows as f32)
        }
    }
}

/// Thickness in points of the draggable divider between split panes.
pub const PANE_DIVIDER_THICKNESS: f32 = 6.0;

/// Draw one divider between two split panes and report interaction as
/// (drag delta in points along the split axis, double-clicked-to-reset).
/// A locked divider is still drawn but ignores the mouse.
pub(super) fn pane_divider(
    ui: &mut eframe::egui::Ui,
    size: eframe::egui::Vec2,
    orientation: SplitOrientation,
    locked: bool,
) -> (Option<f32>, bool) {
    use eframe::egui::{CursorIcon, Sense};

    let sense = if locked {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let stroke = if !locked && (response.hovered() || response.dragged()) {
        ui.visuals().widgets.hovered.fg_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    match orientation {
        SplitOrientation::Columns => {
            ui.painter().vline(rect.center().x, rect.y_range(), stroke);
        }
        SplitOrientation::Rows => {
            ui.painter().hline(rect.x_range(), rect.center().y, stroke);
        }
        // A grid has no dividers: its cells are equal by construction and
        // there is no single axis for a drag to redistribute. The draw path
        // never calls this with Grid; painting nothing is what that means.
        SplitOrientation::Grid => {}
    }
    if locked {
        return (None, false);
    }
    let response = response
        .on_hover_cursor(match orientation {
            SplitOrientation::Columns => CursorIcon::ResizeHorizontal,
            SplitOrientation::Rows => CursorIcon::ResizeVertical,
            SplitOrientation::Grid => CursorIcon::Default,
        })
        .on_hover_text("Drag to resize; double-click for equal panes");
    if response.double_clicked() {
        return (None, true);
    }
    let delta = match orientation {
        SplitOrientation::Columns => response.drag_delta().x,
        SplitOrientation::Rows => response.drag_delta().y,
        SplitOrientation::Grid => 0.0,
    };
    let delta = (response.dragged() && delta != 0.0).then_some(delta);
    (delta, false)
}
