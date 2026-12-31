//! File listing columns, rows and delete prompts.

use super::*;

/// Screen-reader name for the symbolic `+` quick launcher.
pub const NEW_TAB_LAUNCHER_ACCESSIBLE_NAME: &str = "Open new terminal or session";

/// Accessible name for the icon-only Home tab. Without it a screen reader
/// would announce the Phosphor house glyph's private-use codepoint, since the
/// tab carries no text label.
pub const HOME_TAB_ACCESSIBLE_NAME: &str = "Home";

/// A local file or directory the user has asked to delete, held until they
/// confirm. Mirrors [`SftpEntryPrompt`]'s shape for the remote side.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalDeletePrompt {
    pub path: std::path::PathBuf,
    pub directory: bool,
    /// For a directory: remove its contents too. Off by default, so the
    /// dangerous form is always a deliberate second action.
    pub recursive: bool,
}

/// Which half of the SFTP workspace the user last touched.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SftpPane {
    #[default]
    Local,
    Remote,
}

/// Which pane a Delete keypress applies to.
///
/// The pane the user last clicked in wins, so the key acts on the list they are
/// looking at. When that pane has nothing selected the other one answers, which
/// is what makes the key useful straight after a click in the opposite list.
/// Neither selected means there is nothing to delete and no dialog to raise —
/// a Delete that silently did something to the pane you were not in would be
/// exactly the wrong behaviour for a destructive key.
pub fn sftp_delete_target(
    focus: SftpPane,
    local_selected: bool,
    remote_selected: bool,
) -> Option<SftpPane> {
    let selected = |pane: SftpPane| match pane {
        SftpPane::Local => local_selected,
        SftpPane::Remote => remote_selected,
    };
    let other = match focus {
        SftpPane::Local => SftpPane::Remote,
        SftpPane::Remote => SftpPane::Local,
    };
    if selected(focus) {
        Some(focus)
    } else if selected(other) {
        Some(other)
    } else {
        None
    }
}

/// The columns a listing `width` points wide shows, given its grid's column
/// spacing; see [`crate::controllers::listing_columns`].
pub(super) fn file_listing_columns(ui: &eframe::egui::Ui, spacing: f32) -> Vec<ListingColumn> {
    crate::controllers::listing_columns::listing_columns(ui.available_width(), spacing)
}

/// The header row of a file listing.
///
/// Every listing in the app draws through this and [`file_listing_cells`], so
/// a column added to [`ListingColumn`] appears in all of them rather than in
/// whichever one the next change happens to touch.
pub(super) fn file_listing_header(ui: &mut eframe::egui::Ui, columns: &[ListingColumn]) {
    for column in columns {
        ui.label(match skin(ui.ctx()) {
            Some(skin) => eframe::egui::RichText::new(column.title())
                .small()
                .color(skin.weak),
            None => eframe::egui::RichText::new(column.title()).strong(),
        });
    }
    ui.end_row();
}

/// The [`PARENT_DIR_ROW`] row that opens a listing whose directory has a parent.
///
/// The SFTP workspace's remote pane has had this since the dual-pane rework;
/// the other three listings did not, which is the same "fixed the wrong pane"
/// split that `file_listing_header` and `file_listing_cells` exist to prevent.
/// All four now draw it from here.
///
/// **It is an affordance, not a listing entry, and that distinction is
/// load-bearing.** The server does send `.` and `..` in an `ls -la`, and
/// `parse_sftp_long_listing` drops them: they arrive named after the parent
/// rather than as `..`, and a synthetic entry in `FileBrowser::entries` would
/// reach every consumer of a listing — including `walk_remote_tree`, where a
/// `..` would take a recursive delete up into the parent directory. So this row
/// is never selected, carries no context menu, and cannot be downloaded,
/// renamed, deleted or dragged.
///
/// Returns whether it was clicked. Each pane goes up its own way — the remote
/// ones resolve a path for a worker to fetch, the local ones mutate in place —
/// so the row reports the click rather than performing it.
pub(super) fn file_listing_parent_row(
    ui: &mut eframe::egui::Ui,
    columns: &[ListingColumn],
) -> bool {
    let clicked = ui
        .selectable_label(
            false,
            format!(
                "{} {PARENT_DIR_ROW}",
                egui_phosphor::regular::ARROW_BEND_LEFT_UP
            ),
        )
        .on_hover_text("Parent directory")
        .clicked();
    // A cell per column so the grid's columns stay aligned. Blank rather
    // than invented: this row is a way out of the directory, not a file with
    // a size, a timestamp and a mode.
    for _ in 1..columns.len() {
        ui.label("");
    }
    ui.end_row();
    clicked
}

/// The cells after a row's name, one per shown column, and the end of the
/// row.
///
/// A directory's size cell stays blank rather than claiming 0 B, and a missing
/// permission or timestamp reads as an em dash — the remote side cannot always
/// tell us either.
pub(super) fn file_listing_cells(
    ui: &mut eframe::egui::Ui,
    entry: &crate::file_browser::DirEntryInfo,
    now: std::time::SystemTime,
    columns: &[ListingColumn],
) {
    let is_dir = entry.kind == crate::file_browser::EntryKind::Directory;
    for column in columns {
        match column {
            ListingColumn::Name => {}
            ListingColumn::Size => {
                ui.label(if is_dir {
                    String::new()
                } else {
                    crate::file_browser::format_size(entry.size)
                });
            }
            ListingColumn::Type => {
                ui.label(entry_kind_label(entry.kind));
            }
            ListingColumn::Modified => {
                ui.label(modified_label(entry.modified, now));
            }
            ListingColumn::Permissions => {
                ui.label(entry.permissions.as_deref().unwrap_or("\u{2014}"));
            }
        }
    }
    ui.end_row();
}

/// The hover card on a listing row: the facts the columns abbreviate or cut
/// off; see [`crate::controllers::entry_details`].
pub(super) fn entry_hover_card(
    ui: &mut eframe::egui::Ui,
    entry: &crate::file_browser::DirEntryInfo,
    now: std::time::SystemTime,
) {
    use crate::controllers::entry_details::{entry_details, EntryFacts};
    let relative = modified_label(entry.modified, now);
    let rows = entry_details(EntryFacts {
        kind: entry.kind,
        size: entry.size,
        symlink_target: entry.symlink_target.as_deref(),
        permissions: entry.permissions.as_deref(),
        modified: entry.modified.map(crate::terminal_history::local_stamp),
        modified_relative: &relative,
    });
    ui.label(eframe::egui::RichText::new(&entry.name).strong());
    eframe::egui::Grid::new("entry-hover-card")
        .num_columns(2)
        .spacing([10.0, 2.0])
        .show(ui, |ui| {
            for (label, value) in rows {
                ui.label(eframe::egui::RichText::new(label).weak());
                ui.label(value);
                ui.end_row();
            }
        });
}

/// A file name is not prose. Wrapping one across three lines to fit a narrow
/// pane is unreadable and makes the rows different heights, so every listing
/// extends its text and lets its container scroll sideways instead.
///
/// This has to be said explicitly: the default comes from the layout, and both
/// `ui.columns` and the sidebar hand their children a vertical one, whose
/// default is `Wrap`.
pub(super) fn extend_listing_text(ui: &mut eframe::egui::Ui) {
    ui.style_mut().wrap_mode = Some(eframe::egui::TextWrapMode::Extend);
    if skin(ui.ctx()).is_some() {
        // A listing is read by the screenful, so its rows stay as low as they
        // are in the Legacy Look.
        ui.spacing_mut().interact_size.y = 18.0;
        ui.spacing_mut().button_padding = eframe::egui::vec2(4.0, 0.0);
    }
}

/// Screen-reader name for the invisible widget the active terminal holds egui
/// focus with. It exists so that focus lands on a real, node-bearing widget —
/// see the comment at its one call site in `show_terminal` for why a synthetic
/// id aborted the process.
pub const TERMINAL_KEYBOARD_ACCESSIBLE_NAME: &str = "Terminal keyboard";

/// Which navigation button the local files pane's header was clicked on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LocalFilesNav {
    Up,
    Home,
    Refresh,
}

/// Screen-reader name for the files pane's keyboard owner. See
/// [`remote_files_keyboard_id`].
pub const REMOTE_FILES_KEYBOARD_ACCESSIBLE_NAME: &str = "Files pane keyboard";

/// Width left for tabs after reserving the launcher and its gap. Keeping
/// this reservation outside the clipped tab area makes the launcher reachable
/// even when tab labels overflow a narrow window.
pub fn reserved_tab_strip_width(available: f32, launcher: f32, spacing: f32) -> f32 {
    (available - launcher - spacing).max(0.0)
}
