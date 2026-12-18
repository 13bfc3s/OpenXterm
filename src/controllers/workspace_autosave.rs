//! When the restorable workspace is written to disk.
//!
//! It used to be written in `on_exit` and nowhere else, which quietly made the
//! saved layout conditional on a clean shutdown. Anything that ends the process
//! another way — a `kill -9`, an OOM kill, a GPU driver fault, power loss, or
//! the X window being destroyed under the app (winit unwraps a failed
//! `GetGeometry` and panics) — took the layout with it. That mattered more
//! after a split tab started carrying real arrangement: which session is in
//! which pane, the blanks, the widths, the exclusions.
//!
//! So the file is written as the layout changes instead. Two decisions make
//! that safe, and both live here because both are easy to get wrong in a way
//! nothing would notice until someone lost their tabs.

use std::time::{Duration, Instant};

/// How often the live layout is compared against what is on disk.
///
/// A comparison builds a snapshot and diffs it, so it is not free, and the
/// layout can change on any frame. Checking on an interval rather than every
/// frame bounds that cost to something immeasurable while keeping the window
/// of loss to seconds.
///
/// Deliberately *not* a debounce on a dirty flag. A flag has to be set by every
/// site that changes the layout, and the site that forgets is the one that
/// loses the user's tabs — the same class of bug `controllers::pane_layout`
/// exists to prevent. Deriving the answer from the state means no site can
/// forget.
pub const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(2);

/// Whether enough time has passed to compare the layout against the file.
///
/// `None` means it has never been checked, which is true on the first frame:
/// the check happens immediately so a session that ends seconds after it
/// starts still leaves something behind.
pub fn autosave_check_due(last_checked: Option<Instant>, now: Instant) -> bool {
    last_checked.is_none_or(|last| now.duration_since(last) + WAKE_SLACK >= AUTOSAVE_INTERVAL)
}

/// How early a requested wake may arrive and still count as on time.
///
/// The event loop rounds its timeout and routinely wakes a millisecond or so
/// before the deadline. Counting that as "not yet" asked for another wake a
/// fraction of a millisecond away, which also came early, so every check
/// cost a burst of four or five idle frames instead of one.
pub const WAKE_SLACK: Duration = Duration::from_millis(20);

/// How long until the next check is due — zero when it is due now.
///
/// This is what lets an idle window stay idle. A change can only arrive with
/// something that already wakes the UI: a click, a chord, a terminal event.
/// So a frame always follows a change, and the only wake the autosave has to
/// ask for is the one covering a change that arrived *between* checks — the
/// frame happened, the check was not due yet, and without this nothing would
/// bring the app back to look.
///
/// After a check that actually ran there is nothing to schedule: the layout is
/// on disk, and whatever changes it next will bring its own frame.
pub fn next_check_delay(last_checked: Option<Instant>, now: Instant) -> Duration {
    match last_checked {
        None => Duration::ZERO,
        Some(_) if autosave_check_due(last_checked, now) => Duration::ZERO,
        Some(last) => AUTOSAVE_INTERVAL.saturating_sub(now.duration_since(last)),
    }
}

/// Whether a snapshot of the current layout may be written over the file.
///
/// The dangerous case is startup. A restore is *offered*, not applied — the
/// tabs stay closed until the user asks for them — so between launch and that
/// click the live layout is legitimately empty. Writing it would erase the very
/// workspace the offer is about, and the user would find the button gone along
/// with everything it promised.
///
/// An empty layout is otherwise worth saving: closing every tab is a thing the
/// user did, and it should survive a restart like any other arrangement. So the
/// guard is the conjunction, not either half alone.
pub fn may_overwrite(snapshot_is_empty: bool, restore_offer_outstanding: bool) -> bool {
    !(snapshot_is_empty && restore_offer_outstanding)
}
