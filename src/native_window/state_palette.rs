//! The command palette (Ctrl+Shift+P): open state, query, highlighted row, and
//! the command chosen this frame for the next frame to run.

use super::*;

#[derive(Default)]
pub(super) struct PaletteView {
    /// Command palette (Ctrl+Shift+P) open state, query, and highlighted
    /// row. `focus` requests keyboard focus on the next frame; the
    /// chosen command is stashed here and drained into the shortcut
    /// dispatch on the following frame.
    pub(super) open: bool,
    pub(super) query: String,
    pub(super) selected: usize,
    pub(super) focus: bool,
    pub(super) pending_command: Option<PaletteCommand>,
}
