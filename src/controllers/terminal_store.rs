//! Identity and reachability for terminals that outlive the panes showing them.
//!
//! A pane used to *own* its terminal: `TerminalTab` held
//! `Vec<EmbeddedTerminal>` by value, and because `EmbeddedTerminal`'s `Drop`
//! kills the child, removing a pane from that vector was the kill. Once a pane
//! is a viewport onto a terminal rather than its owner, two questions have to
//! be answered somewhere testable, and they are the ones this module answers.
//!
//! **Which terminal is this?** Not "the third pane of the second tab" — tabs
//! get reordered and closed, and four separate sites already exist to remap
//! every index that points into them. A reference that survives reordering has
//! to be an identity, not a position, so terminals get an id that is allocated
//! once and never reused.
//!
//! **Is anything still showing it?** Closing a tab must drop the terminals
//! nothing else is showing, and must *not* drop one that another pane still
//! points at. That is a set question over every pane list in the app, so it
//! cannot be answered from inside the tab being closed — which is exactly why
//! it belongs here rather than at the call site.
//!
//! The terminals themselves stay in the shell: they own ptys and child
//! processes, which is IO, and IO is what a controller may not hold.

use std::collections::BTreeSet;

/// A terminal's identity, stable for as long as the terminal lives.
///
/// Deliberately not an index. An index into the tab list would have to join
/// the remap sites in `pane_layout` on every insert, remove and move; an id
/// removes that whole class of bug rather than adding to it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct TerminalId(u64);

impl TerminalId {
    /// The raw value, for serializing a layout that refers to a terminal.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Rebuild an id read back from a saved layout.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

impl std::fmt::Display for TerminalId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "terminal {}", self.0)
    }
}

/// Hands out terminal ids, one per terminal, forever increasing.
///
/// Never reusing a retired id is the point. If ids were recycled, a pane still
/// holding a closed terminal's id would silently start showing whichever
/// terminal was opened next — a stale reference that reads as a live one.
/// Monotonic allocation turns that into a lookup miss, which the caller can
/// see and handle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TerminalIdAllocator {
    next: u64,
}

impl TerminalIdAllocator {
    pub const fn new() -> Self {
        Self { next: 0 }
    }

    /// Allocate the next id.
    pub fn allocate(&mut self) -> TerminalId {
        let id = TerminalId(self.next);
        self.next += 1;
        id
    }

    /// Resume allocation above every id already in use, after restoring a
    /// saved workspace. Without this a restored layout and a freshly opened
    /// terminal could be handed the same id.
    pub fn resume_after(&mut self, used: impl IntoIterator<Item = TerminalId>) {
        for id in used {
            self.next = self.next.max(id.0 + 1);
        }
    }
}

/// Every terminal some pane is currently showing.
///
/// Takes the pane lists rather than the tabs themselves so it stays free of
/// the shell's types: the caller passes what each tab's panes point at.
pub fn referenced_terminals<'a>(
    pane_lists: impl IntoIterator<Item = &'a [TerminalId]>,
) -> BTreeSet<TerminalId> {
    pane_lists.into_iter().flatten().copied().collect()
}

/// The terminals that would be left with nothing showing them.
///
/// This is the question `close_terminal_tab` has to ask before dropping
/// anything. `closing` is the pane list of the tab going away; `surviving` is
/// every other tab's pane list. A terminal in both is still on screen
/// somewhere and must not be killed.
///
/// Returned in the order the closing tab held them, so a caller reporting or
/// logging the kills speaks in the order the user saw.
pub fn orphaned_by_close<'a>(
    closing: &[TerminalId],
    surviving: impl IntoIterator<Item = &'a [TerminalId]>,
) -> Vec<TerminalId> {
    let kept = referenced_terminals(surviving);
    let mut seen = BTreeSet::new();
    closing
        .iter()
        .copied()
        .filter(|id| !kept.contains(id) && seen.insert(*id))
        .collect()
}

/// Terminals in the store that no pane points at.
///
/// A leak check rather than a routine operation: under the model every
/// terminal is reachable from exactly one pane, so a non-empty result means
/// some path dropped a reference without dropping the terminal.
pub fn unreachable_terminals<'a>(
    all: impl IntoIterator<Item = TerminalId>,
    pane_lists: impl IntoIterator<Item = &'a [TerminalId]>,
) -> Vec<TerminalId> {
    let reachable = referenced_terminals(pane_lists);
    all.into_iter()
        .filter(|id| !reachable.contains(id))
        .collect()
}

/// Whether `id` appears more than once across every pane list.
///
/// The model says a terminal is shown in at most one pane, because a pty has
/// one size and each viewport would renegotiate it from its own rect. This is
/// how a test states that rule over real state.
pub fn duplicated_bindings<'a>(
    pane_lists: impl IntoIterator<Item = &'a [TerminalId]>,
) -> Vec<TerminalId> {
    let mut seen = BTreeSet::new();
    let mut twice = BTreeSet::new();
    for id in pane_lists.into_iter().flatten().copied() {
        if !seen.insert(id) {
            twice.insert(id);
        }
    }
    twice.into_iter().collect()
}
