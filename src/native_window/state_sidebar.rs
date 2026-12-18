//! The Remote files sidebar: multi-selection, inline rename, width cap, resize
//! drag, toolbar cache, and where to scroll.

use super::*;

#[derive(Default)]
pub(super) struct SidebarView {
    /// The remote files sidebar's selected entries.
    pub(super) selection: crate::controllers::multi_select::MultiSelect,
    /// The folder [`Self::sidebar_selection`] was made in; the selection is
    /// dropped when the pane moves.
    pub(super) selection_dir: Option<std::path::PathBuf>,
    /// The sidebar mode to return to once a remote session is focused again,
    /// after a local tab moved it aside ([`crate::controllers::sidebar_context`]).
    pub(super) restore: Option<SidebarMode>,
    /// The sidebar entry being renamed in place.
    pub(super) rename: Option<InlineRename>,
    /// A click on the only selected sidebar entry and when it came, held
    /// until a double-click can no longer follow before it starts a rename.
    pub(super) pending_rename: Option<(String, f64)>,
    /// Background upstream check started at launch, when enabled in prefs.
    /// The sidebar's width cap last frame, to notice the window changing
    /// size (controllers::narrow_layout).
    pub(super) cap: Option<f32>,
    /// Whether the contextual sidebar resize handle was active last frame.
    pub(super) resizing: bool,
    /// The Remote files row the arrow keys moved to, scrolled into view on
    /// the next frame, once the row has been laid out.
    pub(super) scroll_to: Option<String>,
    /// The Remote files toolbar as last drawn, with the frame it was drawn
    /// in, so the palette offers its buttons only while the sidebar shows it.
    pub(super) remote_files_bar: Option<(u64, crate::controllers::remote_files_toolbar::Toolbar)>,
    /// A toolbar button chosen in the palette, pressed when the sidebar
    /// draws next.
    pub(super) pending_remote_files_button:
        Option<crate::controllers::remote_files_toolbar::ToolbarButton>,
    /// Ctrl+Shift+O asked for the Remote files listing to take the keyboard.
    pub(super) focus_remote_files: bool,
    /// An ended terminal whose Remote files pane the user chose to keep
    /// browsing ("Browse anyway"), so it is not paused again next frame.
    pub(super) remote_browse_after_end: Option<TerminalId>,
}
