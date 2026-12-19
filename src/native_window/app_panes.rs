//! Split tabs, panes and tab lifecycle.

use super::*;

impl NativeWorkstationApp {
    /// Add a local-shell pane in the requested direction.
    /// Open a new split tab in `direction` and select it.
    ///
    /// Splitting used to mean "spawn a local shell into this tab". It means
    /// "make a layout" now: the tab arrives with blank panes, and a pane is
    /// filled by picking a terminal that already exists. That is what keeps
    /// the strip and the splits a partition — a terminal is a tab, or it is
    /// one pane, and never both, because a pty has one size and two viewports
    /// would renegotiate it against each other every frame.
    pub(super) fn open_split_tab(&mut self, orientation: SplitOrientation) {
        self.remember_split_orientation(orientation);
        self.terminal_tabs
            .push(TerminalTab::new_split(orientation, DEFAULT_SPLIT_PANES));
        self.active_tab = TabView::Terminal(self.terminal_tabs.len() - 1);
        self.notices.acknowledge_all();
    }

    /// What is showing, as a split sees it.
    fn split_from(&self) -> SplitFrom {
        match self.active_tab {
            TabView::Terminal(index) => match self.terminal_tabs.get(index) {
                Some(tab) if tab.is_split => SplitFrom::Split {
                    orientation: tab.orientation,
                    panes: tab.panes.len(),
                },
                Some(_) => SplitFrom::Terminal,
                None => SplitFrom::Nothing,
            },
            _ => SplitFrom::Nothing,
        }
    }

    /// Split once: the Split button, Ctrl+Shift+D and Ctrl+Shift+E. See
    /// [`split_once`].
    pub(super) fn split_here(&mut self, orientation: SplitOrientation) {
        let plan = split_once(self.split_from(), orientation);
        self.carry_out_split(plan);
    }

    /// Apply a layout from the Split menu. See [`split_into`].
    pub(super) fn split_into_preset(&mut self, preset: SplitPreset) {
        let plan = split_into(self.split_from(), preset);
        self.carry_out_split(plan);
    }

    /// Carry out a split, then give every blank pane a local shell.
    ///
    /// Splitting used to open a tab of blank panes and leave the terminal you
    /// were in behind as its own tab; four local panes took eleven clicks.
    /// Now the terminal you were in moves into the first pane, the rest start
    /// working shells, and the first new one has focus. An empty layout to
    /// fill by hand is still [`Self::open_split_tab`].
    fn carry_out_split(&mut self, plan: SplitPlan) {
        if let Some(split) = self.lay_out_split(plan) {
            self.fill_blank_panes(split);
            self.notices.acknowledge_all();
        }
    }

    /// Open saved session `name` in a new pane beside what is showing: the
    /// session menu's "Connect in split". The split is the one-click Split's,
    /// in the remembered orientation, except that a remembered grid becomes
    /// side by side: the point is one new pane, and a fresh grid would start
    /// two shells nobody asked for. An existing split grows as Split grows it.
    /// The session takes the first new pane and has focus; any other new pane
    /// gets a local shell as usual.
    ///
    /// When the split has no room (it is already at its pane limit) or the
    /// session does not start, nothing is laid out for it: it opens as a tab,
    /// or reports its error, the way plain Connect does.
    pub(super) fn connect_in_split(&mut self, name: &str) {
        if self.model.session(name).is_none() {
            // Plain Connect reports the missing session; no layout for it.
            self.open_session_terminal(name);
            return;
        }
        let orientation = match split_direction_from_workspace(self.prefs.split_orientation) {
            SplitOrientation::Grid => SplitOrientation::Columns,
            other => other,
        };
        let plan = split_once(self.split_from(), orientation);
        let blank_before = self.blank_panes_of_active();
        let Some(split) = self.lay_out_split(plan) else {
            self.open_session_terminal(name);
            return;
        };
        let pane = self.terminal_tabs.get(split).and_then(|tab| {
            (0..tab.panes.len())
                .find(|pane| tab.panes[*pane].bound.is_none() && !blank_before.contains(pane))
        });
        let Some(pane) = pane else {
            self.open_session_terminal(name);
            return;
        };
        let before = self.terminal_tabs.len();
        self.open_session_terminal(name);
        if self.terminal_tabs.len() != before + 1 {
            return;
        }
        // Bound before the shells start, so `split` keeps its index: every
        // new terminal arrives as the last tab, after it.
        self.bind_pane(split, pane, before);
        self.fill_blank_panes(split);
        if let Some(tab) = self.terminal_tabs.get_mut(split) {
            tab.active_pane = pane;
        }
        self.notices.acknowledge_all();
    }

    /// The blank panes of the selected split, so a layout change can tell the
    /// panes it added from ones that were already waiting to be filled.
    fn blank_panes_of_active(&self) -> Vec<usize> {
        match self.active_tab {
            TabView::Terminal(index) => self
                .terminal_tabs
                .get(index)
                .filter(|tab| tab.is_split)
                .map(|tab| {
                    (0..tab.panes.len())
                        .filter(|pane| tab.panes[*pane].bound.is_none())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Make the layout `plan` asks for and return the split tab's index, with
    /// any new panes still blank. `None` when there is nothing to split.
    fn lay_out_split(&mut self, plan: SplitPlan) -> Option<usize> {
        let split = match plan {
            SplitPlan::NewTab {
                orientation,
                panes,
                with_current,
            } => {
                self.remember_split_orientation(orientation);
                let current = match self.active_tab {
                    TabView::Terminal(index) if with_current => Some(index),
                    _ => None,
                };
                self.terminal_tabs
                    .push(TerminalTab::new_split(orientation, panes));
                let mut split = self.terminal_tabs.len() - 1;
                self.active_tab = TabView::Terminal(split);
                if let Some(current) = current {
                    self.bind_pane(split, 0, current);
                    split = remapped_index_after_remove(split, current).unwrap_or(split);
                }
                split
            }
            SplitPlan::Grow { orientation, panes } => {
                let TabView::Terminal(index) = self.active_tab else {
                    return None;
                };
                let tab = self.terminal_tabs.get_mut(index)?;
                tab.orientation = orientation;
                while tab.panes.len() < panes {
                    let last = tab.panes.len().saturating_sub(1);
                    tab.panes.push(Pane::blank());
                    tab.split_fractions = split_fractions_after_insert(&tab.split_fractions, last);
                }
                if tab.split_fractions.len() != tab.panes.len() {
                    tab.split_fractions = equal_split_fractions(tab.panes.len());
                }
                tab.maximized = false;
                self.remember_split_orientation(orientation);
                index
            }
        };
        Some(split)
    }

    /// Start a local shell in every blank pane of split tab `split`, and focus
    /// the first of them.
    fn fill_blank_panes(&mut self, split: usize) {
        let blank: Vec<usize> = self
            .terminal_tabs
            .get(split)
            .map(|tab| {
                (0..tab.panes.len())
                    .filter(|pane| tab.panes[*pane].bound.is_none())
                    .collect()
            })
            .unwrap_or_default();
        for pane in &blank {
            // Each shell arrives as the last tab and is claimed at once, so
            // `split`, which is before it, keeps its index.
            self.open_local_terminal_in_pane(split, *pane);
        }
        if let Some(tab) = self.terminal_tabs.get_mut(split) {
            if let Some(first) = blank.first() {
                tab.active_pane = *first;
            }
        }
        self.active_tab = TabView::Terminal(split);
    }

    /// Remember the orientation last chosen, so the one-click Split repeats it.
    ///
    /// Stated once rather than at each call site, so the toolbar button, both
    /// chords, the palette and the cycle button all feed the same memory.
    pub(super) fn remember_split_orientation(&mut self, orientation: SplitOrientation) {
        let remembered = split_direction_to_workspace(orientation);
        if self.prefs.split_orientation != remembered {
            self.prefs.split_orientation = remembered;
            let _ = self.prefs.save();
        }
    }

    /// Add a blank pane to a split tab, up to [`MAX_SPLIT_PANES`].
    ///
    /// It arrives blank because making a slot and filling it are separate
    /// acts: (+) adds the cell, the pane's own picker says what goes in it.
    /// That is the same split the whole feature rests on — a terminal is a tab
    /// or one pane, and only the picker moves it between them.
    ///
    /// The new pane takes half the last one's share rather than an even slice
    /// of everything, so every other pane keeps the width it was dragged to.
    ///
    /// A grid gains a whole row or column instead of a single pane. Five equal
    /// cells do not tile a rectangle, so a grid stopping at five would be back
    /// to drawing a cell that looks like a pane and cannot hold one.
    pub(super) fn add_split_pane(&mut self, index: usize) {
        let Some(tab) = self.terminal_tabs.get_mut(index).filter(|tab| tab.is_split) else {
            return;
        };
        let target = pane_count_after_add(tab.orientation, tab.panes.len());
        if target <= tab.panes.len() {
            return;
        }
        let first_added = tab.panes.len();
        while tab.panes.len() < target {
            let last = tab.panes.len().saturating_sub(1);
            tab.panes.push(Pane::blank());
            tab.split_fractions = split_fractions_after_insert(&tab.split_fractions, last);
        }
        // A zoomed tab showing one pane would hide the pane just added.
        tab.maximized = false;
        tab.active_pane = first_added;
    }

    /// Drop panes off the end of a split tab, down to the floor its
    /// orientation states: one along an axis, four in a grid.
    ///
    /// Whatever they were showing goes back to the strip as tabs of their own,
    /// and is never killed — a pane is a viewport, and dismissing a viewport is
    /// not a request to end the session inside it. That is the rule closing a
    /// split tab already follows, and (−) is the same act a pane at a time.
    ///
    /// A grid drops a whole row or column rather than one pane, which is why
    /// this is a loop: each pane still leaves through `unbind_pane`, so each
    /// one's pane-indexed state is retired with it.
    ///
    /// `seen_output` is corrected by `unbind_pane` on the way out, which is the
    /// one route a terminal leaves a split by.
    pub(super) fn remove_split_pane(&mut self, index: usize) {
        let Some(tab) = self.terminal_tabs.get(index).filter(|tab| tab.is_split) else {
            return;
        };
        // A grid loses a whole row or column, for the same reason it gains
        // one: its counts are whole shapes.
        let target = pane_count_after_remove(tab.orientation, tab.panes.len());
        while self
            .terminal_tabs
            .get(index)
            .is_some_and(|tab| tab.panes.len() > target)
        {
            let Some(last) = self.terminal_tabs.get(index).map(|tab| tab.panes.len() - 1) else {
                return;
            };
            // Released before the slot goes, not after: popping first would
            // take the terminal's id with it and leave the process reachable
            // from nowhere.
            self.unbind_pane(index, last);
            let Some(tab) = self.terminal_tabs.get_mut(index) else {
                return;
            };
            tab.panes.pop();
            tab.split_fractions = split_fractions_after_remove(&tab.split_fractions, last);
            tab.maximized = false;
            tab.active_pane = tab.active_pane_index();
            // Pane-indexed transient state must not outlive the pane it names.
            self.terminal_view.pane_removed(index, last);
        }
    }

    /// End the session a split tab's pane is showing, leaving the pane blank.
    ///
    /// The pane survives its terminal. A split tab is a layout the user built,
    /// and a layout is not a thing to rearrange itself because one of the
    /// sessions in it ended — in a grid it could not: its pane count is a
    /// whole shape, and dropping a slot would put back the cell that cannot be
    /// bound to.
    ///
    /// Written as unbind-then-close rather than as its own teardown, so the
    /// terminal leaves through the one route that already knows what leaving
    /// costs: which pane-indexed state names it, and what else may still be
    /// showing it.
    /// Carry out a finished pane's end-of-session choice.
    pub(super) fn apply_end_action(
        &mut self,
        tab: usize,
        pane: usize,
        action: crate::controllers::session_end::EndAction,
    ) {
        use crate::controllers::session_end::EndAction;

        let Some(split) = self.terminal_tabs.get(tab).map(|tab| tab.is_split) else {
            return;
        };
        match action {
            EndAction::Close if split => self.close_pane_session(tab, pane),
            EndAction::Close => self.close_terminal_tab(tab),
            EndAction::Save => self.save_terminal_text(tab),
            EndAction::Restart => self.restart_pane(tab, pane),
        }
    }

    /// Start a finished pane's session again in the same tab and pane.
    ///
    /// A saved session or local shell goes back through its own launch path,
    /// so a session edited since it was opened restarts with its new settings
    /// and its host key is checked again. Anything else reruns the command it
    /// was started with.
    pub(super) fn restart_pane(&mut self, tab: usize, pane: usize) {
        let Some(old) = self
            .terminal_tabs
            .get(tab)
            .and_then(|tab| tab.panes.get(pane))
            .and_then(|slot| slot.bound)
        else {
            return;
        };
        let before = self.terminal_tabs.len();
        let restarted = match self.terminals.origin(old).cloned() {
            Some(origin) => self.restore_workspace_origin(origin),
            None => match self.terminals.launch(old).cloned() {
                Some(launch) => {
                    self.open_terminal_tab_in(
                        &launch.title,
                        launch.argv,
                        launch.envs,
                        None,
                        None,
                        launch.cwd,
                    );
                    (self.terminal_tabs.len() > before)
                        .then(|| self.terminal_tabs.pop())
                        .flatten()
                }
                None => None,
            },
        };
        // Opening put the new tab at the end of the strip and focused it; it
        // has been taken back out, so focus returns to the tab being restarted.
        self.active_tab = TabView::Terminal(tab.min(self.terminal_tabs.len().saturating_sub(1)));
        // Nothing opened: the launch path has already said why, or a host key
        // check is still running and will open its own tab.
        let Some(fresh) = restarted.and_then(|opened| opened.active_terminal()) else {
            return;
        };
        if let Some(slot) = self
            .terminal_tabs
            .get_mut(tab)
            .and_then(|tab| tab.panes.get_mut(pane))
        {
            slot.bound = Some(fresh);
        }
        self.terminals.remove(old);
        self.cwd.probes.forget(&old);
        self.cwd.markers.remove(&old);
        self.model.status = "Session restarted".to_string();
    }

    pub(super) fn close_pane_session(&mut self, split: usize, pane: usize) {
        let held = self
            .terminal_tabs
            .get(split)
            .and_then(|tab| tab.panes.get(pane))
            .and_then(|slot| slot.bound);
        if held.is_none() {
            return;
        }
        self.unbind_pane(split, pane);
        // `unbind_pane` hands the terminal back as the last tab in the strip.
        let returned = self.terminal_tabs.len().saturating_sub(1);
        self.close_terminal_tab(returned);
    }

    /// Move the tab at `from` to position `to` (remove + insert, as a
    /// drag-drop expects), keeping every stored tab index (focus,
    /// selection, mouse-press ownership, in-progress rename) pointing at
    /// the same tab it did before the move. Adjacent moves — the keyboard
    /// shortcuts and menu entries — are the same under either semantics.
    pub(super) fn move_terminal_tab(&mut self, from: usize, to: usize) {
        if from == to || from >= self.terminal_tabs.len() || to >= self.terminal_tabs.len() {
            return;
        }
        let tab = self.terminal_tabs.remove(from);
        self.terminal_tabs.insert(to, tab);
        if let TabView::Terminal(active) = &mut self.active_tab {
            *active = remapped_tab_index_after_move(*active, from, to);
        }
        self.terminal_view.tab_moved(from, to);
    }

    /// Remove tab `index` from the strip and keep every stored index pointing
    /// at the tab it named before.
    ///
    /// Says nothing about the terminals it held: the caller decides whether
    /// they end. That separation is the point — closing a tab kills what
    /// nothing else shows, while binding one into a pane must not kill
    /// anything at all, and both need this same remapping.
    pub(super) fn take_terminal_tab(&mut self, index: usize) -> Option<TerminalTab> {
        if index >= self.terminal_tabs.len() {
            return None;
        }
        let removed = self.terminal_tabs.remove(index);
        self.terminal_view.tab_removed(index);
        self.active_tab = match self.active_tab {
            TabView::Terminal(active) if active == index => TabView::Home,
            TabView::Terminal(active) if active > index => TabView::Terminal(active - 1),
            other => other,
        };
        Some(removed)
    }

    pub(super) fn close_terminal_tab(&mut self, index: usize) {
        let active = match self.active_tab {
            TabView::Terminal(active) => Some(active),
            _ => None,
        };
        let Some(closing) = self.take_terminal_tab(index) else {
            return;
        };
        // Dropping the tab no longer ends its terminals — the store owns them
        // now. Kill exactly the ones nothing else is showing, which is what
        // dropping `Vec<EmbeddedTerminal>` used to do implicitly.
        //
        // A split tab therefore ends nothing: every terminal in its panes is
        // one the user bound from the strip, and dismissing a layout is not a
        // request to end the sessions arranged in it. They come back as tabs.
        let surviving: Vec<Vec<TerminalId>> =
            self.terminal_tabs.iter().map(TerminalTab::bound).collect();
        let orphans = orphaned_by_close(&closing.bound(), surviving.iter().map(Vec::as_slice));
        if closing.is_split {
            for id in orphans {
                self.terminal_tabs.push(TerminalTab::new(id));
            }
        } else {
            for id in orphans {
                self.terminals.remove(id);
                self.cwd.probes.forget(&id);
                self.cwd.markers.remove(&id);
            }
        }
        // `take_terminal_tab` leaves Home showing when the closed tab was the
        // active one; a close by the user moves to its neighbour instead.
        if active.is_some() {
            self.active_tab = match crate::controllers::pane_layout::active_tab_after_close(
                active,
                index,
                self.terminal_tabs.len(),
            ) {
                Some(next) => TabView::Terminal(next),
                None => TabView::Home,
            };
        }
    }

    /// Show the terminal of session tab `from` in pane `pane` of split tab
    /// `split`, taking it out of the strip.
    ///
    /// A move, not a copy. A pty has one size and each viewport renegotiates
    /// it from its own rect every frame, so a terminal visible in two places
    /// would have them fighting; the model instead says a terminal is a tab or
    /// it is one pane. Whatever the pane showed before goes back to the strip,
    /// so nothing is stranded.
    pub(super) fn bind_pane(&mut self, split: usize, pane: usize, from: usize) {
        if split == from {
            return;
        }
        let Some(source) = self.take_terminal_tab(from) else {
            return;
        };
        let Some(id) = source.bound().first().copied() else {
            return;
        };
        // `take_terminal_tab` renumbers the strip, so the split tab's own
        // index may have moved out from under us.
        let split = remapped_index_after_remove(split, from).unwrap_or(split);
        let Some(tab) = self.terminal_tabs.get_mut(split) else {
            // Nothing to bind into any more: hand the terminal back rather
            // than leaving it reachable from nowhere.
            self.terminal_tabs.push(TerminalTab::new(id));
            return;
        };
        let Some(slot) = tab.panes.get_mut(pane) else {
            self.terminal_tabs.push(TerminalTab::new(id));
            return;
        };
        let displaced = slot.bound.replace(id);
        // A pane that was excluded stays excluded when what it shows changes:
        // the setting is about the slot, not about whoever is in it.
        tab.active_pane = pane;
        self.active_tab = TabView::Terminal(split);
        if let Some(displaced) = displaced {
            self.terminal_tabs.push(TerminalTab::new(displaced));
        }
    }

    /// Open a local shell straight into pane `pane` of split tab `split`.
    ///
    /// A split tab arrives blank and is filled by picking terminals that
    /// already exist, which is what keeps the strip and the panes a partition.
    /// That left one dead end: a user with nothing else open clicked Split and
    /// got a screen of empty cells whose only control said "No other tabs to
    /// show here". This is the way out of it — still a pick, of a session that
    /// did not exist a moment ago.
    ///
    /// Written as spawn-then-bind so the terminal reaches the pane through
    /// `bind_pane`, the one route that knows a terminal is in exactly one
    /// place. The tab it arrives as is the last in the strip and is claimed
    /// immediately; a spawn that failed pushes nothing, which is what the
    /// length check is asking about rather than trusting.
    /// Open another tab like tab `index`: the same local shell profile, saved
    /// session, or SFTP session. Tabs of other kinds have nothing to repeat.
    pub(super) fn duplicate_tab(&mut self, index: usize) {
        if let Some(origin) = self
            .terminal_tabs
            .get(index)
            .and_then(TerminalTab::active_terminal)
            .and_then(|id| self.terminals.origin(id))
            .cloned()
        {
            use crate::workspace_state::TabOrigin;
            match origin {
                TabOrigin::Local { profile } => self.open_local_terminal_with(profile),
                TabOrigin::Session { name } => self.open_session_terminal(&name),
                TabOrigin::Sftp { name } => self.open_sftp_terminal(&name),
            }
        } else {
            self.notices.error(
                "Only local shells, saved sessions, and SFTP terminals can be duplicated"
                    .to_string(),
            );
        }
    }

    /// Close every tab but `keep`.
    pub(super) fn close_other_tabs(&mut self, keep: usize) {
        for index in other_tab_indices_descending(keep, self.terminal_tabs.len()) {
            self.close_terminal_tab(index);
        }
        // The kept tab is the only one left.
        if !self.terminal_tabs.is_empty() {
            self.active_tab = TabView::Terminal(0);
        }
    }

    /// Start editing tab `index`'s title in place, seeded with what it shows.
    pub(super) fn begin_tab_rename(&mut self, index: usize) {
        let Some(tab) = self.terminal_tabs.get(index) else {
            return;
        };
        let seed = tab.custom_title.clone().unwrap_or_else(|| {
            tab.active_terminal()
                .and_then(|id| self.terminals.get(id))
                .map_or_else(String::new, EmbeddedTerminal::display_title)
        });
        self.terminal_view.tab_rename = Some((index, seed));
        self.terminal_view.focus_tab_rename = true;
    }

    /// Open tab `index`'s saved session log, or say why there is none.
    pub(super) fn open_tab_log(&mut self, index: usize) {
        let log = self
            .terminal_tabs
            .get(index)
            .and_then(TerminalTab::active_terminal)
            .and_then(|id| self.terminals.origin(id))
            .and_then(|origin| self.history_config_for_origin(Some(origin)))
            .map(|target| target.path)
            .filter(|path| path.is_file());
        match log {
            Some(path) => self.open_with_desktop(&path),
            None => self.notices.error(
                "Nothing logged for this tab yet: turn on Settings \u{203a} Session history \
                 on disk (remote sessions only)"
                    .to_string(),
            ),
        }
    }

    /// Run `open`, which opens one terminal as a new tab, and put that
    /// terminal in the active split tab's focused pane when it is blank
    /// ([`crate::controllers::pane_layout::blank_pane_to_fill`]).
    pub(super) fn open_into_blank_pane(&mut self, open: impl FnOnce(&mut Self)) {
        let target = match self.active_tab {
            TabView::Terminal(index) => self.terminal_tabs.get(index).and_then(|tab| {
                let bound: Vec<bool> = tab.panes.iter().map(|pane| pane.bound.is_some()).collect();
                crate::controllers::pane_layout::blank_pane_to_fill(
                    tab.is_split,
                    tab.active_pane_index(),
                    &bound,
                )
                .map(|pane| (index, pane))
            }),
            _ => None,
        };
        let before = self.terminal_tabs.len();
        open(self);
        if let Some((split, pane)) = target {
            if self.terminal_tabs.len() == before + 1 {
                self.bind_pane(split, pane, before);
            }
        }
    }

    pub(super) fn open_local_terminal_in_pane(&mut self, split: usize, pane: usize) {
        let before = self.terminal_tabs.len();
        self.open_local_terminal();
        if self.terminal_tabs.len() != before + 1 {
            return;
        }
        self.bind_pane(split, pane, before);
    }

    /// Stop showing a terminal in pane `pane` of split tab `split`, returning
    /// it to the strip as a tab of its own. Never ends the process.
    ///
    /// The only route a terminal leaves a split by, which is why the activity
    /// baseline is corrected here. A split tab's indicator compares the *sum*
    /// of its panes' output counters against what was seen while it was last
    /// active; a departing pane takes its counter out of that sum, so leaving
    /// the baseline alone would hide the remaining panes' output behind a
    /// total they can no longer reach.
    pub(super) fn unbind_pane(&mut self, split: usize, pane: usize) {
        let Some(tab) = self.terminal_tabs.get_mut(split) else {
            return;
        };
        let Some(slot) = tab.panes.get_mut(pane) else {
            return;
        };
        let Some(id) = slot.bound.take() else {
            return;
        };
        // Sampled from the live terminal before it moves, which is the only
        // moment the number is still this tab's to subtract.
        let generation = self
            .terminals
            .get(id)
            .map_or(0, EmbeddedTerminal::output_generation);
        if let Some(tab) = self.terminal_tabs.get_mut(split) {
            tab.seen_output = seen_output_after_pane_remove(tab.seen_output, generation);
        }
        self.terminal_tabs.push(TerminalTab::new(id));
    }
}
