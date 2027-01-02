//! Restoring and snapshotting the workspace.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn restore_workspace_origin(
        &mut self,
        origin: crate::workspace_state::TabOrigin,
    ) -> Option<TerminalTab> {
        self.restore_with_recovery(origin, None)
    }

    fn restore_with_recovery(
        &mut self,
        origin: crate::workspace_state::TabOrigin,
        recovery_id: Option<u64>,
    ) -> Option<TerminalTab> {
        use crate::workspace_state::TabOrigin;

        let before = self.terminal_tabs.len();
        self.notices.acknowledge_all();
        match origin {
            TabOrigin::Local { profile } => self.open_recoverable_local(profile, recovery_id),
            TabOrigin::Session { name } => self.open_session_terminal(&name),
            TabOrigin::Sftp { name } => self.open_sftp_terminal(&name),
        }
        (self.terminal_tabs.len() > before)
            .then(|| self.terminal_tabs.pop())
            .flatten()
    }

    /// Reopen the terminals and the tab strip recorded in the saved workspace.
    ///
    /// Terminals first, once each, then the strip that names them. That order
    /// is the change: the old path reopened one tab per saved *pane* and then
    /// merged them, because a pane owned its process. A pane names a terminal
    /// now, and two panes could name the same one — which the merge could not
    /// have expressed and this does not have to.
    ///
    /// A terminal that does not come back leaves its pane blank *in place*.
    /// The old path dropped the pane and shifted every one after it, so a tab
    /// returned a different shape than it was saved in; a grid would lose its
    /// geometry over a session that had been deleted.
    pub(super) fn restore_workspace(&mut self) {
        use crate::controllers::workspace_migration::{
            bound_pane, lost_panes, restored_active_pane, split_is_worth_keeping,
        };
        use crate::workspace_state::WorkspaceTab;

        if self.restore_has_to_wait() {
            self.notices
                .info("Your saved shells come back once the desktop's keyring is unlocked.");
            return;
        }
        let plan = self.persistence.terminal_workspace.take_restore_plan();
        let total = plan.tab_count();

        // Reopen each saved terminal once, keeping the map from its saved id
        // to the id it has in this run. Saved ids are meaningless across runs;
        // this is what joins the panes to what actually came back.
        let mut reopened: std::collections::BTreeMap<u64, TerminalId> =
            std::collections::BTreeMap::new();
        for saved in plan.terminals {
            if let Some(tab) = self.restore_with_recovery(saved.origin, saved.recovery_id) {
                if let Some(id) = tab.active_terminal() {
                    reopened.insert(saved.id, id);
                }
            }
        }
        let resolve = |saved: u64| reopened.get(&saved).copied();

        let mut skipped_tabs = 0;
        let mut skipped_panes = 0;
        for view in plan.views {
            match view {
                WorkspaceTab::Terminal { terminal } => match resolve(terminal) {
                    Some(id) => {
                        self.terminal_tabs.push(TerminalTab::new(id));
                        self.active_tab = TabView::Terminal(self.terminal_tabs.len() - 1);
                    }
                    None => skipped_tabs += 1,
                },
                WorkspaceTab::Split {
                    orientation,
                    panes,
                    active_pane,
                    fractions,
                    broadcast,
                } => {
                    skipped_panes += lost_panes(&panes, &resolve);
                    if !split_is_worth_keeping(&panes, &resolve) {
                        skipped_tabs += 1;
                        continue;
                    }
                    let mut tab = TerminalTab::new_split(
                        split_direction_from_workspace(orientation),
                        panes.len(),
                    );
                    for (slot, saved) in tab.panes.iter_mut().zip(&panes) {
                        slot.bound = bound_pane(saved, &resolve);
                        slot.broadcast_excluded = saved.broadcast_excluded;
                    }
                    tab.active_pane = restored_active_pane(active_pane, tab.panes.len());
                    tab.broadcast = broadcast;
                    // A file that recorded no sizes, or sizes that no longer
                    // match the pane count, gets an even share — the same
                    // guard the draw path applies, made true in the state
                    // rather than laundered on the way to the screen.
                    if fractions.len() == tab.panes.len() {
                        tab.split_fractions = fractions;
                    }
                    self.terminal_tabs.push(tab);
                    self.active_tab = TabView::Terminal(self.terminal_tabs.len() - 1);
                }
            }
        }
        // Terminals that reopened but that no view claimed would be reachable
        // from nowhere. That cannot happen from a file this version wrote, and
        // a hand-edited one should not leak processes.
        let claimed: std::collections::BTreeSet<TerminalId> = self
            .terminal_tabs
            .iter()
            .flat_map(TerminalTab::bound)
            .collect();
        for id in reopened.values().copied() {
            if !claimed.contains(&id) {
                self.terminals.remove(id);
            }
        }
        if (skipped_tabs + skipped_panes) > 0 {
            self.notices.warn(format!(
                "restored {} of {total} tabs; skipped {skipped_tabs} tabs \
                 and {skipped_panes} panes",
                total - skipped_tabs
            ));
        }
    }

    /// The restorable state of the currently open tabs, in strip order.
    ///
    /// Written in three generations at once. `views` plus `terminals` is what
    /// this version reads; `layouts` and `tabs` are there so a version that
    /// predates this one still finds a workspace rather than an empty file —
    /// `WorkspaceState::load` falls back to empty on any shape it cannot read,
    /// so the cost of leaving them out is every tab, not just the new fields.
    /// They are the lossy copy: they can say nothing about blank panes, about
    /// which terminal a pane shows, or about broadcast.
    pub(super) fn workspace_snapshot(&self) -> crate::workspace_state::WorkspaceState {
        use crate::workspace_state::{WorkspacePane, WorkspaceTab, WorkspaceTerminal};

        // Each terminal once, under its own id, and only those a pane or a tab
        // actually shows — a terminal nothing points at is not restorable
        // state, it is a leak this would preserve.
        let mut terminals = Vec::new();
        for tab in &self.terminal_tabs {
            for id in tab.bound() {
                if terminals
                    .iter()
                    .any(|t: &WorkspaceTerminal| t.id == id.get())
                {
                    continue;
                }
                if let Some(origin) = self.terminals.origin(id) {
                    terminals.push(WorkspaceTerminal {
                        recovery_id: self
                            .terminals
                            .entries
                            .get(&id)
                            .and_then(|e| e.terminal.recovery_id()),
                        id: id.get(),
                        origin: origin.clone(),
                    });
                }
            }
        }
        let saved = |id: TerminalId| terminals.iter().any(|t| t.id == id.get()).then(|| id.get());

        let views =
            self.terminal_tabs
                .iter()
                .filter_map(|tab| {
                    if tab.is_split {
                        let panes: Vec<WorkspacePane> = tab
                            .panes
                            .iter()
                            .map(|pane| WorkspacePane {
                                terminal: pane.bound.and_then(saved),
                                broadcast_excluded: pane.broadcast_excluded,
                            })
                            .collect();
                        // A layout with nothing in it says nothing worth saying.
                        panes.iter().any(|pane| pane.terminal.is_some()).then(|| {
                            WorkspaceTab::Split {
                                orientation: split_direction_to_workspace(tab.orientation),
                                active_pane: tab.active_pane_index(),
                                fractions: tab.split_fractions.clone(),
                                broadcast: tab.broadcast,
                                panes,
                            }
                        })
                    } else {
                        tab.active_terminal()
                            .and_then(saved)
                            .map(|terminal| WorkspaceTab::Terminal { terminal })
                    }
                })
                .collect();

        let layouts: Vec<_> = self
            .terminal_tabs
            .iter()
            .filter_map(|tab| {
                workspace_tab_layout(
                    &self.terminals.origins_for(&tab.bound()),
                    tab.active_pane,
                    tab.orientation,
                )
            })
            .collect();
        let tabs = layouts
            .iter()
            .filter_map(|layout| layout.panes.first().cloned())
            .collect();
        crate::workspace_state::WorkspaceState {
            tabs,
            layouts,
            terminals,
            views,
        }
    }

    /// Reattach a recents row. `restore_workspace_origin` pops the tab it
    /// created so the caller can fold it into a multi-pane layout; here the new
    /// tab should simply stay open, so the pop is put back.
    pub(super) fn restore_workspace_origin_in_place(
        &mut self,
        origin: crate::workspace_state::TabOrigin,
    ) {
        if let Some(tab) = self.restore_workspace_origin(origin) {
            self.terminal_tabs.push(tab);
            self.active_tab = TabView::Terminal(self.terminal_tabs.len() - 1);
        }
    }
}
