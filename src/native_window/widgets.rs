//! Listing keyboard, dialog focus ring, drop zones, rename.

use super::*;

/// A list's keyboard owner: a real, node-bearing widget over `area`, sensing
/// no pointer input so it cannot swallow a row click, named `name` for a
/// screen reader. `take` focuses it, through its response, so focus never
/// names a widget that is not in the tree. While it holds the keyboard the
/// arrows and Escape are the list's, not egui's focus moves; Tab is the
/// list's too when `keep_tab` (a list with a second pane to switch to).
/// Returns whether it holds the keyboard. Every keyboard-driven list (Remote
/// files, saved sessions, the SFTP workspace) is one of these.
pub(super) fn listing_keyboard_owner(
    ui: &mut eframe::egui::Ui,
    area: eframe::egui::Rect,
    id: eframe::egui::Id,
    name: &str,
    take: bool,
    keep_tab: bool,
) -> bool {
    let keyboard = ui.interact(area, id, eframe::egui::Sense::focusable_noninteractive());
    keyboard.widget_info(|| {
        eframe::egui::WidgetInfo::labeled(eframe::egui::WidgetType::Other, ui.is_enabled(), name)
    });
    if take {
        keyboard.request_focus();
    }
    let owned = ui.ctx().memory(|memory| memory.focused() == Some(id));
    if owned {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                eframe::egui::EventFilter {
                    tab: keep_tab,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            )
        });
    }
    owned
}

/// Escape from a list with nothing left to clear: hand the keyboard straight
/// to the terminal when one is drawn this frame (left with nobody, the next
/// key typed would be lost before the terminal took focus back), otherwise
/// let it go. The Escape is spent here.
pub(super) fn leave_listing(ui: &mut eframe::egui::Ui, id: eframe::egui::Id, terminal_shown: bool) {
    ui.input_mut(|input| {
        input.consume_key(eframe::egui::Modifiers::NONE, eframe::egui::Key::Escape)
    });
    ui.memory_mut(|memory| {
        if terminal_shown {
            memory.request_focus(terminal_keyboard_id());
        } else {
            memory.surrender_focus(id);
        }
    });
}

/// The file-manager keys pressed in `events`, as what a focused listing
/// should do; see [`crate::controllers::listing_keys`].
pub(super) fn listing_key_actions(
    events: &[eframe::egui::Event],
) -> Vec<crate::controllers::listing_keys::ListingAction> {
    use crate::controllers::listing_keys::{listing_action, Held, ListingKey};
    use eframe::egui::{Event, Key};
    events
        .iter()
        .filter_map(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return None;
            };
            let key = match key {
                Key::ArrowUp => ListingKey::Up,
                Key::ArrowDown => ListingKey::Down,
                Key::Home => ListingKey::Home,
                Key::End => ListingKey::End,
                Key::Enter => ListingKey::Enter,
                Key::Backspace => ListingKey::Backspace,
                Key::F2 => ListingKey::F2,
                Key::F5 => ListingKey::F5,
                Key::Delete => ListingKey::Delete,
                Key::Escape => ListingKey::Escape,
                Key::Tab => ListingKey::Tab,
                Key::ArrowLeft => ListingKey::Left,
                Key::ArrowRight => ListingKey::Right,
                _ => return None,
            };
            let held = Held {
                shift: modifiers.shift,
                ctrl: modifiers.ctrl || modifiers.command,
                alt: modifiers.alt,
            };
            listing_action(key, held)
        })
        .collect()
}

/// Who held the keyboard when a dialog opened, kept in egui's temporary data
/// under the dialog's id until it closes.
#[derive(Clone, Copy)]
pub(super) struct DialogOpener(pub(super) crate::controllers::dialog_focus::KeyboardOwner);

/// On the frame a dialog first shows, note who held the keyboard and give it
/// to `widget`, the dialog's default button or its text field. Later frames
/// leave focus alone, so Tab can move between the dialog's buttons; asking
/// every frame pinned it to one. See [`crate::controllers::dialog_focus`].
pub(super) fn dialog_take_keyboard(dialog: eframe::egui::Id, widget: &eframe::egui::Response) {
    use crate::controllers::dialog_focus::KeyboardOwner;
    let ctx = &widget.ctx;
    if ctx
        .data(|data| data.get_temp::<DialogOpener>(dialog))
        .is_some()
    {
        return;
    }
    let owner = match ctx.memory(|memory| memory.focused()) {
        Some(id) if id == terminal_keyboard_id() => KeyboardOwner::Terminal,
        Some(id) if id == remote_files_keyboard_id() => KeyboardOwner::RemoteFiles,
        Some(id) if id == sessions_keyboard_id() => KeyboardOwner::Sessions,
        Some(id) if id == workspace_keyboard_id() => KeyboardOwner::Workspace,
        _ => KeyboardOwner::Other,
    };
    ctx.data_mut(|data| data.insert_temp(dialog, DialogOpener(owner)));
    widget.request_focus();
}

/// A dialog's first and last focusable widgets, noted each frame it shows.
/// Tab past the last goes back to the first, and Shift+Tab before the first
/// to the last ([`wrap_dialog_tab`]), rather than leaving the dialog for the
/// window behind it, where the keyboard went to a widget that cannot be
/// seen under the scrim and the next Tab landed anywhere.
#[derive(Clone, Copy)]
pub(super) struct DialogRing {
    pub(super) first: eframe::egui::Id,
    pub(super) last: eframe::egui::Id,
}

pub(super) fn dialog_ring_id() -> eframe::egui::Id {
    eframe::egui::Id::new("openxterm-dialog-focus-ring")
}

pub(super) fn dialog_focus_ring(first: &eframe::egui::Response, last: &eframe::egui::Response) {
    first.ctx.data_mut(|data| {
        data.insert_temp(
            dialog_ring_id(),
            DialogRing {
                first: first.id,
                last: last.id,
            },
        )
    });
}

/// Before egui sees the input: a Tab that would leave the dialog drawn last
/// frame moves to its other end instead. Only while one of the dialog's
/// ends has the keyboard, so a dialog that closed last frame changes
/// nothing.
pub(super) fn wrap_dialog_tab(ctx: &eframe::egui::Context, events: &mut Vec<eframe::egui::Event>) {
    use crate::controllers::dialog_focus::{tab_wraps_to, RingEnd};
    use eframe::egui::{Event, Key};

    let ring = ctx.data_mut(|data| {
        let ring = data.get_temp::<DialogRing>(dialog_ring_id());
        data.remove::<DialogRing>(dialog_ring_id());
        ring
    });
    let Some(ring) = ring else {
        return;
    };
    let Some(focused) = ctx.memory(|memory| memory.focused()) else {
        return;
    };
    let mut target = None;
    events.retain(|event| match event {
        Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } if target.is_none() && !modifiers.ctrl && !modifiers.alt && !modifiers.command => {
            match tab_wraps_to(focused == ring.first, focused == ring.last, modifiers.shift) {
                Some(RingEnd::First) => target = Some(ring.first),
                Some(RingEnd::Last) => target = Some(ring.last),
                None => return true,
            }
            false
        }
        _ => true,
    });
    if let Some(target) = target {
        ctx.memory_mut(|memory| memory.request_focus(target));
    }
}

/// Escape pressed this frame, taken so nothing behind the dialog (a listing,
/// the terminal) also acts on it.
pub(super) fn dialog_escape(ctx: &eframe::egui::Context) -> bool {
    ctx.input_mut(|input| {
        input.consume_key(eframe::egui::Modifiers::NONE, eframe::egui::Key::Escape)
    })
}

/// The dialog's default button, of its two answers.
pub(super) fn dialog_default<'a>(
    dialog: crate::controllers::dialog_focus::Dialog,
    confirm: &'a eframe::egui::Response,
    cancel: &'a eframe::egui::Response,
) -> &'a eframe::egui::Response {
    match crate::controllers::dialog_focus::default_button(dialog) {
        crate::controllers::dialog_focus::DialogButton::Confirm => confirm,
        crate::controllers::dialog_focus::DialogButton::Cancel => cancel,
    }
}

/// Dim the window behind a dialog and swallow clicks that miss it.
///
/// Written before egui had a modal of its own, as the nearest equivalent: a
/// full-screen area that paints a scrim and senses clicks, so a click outside
/// the dialog is absorbed instead of reaching whatever it landed on. The caller
/// raises its dialog with `Context::move_to_top` afterwards rather than relying
/// on the two areas' relative z-order, which depends on interaction history.
///
/// It blocks the pointer, not the keyboard: a global shortcut still fires. That
/// is worth knowing, but the case this exists for - a stray click behind a
/// confirmation for something irreversible - is the pointer one.
pub fn paint_modal_scrim(ctx: &eframe::egui::Context, id: eframe::egui::Id) {
    use eframe::egui::{Area, Color32, Order, Sense};

    let screen = ctx.content_rect();
    Area::new(id.with("modal-scrim"))
        .order(Order::Middle)
        .interactable(true)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            ui.painter().rect_filled(
                screen,
                0.0,
                // Enough to read as "this is not what you should be clicking",
                // not so much that the context behind the dialog is lost.
                Color32::from_black_alpha(if ui.visuals().dark_mode { 96 } else { 64 }),
            );
            ui.allocate_response(screen.size(), Sense::click_and_drag());
        });
}

/// Make an already-drawn row a drag source for a file transfer.
///
/// Registered *after* the widget that painted the row, over the same rect, and
/// that order is load-bearing: egui's `hit_test_on_close` resolves overlapping
/// widgets with `.last()`, so the most recently registered sensing widget wins
/// both the click and the drag. The row's painter therefore stops receiving
/// clicks, and this response becomes the only one worth reading - which is why
/// callers must take `clicked()` from here and ignore whatever the label
/// returned.
///
/// While the drag is live the payload is set every frame, which is what egui
/// expects, and the row is dimmed so it is obvious which entry is in flight.
pub(super) fn draggable_file_row(
    ui: &mut eframe::egui::Ui,
    rect: eframe::egui::Rect,
    id: eframe::egui::Id,
    payload: impl FnOnce() -> FileDragPayload,
) -> eframe::egui::Response {
    let response = ui.interact(rect, id, eframe::egui::Sense::click_and_drag());
    if ui.ctx().is_being_dragged(id) {
        eframe::egui::DragAndDrop::set_payload(ui.ctx(), payload());
        ui.painter()
            .rect_filled(rect, 2.0, translucent(ui.visuals().selection.bg_fill, 0.35));
    }
    response
}

/// An answer to "this name already exists in the destination".
#[derive(Clone, Copy, Debug)]
pub(super) enum ConflictChoice {
    Overwrite,
    Rename,
    Skip,
}

/// Ask what to do about a transfer whose name is already taken, wrapped so
/// it fits the narrow side panel as well as the workspace.
pub(super) fn conflict_prompt(
    ui: &mut eframe::egui::Ui,
    pending: &PendingDualPaneTransfer,
) -> Option<ConflictChoice> {
    let mut choice = None;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            eframe::egui::Color32::from_rgb(230, 160, 60),
            format!(
                "'{}' already exists in the destination",
                pending.destination
            ),
        );
        if ui.button("Overwrite").clicked() {
            choice = Some(ConflictChoice::Overwrite);
        }
        if ui
            .button(format!("Save as '{}'", pending.renamed_destination))
            .clicked()
        {
            choice = Some(ConflictChoice::Rename);
        }
        if ui.button("Skip").clicked() {
            choice = Some(ConflictChoice::Skip);
        }
    });
    choice
}

/// The folder picker's answer: a folder, `None` when cancelled, or why
/// there was no picker to ask.
pub(super) type FolderPick = Result<Option<std::path::PathBuf>, String>;

/// The file picker's answer: the files chosen, empty when cancelled.
pub(super) type FilesPick = Result<Vec<std::path::PathBuf>, String>;

/// A transfer row in the Remote files sidebar, copied out of the queue so the
/// footer can draw it while `self` is borrowed elsewhere.
pub(super) struct SidebarTransfer {
    pub(super) id: TransferId,
    pub(super) label: String,
    pub(super) status: TransferStatus,
    pub(super) bytes: u64,
    pub(super) total: Option<u64>,
    pub(super) error: Option<String>,
    /// The session and plan to run again, when the session is still known.
    pub(super) retry: Option<(String, FileOperationPlan)>,
}

/// A remote entry being renamed in place in the files sidebar.
#[derive(Clone, Debug)]
pub(super) struct InlineRename {
    pub(super) path: std::path::PathBuf,
    /// The name as typed so far.
    pub(super) name: String,
    /// Focus the field (and select the name) on the next frame.
    pub(super) focus: bool,
    /// Committed or abandoned; dropped at the end of the frame.
    pub(super) done: bool,
}

impl InlineRename {
    pub(super) fn of(path: &std::path::Path, name: &str) -> Self {
        Self {
            path: path.to_path_buf(),
            name: name.to_string(),
            focus: true,
            done: false,
        }
    }
}

/// How many characters of `name` a rename starts with selected: all but the
/// extension of a file, so the common edit keeps it. A leading dot is part of
/// a hidden name, not an extension, and a folder's name has none.
pub fn rename_stem_chars(name: &str, directory: bool) -> usize {
    let total = name.chars().count();
    if directory {
        return total;
    }
    match name.rfind('.') {
        Some(index) if index > 0 => name[..index].chars().count(),
        _ => total,
    }
}

/// Whether a click on a sidebar folder row opens the folder, by the
/// single-click preference.
pub(super) fn opens_folder(single_click_open: bool, row: &eframe::egui::Response) -> bool {
    if single_click_open {
        row.clicked()
    } else {
        row.double_clicked()
    }
}

/// Mark a pane as a drop target for a file dragged from the other one.
///
/// Paints an outline while a droppable payload is over it - a drop with no
/// feedback is indistinguishable from a drop that did nothing - and returns the
/// path to transfer once the pointer is released.
pub(super) fn file_drop_zone(
    ui: &mut eframe::egui::Ui,
    rect: eframe::egui::Rect,
    id: eframe::egui::Id,
    onto_remote: bool,
) -> Option<std::path::PathBuf> {
    if !rect.is_positive() {
        return None;
    }
    let response = ui.interact(rect, id, eframe::egui::Sense::hover());
    let droppable = |payload: &FileDragPayload| {
        file_drop_action(payload.from_remote, onto_remote) != FileDropAction::None
    };
    if response
        .dnd_hover_payload::<FileDragPayload>()
        .is_some_and(|payload| droppable(&payload))
    {
        outline_inside(ui, rect);
    }
    response
        .dnd_release_payload::<FileDragPayload>()
        .filter(|payload| droppable(payload))
        .map(|payload| payload.path.clone())
}

/// What a file dragged in from the desktop would be dropped into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropHighlight {
    /// The folder row at this index in the list given.
    Folder(usize),
    /// The listing itself: its current folder.
    Listing,
}

/// Where a drop at `pointer` would land in a listing occupying `listing`, with
/// folder rows at `folders`. A pointer outside the listing is not this
/// listing's drop. With no position at all (native Wayland gives none) the
/// listing as a whole is the target, as it always was.
pub fn drop_target_at(
    pointer: Option<eframe::egui::Pos2>,
    listing: eframe::egui::Rect,
    folders: &[eframe::egui::Rect],
) -> Option<DropHighlight> {
    let Some(pointer) = pointer else {
        return Some(DropHighlight::Listing);
    };
    if !listing.contains(pointer) {
        return None;
    }
    // A row is its whole line across the listing, not only its label: the
    // name may be short, and the drop is aimed at the line. Each line also
    // reaches halfway into the gap on either side, so a drop that misses
    // between two folders goes into the nearer one rather than falling
    // through to the folder on screen.
    Some(
        folders
            .iter()
            .position(|row| {
                (row.top() - FOLDER_ROW_SLACK..=row.bottom() + FOLDER_ROW_SLACK)
                    .contains(&pointer.y)
            })
            .map_or(DropHighlight::Listing, DropHighlight::Folder),
    )
}

/// How far a folder row's drop band reaches past its label: half the
/// listings' 4-point row gap, and a little over for rounding.
pub(super) const FOLDER_ROW_SLACK: f32 = 2.5;

/// Outline where a drag from the desktop would drop in a remote listing, and
/// return the folder the files would go into. `folders` are the listing's
/// folder rows (their rects, a little wider than the label, and paths).
pub(super) fn outline_drop_target(
    ui: &eframe::egui::Ui,
    pointer: Option<eframe::egui::Pos2>,
    listing: eframe::egui::Rect,
    current: &std::path::Path,
    folders: &[(eframe::egui::Rect, std::path::PathBuf)],
) -> Option<std::path::PathBuf> {
    let rects: Vec<eframe::egui::Rect> = folders.iter().map(|(rect, _)| *rect).collect();
    match drop_target_at(pointer, listing, &rects)? {
        DropHighlight::Folder(index) => {
            let (rect, path) = &folders[index];
            outline_folder_row(ui, listing, *rect);
            Some(path.clone())
        }
        DropHighlight::Listing => {
            outline_inside(ui, listing);
            Some(current.to_path_buf())
        }
    }
}

/// The stroke that marks where a drop would land.
pub(super) fn drop_outline_stroke(ui: &eframe::egui::Ui) -> eframe::egui::Stroke {
    eframe::egui::Stroke::new(1.5_f32, ui.visuals().selection.stroke.color)
}

/// Outline `rect` with the whole stroke inside it. A stroke is centred on
/// the rect's edge, so drawn on the edge of a clipped region half of it (all
/// of it, after rounding at a fractional scale) is cut off.
pub(super) fn outline_inside(ui: &eframe::egui::Ui, rect: eframe::egui::Rect) {
    let stroke = drop_outline_stroke(ui);
    ui.painter().with_clip_rect(rect).rect_stroke(
        rect.shrink(stroke.width + 0.5),
        2.0,
        stroke,
        eframe::egui::StrokeKind::Middle,
    );
}

/// Outline a folder row across the whole width of `listing`, not only its
/// label: the drop is aimed at the line.
pub(super) fn outline_folder_row(
    ui: &eframe::egui::Ui,
    listing: eframe::egui::Rect,
    row: eframe::egui::Rect,
) {
    let line = eframe::egui::Rect::from_x_y_ranges(listing.x_range(), row.y_range());
    outline_inside(ui, line.intersect(listing));
}

/// The listings' scroll area. Not dragged to scroll: in a file listing a
/// drag picks up a row (and the wheel and the bar still scroll).
pub(super) fn listing_scroll_area(id: impl eframe::egui::AsIdSalt) -> eframe::egui::ScrollArea {
    eframe::egui::ScrollArea::both()
        .auto_shrink([false; 2])
        .scroll_source(eframe::egui::scroll_area::ScrollSource {
            drag: eframe::egui::scroll_area::DragScroll::Never,
            ..Default::default()
        })
        .id_salt(id)
}

/// A listing's rows, kept off the scroll area's edges so a row's hover and
/// selection frame is not clipped there.
pub(super) fn listing_rows<R>(
    ui: &mut eframe::egui::Ui,
    add_rows: impl FnOnce(&mut eframe::egui::Ui) -> R,
) -> R {
    eframe::egui::Frame::new()
        .inner_margin(eframe::egui::Margin::symmetric(3, 2))
        .show(ui, add_rows)
        .inner
}

/// While a remote row is being dragged within the window, outline the folder
/// row under the pointer that it would move into. On release there, the
/// entry and the folder.
pub(super) fn remote_move_drop(
    ui: &eframe::egui::Ui,
    listing: eframe::egui::Rect,
    folders: &[(eframe::egui::Rect, std::path::PathBuf)],
) -> Option<(Vec<std::path::PathBuf>, std::path::PathBuf)> {
    let payload = eframe::egui::DragAndDrop::payload::<FileDragPayload>(ui.ctx())?;
    if !payload.from_remote {
        return None;
    }
    let pointer = ui.ctx().pointer_latest_pos()?;
    let rects: Vec<eframe::egui::Rect> = folders.iter().map(|(rect, _)| *rect).collect();
    let DropHighlight::Folder(index) = drop_target_at(Some(pointer), listing, &rects)? else {
        return None;
    };
    let (row, folder) = &folders[index];
    // Entries that can go there: not the folder itself, nor anything it is
    // already in.
    let moving: Vec<std::path::PathBuf> = payload
        .paths()
        .filter(|path| {
            crate::controllers::remote_move::moved_into(
                &path.to_string_lossy(),
                &folder.to_string_lossy(),
            )
            .is_some()
        })
        .cloned()
        .collect();
    if moving.is_empty() {
        return None;
    }
    outline_folder_row(ui, listing, *row);
    if ui.input(|input| input.pointer.any_released()) {
        eframe::egui::DragAndDrop::clear_payload(ui.ctx());
        return Some((moving, folder.clone()));
    }
    None
}
