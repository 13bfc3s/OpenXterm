//! Deferred prefs saves and workspace autosave.

use super::*;

impl NativeWorkstationApp {
    pub(super) fn defer_gesture_prefs_save(&mut self, ctx: &eframe::egui::Context) {
        let now = std::time::Instant::now();
        self.persistence.prefs_save_deadline = Some(gesture_prefs_save_deadline(now));
        ctx.request_repaint_after(GESTURE_PREFS_SAVE_DELAY);
    }

    pub(super) fn flush_gesture_prefs_save(&mut self, ctx: &eframe::egui::Context) {
        let Some(deadline) = self.persistence.prefs_save_deadline else {
            return;
        };
        let now = std::time::Instant::now();
        if prefs_save_is_due(deadline, now) {
            let _ = self.prefs.save();
            self.persistence.prefs_save_deadline = None;
        } else {
            ctx.request_repaint_after(deadline - now);
        }
    }

    /// Write the restorable layout if it has changed since it was last written.
    ///
    /// This used to happen only in `on_exit`, which made the saved workspace
    /// conditional on a clean shutdown: a `kill -9`, an OOM kill, a driver
    /// fault, power loss, or the X window being destroyed under the app all
    /// took the layout with them. A split tab now carries real arrangement —
    /// which session is in which pane, the blanks, the widths, the exclusions —
    /// so losing it costs the user something they built.
    ///
    /// The snapshot is *derived* and compared rather than flagged dirty by the
    /// operations that change it. A flag has to be set at every such site, and
    /// the site that forgets is the one that loses the tabs.
    pub(super) fn flush_workspace_autosave(&mut self, ctx: &eframe::egui::Context) {
        use std::sync::atomic::Ordering;

        let now = std::time::Instant::now();
        if !autosave_check_due(self.persistence.workspace_checked, now) {
            // A change can only arrive with something that already wakes the
            // UI, so this frame may be carrying one that the throttle just
            // skipped. Asking for a frame when the check comes due is the only
            // wake this needs — after a check that ran there is nothing to
            // schedule, which is what lets an idle window actually stay idle.
            ctx.request_repaint_after(next_check_delay(self.persistence.workspace_checked, now));
            return;
        }
        self.persistence.workspace_checked = Some(now);

        // One writer at a time. A second would race the first for the same
        // path, and the loser's rename could put back the older layout.
        if self.persistence.workspace_writing.load(Ordering::Acquire) {
            return;
        }

        let snapshot = self.workspace_snapshot();
        if !may_overwrite(
            snapshot.is_empty(),
            self.persistence.terminal_workspace.has_restore_offer(),
        ) {
            return;
        }
        if self
            .persistence
            .saved_workspace
            .lock()
            .is_ok_and(|saved| saved.as_ref() == Some(&snapshot))
        {
            return;
        }

        // Off the UI thread, because the write ends in an fsync
        // (`replace_private_atomic_with` calls `sync_all`), and an fsync is
        // exactly the kind of thing that stalls for tens of milliseconds on a
        // busy or network-backed filesystem. Doing that on the frame that drew
        // a divider drag would hitch the drag.
        self.persistence
            .workspace_writing
            .store(true, Ordering::Release);
        let saved = std::sync::Arc::clone(&self.persistence.saved_workspace);
        let writing = std::sync::Arc::clone(&self.persistence.workspace_writing);
        std::thread::spawn(move || {
            if snapshot.save().is_ok() {
                if let Ok(mut saved) = saved.lock() {
                    *saved = Some(snapshot);
                }
            }
            // Cleared last: a failed write leaves `persistence.saved_workspace` alone, so
            // the next check finds the same difference and tries again.
            writing.store(false, Ordering::Release);
        });
    }
}
