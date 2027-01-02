//! Menus, context actions and quick connect.

use super::*;

/// Set when the Settings search jumps to a group: [`settings_group`] scrolls
/// that group into view on the next frame, once.
pub(super) fn settings_jump_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-settings-jump-pending")
}

/// How long a click on an already-selected session row is held before it is
/// treated as a rename request.
///
/// egui's own double-click window is 0.3s (`MAX_DOUBLE_CLICK_DELAY`), so
/// waiting slightly longer guarantees that a second click, if one was coming,
/// has already been reported as a double-click.
pub const RENAME_CLICK_GRACE: f64 = 0.35;

/// What a click on a saved-session row should do this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SessionRowAction {
    /// Open the session. Cancels any deferred rename.
    Open,
    /// Select the row. Cancels any deferred rename.
    Select,
    /// Remember the click; it becomes a rename only if no second click
    /// arrives within [`RENAME_CLICK_GRACE`]. Carries the click time.
    DeferRename(f64),
    /// Nothing happened; leave any deferred rename pending.
    Nothing,
}

/// Decide what a saved-session row's click does.
///
/// The two halves of a double-click arrive on *different frames*: egui reports
/// `clicked()` on the first press and `double_clicked()` on the second. A
/// rename started straight from `clicked()` therefore fires before anything can
/// know a second click is coming, which is why clicking an already-selected row
/// and then double-clicking it used to open the rename editor instead of the
/// session - and why the two could ping-pong. Writing the branches as
/// `if double_clicked() ... else if clicked()` looks like a guard but is not
/// one, because the two are never true on the same frame.
///
/// So a click on the selected row is only *remembered*; it is promoted to a
/// rename by [`pending_rename_due`] once the double-click window has passed.
pub fn session_row_click(
    clicked: bool,
    double_clicked: bool,
    is_selected: bool,
    now: f64,
) -> SessionRowAction {
    if double_clicked {
        SessionRowAction::Open
    } else if clicked {
        if is_selected {
            SessionRowAction::DeferRename(now)
        } else {
            SessionRowAction::Select
        }
    } else {
        SessionRowAction::Nothing
    }
}

/// Whether a remembered click has outlived the double-click window and should
/// now become an inline rename.
pub fn pending_rename_due(clicked_at: f64, now: f64) -> bool {
    now - clicked_at >= RENAME_CLICK_GRACE
}

/// A saved-session action chosen from the sidebar's right-click menu.
/// Collected while the session list is rendered and applied afterwards, so
/// the app is not borrowed mutably while iterating the sessions.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionAction {
    Connect(String),
    /// Connect in a new pane beside the current terminal.
    ConnectInSplit(String),
    Sftp(String),
    CopyCommand(String),
    CopyAddress(String),
    TestX11(String),
    Edit(String),
    /// Start the inline rename editor on the row (as F2 does).
    Rename(String),
    Duplicate(String),
    Delete(String),
    /// Move the session (first field) into a group (second field; empty
    /// ungroups). Not part of the flat context-menu list - rendered as a
    /// submenu - but shares the deferred-action pipeline.
    MoveToGroup(String, String),
    /// Open the "new group" dialog to move the session into a fresh group.
    MoveToNewGroup(String),
    /// Commit an inline session rename: (original name, new name).
    RenameCommit(String, String),
}

impl SessionAction {
    /// The menu label for this action.
    pub fn label(&self) -> &'static str {
        match self {
            SessionAction::Connect(_) => "Connect",
            SessionAction::ConnectInSplit(_) => "Connect in split",
            SessionAction::Sftp(_) => "SFTP session",
            SessionAction::CopyCommand(_) => "Copy SSH command",
            SessionAction::CopyAddress(_) => "Copy address",
            SessionAction::TestX11(_) => "Test X11 forwarding",
            SessionAction::Edit(_) => "Edit session\u{2026}",
            SessionAction::Rename(_) => "Rename  F2",
            SessionAction::Duplicate(_) => "Duplicate session",
            SessionAction::Delete(_) => "Delete session",
            SessionAction::MoveToGroup(..) => "Move to group",
            SessionAction::MoveToNewGroup(_) => "New group\u{2026}",
            SessionAction::RenameCommit(..) => "Rename",
        }
    }
}

/// The saved-session right-click menu actions for `name`, in display order.
/// The UI draws a separator before the first "manage" action ([`Edit`]).
/// Pure, so the menu contract is unit-testable.
///
/// [`Edit`]: SessionAction::Edit
pub fn session_context_actions(name: &str) -> Vec<SessionAction> {
    vec![
        SessionAction::Connect(name.to_string()),
        SessionAction::ConnectInSplit(name.to_string()),
        SessionAction::Sftp(name.to_string()),
        SessionAction::CopyCommand(name.to_string()),
        SessionAction::CopyAddress(name.to_string()),
        SessionAction::TestX11(name.to_string()),
        SessionAction::Edit(name.to_string()),
        SessionAction::Rename(name.to_string()),
        SessionAction::Duplicate(name.to_string()),
        SessionAction::Delete(name.to_string()),
    ]
}

/// Render the application menu bar and return the command chosen this
/// frame, if any. A free function taking `&mut Ui` so it renders in a
/// headless egui frame during tests, mirroring the pure `build_menu_bar`.
/// The menu bar's keyboard cursor while a menu was opened from the
/// keyboard: which menu, which item (none until an arrow is pressed), and
/// whether the menu has been seen open yet (it opens a frame after it is
/// asked for).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MenuCursor {
    pub(super) menu: usize,
    pub(super) item: Option<usize>,
    pub(super) opened: bool,
}

pub(super) fn menu_cursor_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-menu-keyboard-cursor")
}

pub fn menu_bar_ui(
    ui: &mut eframe::egui::Ui,
    menus: &[Menu],
    open_first: bool,
) -> Option<MenuCommand> {
    use crate::controllers::command_palette::{menu_item_selectable, menu_item_step, menu_switch};
    use eframe::egui::{Key, Modifiers};

    let ctx = ui.ctx().clone();
    let mut cursor = if open_first {
        Some(MenuCursor::default())
    } else {
        ctx.data(|data| data.get_temp::<MenuCursor>(menu_cursor_id()))
    };
    // The arrows are the cursor's while it is active: egui would otherwise
    // also move the focus by them, and Right opened the menu two along.
    if cursor.is_some() {
        ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.set_focus_lock_filter(
                    focused,
                    eframe::egui::EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    },
                );
            }
        });
    }
    // The keys, taken here (the menu bar draws before the terminal) so the
    // shell behind an open menu gets none of them.
    let mut activate = false;
    let mut switch_to: Option<usize> = None;
    if let Some(at) = cursor.as_mut().filter(|cursor| cursor.opened) {
        let (down, up, left, right, enter) = ctx.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::ArrowDown),
                input.consume_key(Modifiers::NONE, Key::ArrowUp),
                input.consume_key(Modifiers::NONE, Key::ArrowLeft),
                input.consume_key(Modifiers::NONE, Key::ArrowRight),
                input.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        if let Some(menu) = menus.get(at.menu) {
            let selectable: Vec<bool> = menu.items.iter().map(menu_item_selectable).collect();
            for (pressed, down) in [(down, true), (up, false)] {
                if pressed {
                    at.item = menu_item_step(&selectable, at.item, down);
                }
            }
        }
        if left || right {
            switch_to = Some(menu_switch(at.menu, right, menus.len()));
        }
        activate = enter && at.item.is_some();
    }
    let mut chosen: Option<MenuCommand> = None;
    let mut open_menu: Option<usize> = None;
    let bar = match skin(ui.ctx()) {
        Some(_) => eframe::egui::MenuBar::new().style(menu_titles_style),
        None => eframe::egui::MenuBar::new(),
    };
    bar.ui(ui, |ui| {
        for (index, menu) in menus.iter().enumerate() {
            let keyboard_item = cursor
                .filter(|cursor| cursor.menu == index)
                .and_then(|cursor| cursor.item);
            let shown = menu_button(ui, menu.title, |ui| {
                open_menu = Some(index);
                let mut picked: Option<MenuCommand> = None;
                for (item_index, item) in menu.items.iter().enumerate() {
                    match item {
                        MenuItem::Separator => {
                            ui.separator();
                        }
                        MenuItem::Info(text) => {
                            ui.label(eframe::egui::RichText::new(text).weak());
                        }
                        MenuItem::Action {
                            label,
                            hint,
                            command,
                            enabled,
                        } => {
                            // The chord goes in the button's shortcut slot,
                            // right-aligned and dimmed, so the labels line
                            // up down the menu and the keys line up beside.
                            let button = eframe::egui::Button::new(label.as_str())
                                .shortcut_text(hint.as_str());
                            let mut response = ui.add_enabled(*enabled, button);
                            let on_cursor = keyboard_item == Some(item_index);
                            if on_cursor {
                                response = response.highlight();
                                ui.painter().rect_stroke(
                                    response.rect,
                                    2.0,
                                    ui.visuals().selection.stroke,
                                    eframe::egui::StrokeKind::Middle,
                                );
                                response.scroll_to_me(None);
                            }
                            if response.clicked() || (on_cursor && activate) {
                                picked = Some(command.clone());
                                ui.close();
                            }
                        }
                    }
                }
                picked
            });
            // Ctrl+Shift+M / F10, or Left/Right from an open menu: this menu
            // takes the keyboard, and a Space injected before next frame's
            // input (`raw_input_hook`) presses it, which is how egui opens a
            // focused menu button.
            let open_this = (open_first && index == 0) || switch_to == Some(index);
            if open_this {
                shown.response.request_focus();
                ui.ctx()
                    .data_mut(|data| data.insert_temp(menu_open_pending_id(), true));
                ui.ctx().request_repaint();
            }
            let picked = shown.inner.flatten();
            if picked.is_some() {
                chosen = picked;
            }
        }
    });
    if let Some(menu) = switch_to {
        // The open menu closes as the other opens (one menu at a time).
        ui.close();
        cursor = Some(MenuCursor {
            menu,
            item: None,
            opened: false,
        });
    } else if let Some(at) = cursor.as_mut() {
        if open_menu == Some(at.menu) {
            at.opened = true;
        } else if at.opened || chosen.is_some() {
            // Closed: chosen, Escape, or a click elsewhere.
            cursor = None;
        }
    }
    if chosen.is_some() {
        cursor = None;
    }
    ctx.data_mut(|data| match cursor {
        Some(cursor) => {
            data.insert_temp(menu_cursor_id(), cursor);
        }
        None => data.remove::<MenuCursor>(menu_cursor_id()),
    });
    chosen
}

pub(super) fn menu_open_pending_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("openxterm-menu-open-pending")
}

/// The Space that opens the menu bar's focused first menu, added to the
/// input before egui reads it. See [`menu_bar_ui`].
pub(super) fn press_pending_menu(
    ctx: &eframe::egui::Context,
    events: &mut Vec<eframe::egui::Event>,
) {
    let pending = ctx.data_mut(|data| {
        let pending = data.get_temp::<bool>(menu_open_pending_id());
        data.remove::<bool>(menu_open_pending_id());
        pending
    });
    if pending != Some(true) {
        return;
    }
    for pressed in [true, false] {
        events.push(eframe::egui::Event::Key {
            key: eframe::egui::Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: eframe::egui::Modifiers::NONE,
        });
    }
}

/// Render the persistent quick-connect field (a label plus a filter input
/// bound to `filter`) and report whether the user pressed Enter to connect
/// this frame. A free function taking `&mut Ui` so it renders headlessly in
/// tests. The caller resolves `filter` to a session and opens it.
/// What the quick-connect block was asked for this frame.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct QuickConnectAction {
    /// Enter in the filter field: open whatever it matches.
    pub submit: bool,
    /// The local-terminal button was pressed.
    pub local_terminal: bool,
    /// Down in the field: move into the sessions list below.
    pub into_list: bool,
}

pub fn quick_connect_ui(
    ui: &mut eframe::egui::Ui,
    filter: &mut String,
    focus: bool,
) -> QuickConnectAction {
    use eframe::egui;

    let modern = skin(ui.ctx());
    let field = match &modern {
        Some(skin) => {
            // The icon and the key say what the label said; its words are
            // still the field's name for a screen reader.
            let field = ui.add(
                egui::TextEdit::singleline(filter)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin {
                        left: 28,
                        right: 46,
                        top: 5,
                        bottom: 5,
                    })
                    .hint_text("Quick connect"),
            );
            accessible_name(&field, "Quick connect (Ctrl+K)");
            let (left, right) = (field.rect.left_center(), field.rect.right_center());
            ui.painter().text(
                left + egui::vec2(15.0, 0.0),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::MAGNIFYING_GLASS,
                egui::FontId::proportional(14.0),
                skin.weak,
            );
            if filter.is_empty() {
                ui.painter().text(
                    right - egui::vec2(8.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    "Ctrl+K",
                    egui::TextStyle::Small.resolve(ui.style()),
                    skin.weak,
                );
            }
            field.on_hover_text("Session, host, user, folder, or tag")
        }
        None => {
            ui.label("Quick connect (Ctrl+K)");
            ui.add(
                egui::TextEdit::singleline(filter)
                    .desired_width(f32::INFINITY)
                    .hint_text("Session, host, user, folder, or tag"),
            )
        }
    };
    if focus {
        field.request_focus();
        // Select what is there, so typing replaces it, as an address bar
        // does: Ctrl+K used to put the cursor at the end, and the new query
        // was appended to the last one.
        let mut state = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(filter.chars().count()),
            )));
        state.store(ui.ctx(), field.id);
    }
    // A single-line field gives up focus on the very frame Enter is pressed,
    // so `has_focus` alone never sees the Enter that submits it.
    // Consumed, so the session tab it opens does not receive it too.
    let submit = (field.has_focus() || field.lost_focus())
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let into_list = field.has_focus()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
    // A local shell is the one thing here that needs no saved profile, and it
    // is the most common thing to want from a session list, so it gets a
    // button of its own rather than living only in the tab strip's `+` menu.
    // The same glyph the session chooser and a local tab use.
    let icon = session_kind_icon(SessionKind::Local);
    let local_terminal = match &modern {
        Some(skin) => row_button(
            ui,
            skin,
            &Row {
                icon,
                icon_color: skin.weak,
                text: "Local terminal",
                note: "",
                selected: false,
            },
        ),
        None => ui.button(format!("{icon} Local terminal")),
    };
    let local_terminal = local_terminal
        .on_hover_text("Open a shell on this machine  Ctrl+Shift+T")
        .clicked();
    QuickConnectAction {
        submit,
        local_terminal,
        into_list,
    }
}

/// Whether a shortcut should move keyboard focus into terminal search.
pub fn should_focus_terminal_search(
    shortcut: WorkstationShortcut,
    has_active_terminal: bool,
) -> bool {
    shortcut == WorkstationShortcut::FocusTerminalSearch && has_active_terminal
}

/// A menu closes when an item closes it or on a click outside. egui's default
/// is any click, which would shut a menu of checkboxes after the first one and
/// make a click on a heading look like a choice.
fn menu_config(ctx: &eframe::egui::Context) -> eframe::egui::containers::menu::MenuConfig {
    let config = eframe::egui::containers::menu::MenuConfig::new()
        .close_behavior(eframe::egui::PopupCloseBehavior::CloseOnClickOutside);
    match skin(ctx) {
        Some(_) => config.style(menu_items_style),
        None => config,
    }
}

/// A button that opens a menu, or a submenu where it is already in one. Every
/// menu here is opened through this or [`context_menu`], so that they all
/// close alike.
pub(super) fn menu_button<'a, R>(
    ui: &mut eframe::egui::Ui,
    title: impl eframe::egui::IntoAtoms<'a>,
    contents: impl FnOnce(&mut eframe::egui::Ui) -> R,
) -> eframe::egui::InnerResponse<Option<R>> {
    use eframe::egui::containers::menu::{is_in_menu, MenuButton, SubMenuButton};

    let config = menu_config(ui.ctx());
    let (response, inner) = if is_in_menu(ui) {
        SubMenuButton::new(title).config(config).ui(ui, contents)
    } else {
        MenuButton::new(title).config(config).ui(ui, contents)
    };
    eframe::egui::InnerResponse::new(inner.map(|inner| inner.inner), response)
}

/// The menu a right-click on `response` opens. `Some` while it is open.
pub(super) fn context_menu(
    response: &eframe::egui::Response,
    contents: impl FnOnce(&mut eframe::egui::Ui),
) -> Option<eframe::egui::InnerResponse<()>> {
    let popup = eframe::egui::Popup::context_menu(response)
        .close_behavior(menu_config(&response.ctx).close_behavior);
    match skin(&response.ctx) {
        Some(_) => popup.style(menu_items_style),
        None => popup,
    }
    .show(contents)
}

/// Put `text` on the clipboard. Nothing to copy leaves what is there.
pub(super) fn copy_text(ctx: &eframe::egui::Context, text: String) {
    if !text.is_empty() {
        ctx.copy_text(text);
    }
}
