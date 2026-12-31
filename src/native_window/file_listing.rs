//! The SFTP workspace's remote listing: one row per entry, with its menu,
//! drag, and the background menu.

use super::*;

/// What the listing's rows and background menu asked for.
#[derive(Default)]
pub(super) struct FileListingActions {
    pub(super) prompt: Option<SftpEntryPrompt>,
    pub(super) download: Option<std::path::PathBuf>,
    pub(super) edit_locally: Option<(String, String)>,
    pub(super) enter: Option<String>,
    pub(super) select: Option<String>,
    pub(super) go_up: bool,
}

/// Draw the listing. Returns the listing's inner rect (the drop target)
/// and what was asked for; folder rows are collected into `folder_rows`
/// for drops onto them.
#[allow(clippy::too_many_arguments)]
pub(super) fn remote_file_listing(
    ui: &mut eframe::egui::Ui,
    browser: &FileBrowser,
    entries: &[&crate::file_browser::DirEntryInfo],
    keyed: bool,
    scroll_to: Option<String>,
    now: std::time::SystemTime,
    remote_session: &Option<String>,
    folder_rows: &mut Vec<(eframe::egui::Rect, std::path::PathBuf)>,
) -> (eframe::egui::Rect, FileListingActions) {
    use eframe::egui::{Grid, RichText};
    use egui_phosphor::regular as ph;
    let mut prompt: Option<SftpEntryPrompt> = None;
    let mut download: Option<std::path::PathBuf> = None;
    let mut edit_locally: Option<(String, String)> = None;
    let mut enter: Option<String> = None;
    let mut select: Option<String> = None;
    let mut go_up = false;
    let listing = listing_scroll_area("file-browser-entries").show(ui, |ui| {
        listing_rows(ui, |ui| {
            let columns = file_listing_columns(ui, 16.0);
            Grid::new("file_browser_entries")
                .num_columns(columns.len())
                .striped(true)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    file_listing_header(ui, &columns);

                    // Unless already at the filesystem root, where there
                    // is nowhere to go up to.
                    if browser.path().parent().is_some() && file_listing_parent_row(ui, &columns) {
                        go_up = true;
                    }

                    for entry in entries {
                        let path = browser.path().join(&entry.name);
                        let selected = browser.selected_path() == Some(path.as_path());
                        let is_dir = entry.kind == EntryKind::Directory;
                        let rect = ui
                            .selectable_label(
                                selected,
                                format!("{} {}", file_entry_icon(entry.kind), entry.display_name()),
                            )
                            .rect;
                        if is_dir {
                            folder_rows.push((rect, path.clone()));
                        }
                        // Painted above, interacted with only here - the
                        // later registration wins the hit test. Only a
                        // remote listing is draggable: dragging between two
                        // views of the same local filesystem would be a copy
                        // onto itself.
                        let row = if remote_session.is_some() {
                            draggable_file_row(
                                ui,
                                rect,
                                ui.make_persistent_id(("remote-row", &entry.name)),
                                || FileDragPayload {
                                    from_remote: true,
                                    path: path.clone(),
                                    more: Vec::new(),
                                },
                            )
                        } else {
                            ui.interact(
                                rect,
                                ui.make_persistent_id(("local-listing-row", &entry.name)),
                                eframe::egui::Sense::click(),
                            )
                        };
                        if keyed && selected {
                            ui.painter().rect_stroke(
                                rect.expand(1.0),
                                2.0,
                                ui.visuals().selection.stroke,
                                eframe::egui::StrokeKind::Middle,
                            );
                        }
                        if scroll_to.as_deref() == Some(entry.name.as_str()) {
                            row.scroll_to_me(None);
                        }
                        let row = row.on_hover_ui(|ui| {
                            entry_hover_card(ui, entry, now);
                            match row_open(entry.kind, remote_session.is_some()) {
                                RowOpen::Enter => {
                                    ui.label(RichText::new("Double-click to open").weak());
                                }
                                RowOpen::Edit => {
                                    ui.label(RichText::new("Double-click to edit").weak());
                                }
                                RowOpen::Nothing => {}
                            }
                        });
                        // Remote listings only: every path here comes from
                        // the row the menu was opened on, never from typing.
                        if let Some(session) = &remote_session {
                            context_menu(&row, |ui| {
                                if ui
                                    .button(format!("{} Download", ph::DOWNLOAD_SIMPLE))
                                    .clicked()
                                {
                                    download = Some(path.clone());
                                    ui.close();
                                }
                                if !is_dir
                                    && ui
                                        .button(format!("{} Edit locally", ph::PENCIL_SIMPLE))
                                        .on_hover_text(
                                            "Download the file, open it in $EDITOR, \
                                             and offer to upload edits",
                                        )
                                        .clicked()
                                {
                                    edit_locally =
                                        Some((session.clone(), path.display().to_string()));
                                    ui.close();
                                }
                                ui.separator();
                                for action in [SftpPromptAction::Rename, SftpPromptAction::Delete] {
                                    if ui.button(action.menu_label()).clicked() {
                                        prompt = Some(entry_prompt(session, action, &path, is_dir));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui
                                    .button(SftpPromptAction::NewFolder.menu_label())
                                    .clicked()
                                {
                                    prompt = Some(new_folder_prompt(session, browser.path()));
                                    ui.close();
                                }
                            });
                        }
                        if row.clicked() {
                            select = Some(entry.name.clone());
                        }
                        // A link opens as a folder too: the host decides
                        // whether it is one, and says so if not.
                        if row.double_clicked() {
                            match row_open(entry.kind, remote_session.is_some()) {
                                RowOpen::Enter => enter = Some(entry.name.clone()),
                                RowOpen::Edit => {
                                    edit_locally = remote_session.as_ref().map(|session| {
                                        (session.clone(), path.display().to_string())
                                    });
                                }
                                RowOpen::Nothing => {}
                            }
                        }
                        file_listing_cells(ui, entry, now, &columns);
                    }
                });
            if entries.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("Nothing here.").weak());
            }
            // The directory background, for a right-click that is not on any
            // row. Whatever space the rows left over - which may be none, in
            // a full listing, so New folder is on the toolbar and the row
            // menus too rather than only here.
            if remote_session.is_some() {
                let background =
                    ui.allocate_response(ui.available_size(), eframe::egui::Sense::click());
                context_menu(&background, |ui| {
                    if ui
                        .button(SftpPromptAction::NewFolder.menu_label())
                        .clicked()
                    {
                        if let Some(session) = &remote_session {
                            prompt = Some(new_folder_prompt(session, browser.path()));
                        }
                        ui.close();
                    }
                });
            }
        })
    });
    (
        listing.inner_rect,
        FileListingActions {
            prompt,
            download,
            edit_locally,
            enter,
            select,
            go_up,
        },
    )
}
