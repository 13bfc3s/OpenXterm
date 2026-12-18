//! Terminal tab view state: search bar, tab rename, the mouse selection and
//! forwarded press, and clipboard or paste requests waiting for the next
//! frame.
//!
//! Three fields name a tab or pane by index (`tab_rename`, `selection`,
//! `forwarded_mouse_press`). An index silently points at the wrong tab once
//! the strip changes, so the strip's three changes are methods here, beside
//! the fields: [`TerminalView::tab_moved`], [`TerminalView::tab_removed`] and
//! [`TerminalView::pane_removed`]. A new index-holding field is remapped in
//! all three, or it is a bug that compiles and passes.

use super::*;
use crate::controllers::pane_layout::{
    remapped_index_after_remove, remapped_pane_owner_after_remove, remapped_tab_index_after_move,
};

#[derive(Default)]
pub(super) struct TerminalView {
    pub(super) search: String,
    pub(super) focus_search: bool,
    /// The match the active pane last showed; `None` for a new query, which
    /// starts at the newest.
    pub(super) search_current: Option<usize>,
    /// A step to the next (`true`, newer) or previous match, for the next
    /// frame.
    pub(super) search_step: Option<bool>,
    /// Scroll the current match into view on the next frame.
    pub(super) search_jump: bool,
    /// The active pane's current match and match count, for "3 of 12".
    pub(super) search_status: Option<(usize, usize)>,
    /// In-progress tab rename: (tab index, draft title).
    pub(super) tab_rename: Option<(usize, String)>,
    /// Focus the rename editor on its first frame.
    pub(super) focus_tab_rename: bool,
    pub(super) selection: Option<TermSelection>,
    /// Pane that received a forwarded primary mouse press and is owed the
    /// matching release, regardless of Shift state at release time.
    pub(super) forwarded_mouse_press: Option<(usize, usize)>,
    /// A Ctrl+Tab / Ctrl+Shift+Tab taken from this frame's raw input.
    pub(super) pending_tab_cycle: Option<WorkstationShortcut>,
    /// Text queued for the system clipboard (e.g. "Copy SSH command"),
    /// flushed through egui's clipboard on the next frame.
    pub(super) pending_clipboard: Option<String>,
    /// A paste waiting on the confirmation dialog.
    pub(super) pending_paste: Option<PendingPaste>,
    /// Ctrl+Shift+M or F10 asked for the menu bar; taken when it draws.
    pub(super) focus_menu_bar: bool,
}

impl TerminalView {
    /// The tab at `from` moved to `to` (remove, then insert).
    pub(super) fn tab_moved(&mut self, from: usize, to: usize) {
        let remap = |index: &mut usize| *index = remapped_tab_index_after_move(*index, from, to);
        if let Some(selection) = self.selection.as_mut() {
            remap(&mut selection.tab);
        }
        if let Some((tab, _)) = self.forwarded_mouse_press.as_mut() {
            remap(tab);
        }
        if let Some((tab, _)) = self.tab_rename.as_mut() {
            remap(tab);
        }
    }

    /// The tab at `index` left the strip: state naming it ends, and state
    /// naming a later tab shifts down one.
    pub(super) fn tab_removed(&mut self, index: usize) {
        self.selection = self.selection.take().and_then(|mut selection| {
            remapped_index_after_remove(selection.tab, index).map(|tab| {
                selection.tab = tab;
                selection
            })
        });
        self.forwarded_mouse_press = self
            .forwarded_mouse_press
            .take()
            .and_then(|(tab, pane)| remapped_index_after_remove(tab, index).map(|tab| (tab, pane)));
        self.tab_rename = self.tab_rename.take().and_then(|(tab, draft)| {
            remapped_index_after_remove(tab, index).map(|tab| (tab, draft))
        });
        if self.tab_rename.is_none() {
            self.focus_tab_rename = false;
        }
    }

    /// Pane `pane` of tab `tab` was removed. Panes only ever go from the
    /// end, so state in a pane at or after it ends.
    pub(super) fn pane_removed(&mut self, tab: usize, pane: usize) {
        if self
            .selection
            .as_ref()
            .is_some_and(|selection| selection.tab == tab && selection.pane >= pane)
        {
            self.selection = None;
        }
        self.forwarded_mouse_press = self
            .forwarded_mouse_press
            .take()
            .and_then(|owner| remapped_pane_owner_after_remove(owner, tab, pane));
    }
}
