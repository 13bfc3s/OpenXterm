//! Clipboard, paste confirmation and broadcast.

use super::*;

impl NativeWorkstationApp {
    /// Confirmation dialog before following a Ctrl+clicked terminal link.
    /// Shows the target with Follow/Cancel and a "Don't ask again" toggle
    /// Best-effort read of the system clipboard for broadcast paste. Returns
    /// `None` when the clipboard is empty or unavailable.
    pub(super) fn clipboard_text() -> Option<String> {
        arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.get_text())
            .ok()
            .filter(|text| !text.is_empty())
    }

    /// Turn broadcast on or off for a split tab.
    ///
    /// A session tab is not a set, so there is nothing for it to broadcast to;
    /// the callers gate on that too, and this is what makes the gate true
    /// rather than merely drawn.
    pub(super) fn toggle_split_broadcast(&mut self, index: usize) {
        if let Some(tab) = self.terminal_tabs.get_mut(index).filter(|tab| tab.is_split) {
            tab.broadcast = !tab.broadcast;
        }
    }

    /// Whether tab `index` is a split tab with broadcast on.
    pub(super) fn broadcast_is_on(&self, index: usize) -> bool {
        self.terminal_tabs
            .get(index)
            .is_some_and(|tab| tab.is_split && tab.broadcast)
    }

    /// Every terminal a broadcast from tab `index` reaches, in pane order.
    ///
    /// Empty unless that tab has broadcast on, which is the guard the four
    /// fan-out sites used to carry separately — and one of them, `send_snippet`,
    /// then forgot to check exclusion at all.
    pub(super) fn broadcast_targets_of(&self, index: usize) -> Vec<TerminalId> {
        let Some(tab) = self.terminal_tabs.get(index) else {
            return Vec::new();
        };
        broadcast_targets(tab.broadcast, tab.panes.iter().map(Pane::broadcast_slot))
    }

    /// Paste `text` into every pane tab `index` broadcasts to, using the
    /// terminal's bracketed-paste handling.
    pub(super) fn broadcast_paste_text(&mut self, index: usize, text: &str) {
        self.paste_into(self.broadcast_targets_of(index), text.to_string());
    }

    /// Paste `text` into `targets`, or hold it for confirmation when
    /// [`crate::controllers::paste_guard`] finds it could do more than the
    /// user saw.
    pub(super) fn paste_into(&mut self, targets: Vec<TerminalId>, text: String) {
        use crate::controllers::paste_guard::review_paste;
        if targets.is_empty() || text.is_empty() {
            return;
        }
        if self.prefs.confirm_risky_paste {
            let bracketed = targets.iter().all(|id| {
                self.terminals
                    .get(*id)
                    .is_some_and(EmbeddedTerminal::bracketed_paste)
            });
            let review = review_paste(&text, bracketed);
            if review.needs_confirmation() {
                self.terminal_view.pending_paste = Some(PendingPaste {
                    targets,
                    text,
                    review,
                    stop_asking: false,
                });
                return;
            }
        }
        self.deliver_paste(&targets, &text);
    }

    pub(super) fn deliver_paste(&mut self, targets: &[TerminalId], text: &str) {
        for id in targets {
            if let Some(terminal) = self.terminals.get_mut(*id) {
                terminal.write_paste(text);
            }
        }
    }

    /// The dialog for a held paste: why it was held, what it contains with
    /// the invisible characters shown, and Paste or Cancel.
    pub(super) fn show_paste_confirmation(&mut self, ctx: &eframe::egui::Context) {
        use crate::controllers::dialog_focus::Dialog;
        use crate::controllers::paste_guard::{paste_preview, paste_warning};
        use eframe::egui::{Align2, RichText, ScrollArea, Window};

        let dialog_id = eframe::egui::Id::new("paste-confirmation");
        let Some(pending) = self.terminal_view.pending_paste.as_mut() else {
            return;
        };
        let (preview, hidden) = paste_preview(&pending.text, 12);
        let mut decision: Option<bool> = None;
        let mut open = true;
        Window::new("Paste into the terminal?")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                ui.label(paste_warning(&pending.review));
                ui.add_space(6.0);
                eframe::egui::Frame::group(ui.style()).show(ui, |ui| {
                    // Never wrapped: a wrapped line would look like two
                    // commands, and line breaks are what this is showing.
                    ScrollArea::both().max_height(220.0).show(ui, |ui| {
                        ui.add(
                            eframe::egui::Label::new(RichText::new(preview).monospace()).extend(),
                        );
                    });
                });
                if hidden > 0 {
                    ui.weak(format!(
                        "\u{2026} and {hidden} more line{}",
                        if hidden == 1 { "" } else { "s" }
                    ));
                }
                ui.add_space(6.0);
                let stop = ui
                    .checkbox(&mut pending.stop_asking, "Don't ask again")
                    .on_hover_text("Turn it back on in Settings > Copy and paste");
                ui.horizontal(|ui| {
                    let paste = ui.button("Paste");
                    let cancel = ui.button("Cancel");
                    // Off the terminal, so an Enter cannot reach the shell
                    // behind the warning, and onto Cancel: running what was
                    // pasted takes a deliberate choice.
                    dialog_take_keyboard(
                        dialog_id,
                        dialog_default(Dialog::RiskyPaste, &paste, &cancel),
                    );
                    dialog_focus_ring(&stop, &cancel);
                    if paste.clicked() {
                        decision = Some(true);
                    }
                    if cancel.clicked() {
                        decision = Some(false);
                    }
                });
            });
        if !open || dialog_escape(ctx) {
            decision = decision.or(Some(false));
        }
        let Some(paste) = decision else {
            return;
        };
        let Some(pending) = self.terminal_view.pending_paste.take() else {
            return;
        };
        self.dialog_give_keyboard_back(ctx, dialog_id);
        if pending.stop_asking {
            self.prefs.confirm_risky_paste = false;
            let _ = self.prefs.save();
        }
        if paste {
            self.deliver_paste(&pending.targets, &pending.text);
        }
    }
}
