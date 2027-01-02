//! Sessions sidebar, groups and session actions.

use super::*;

/// A session group's header. In the modern look its arrow is the caret every
/// other menu and list here uses.
fn group_header(
    ui: &eframe::egui::Ui,
    title: eframe::egui::RichText,
) -> eframe::egui::CollapsingHeader<'static> {
    let header = eframe::egui::CollapsingHeader::new(match skin(ui.ctx()) {
        Some(_) => title.font(medium(12.5)),
        None => title,
    });
    match skin(ui.ctx()) {
        Some(skin) => header.icon(move |ui, openness, response| {
            let glyph = if openness > 0.5 {
                egui_phosphor::regular::CARET_DOWN
            } else {
                egui_phosphor::regular::CARET_RIGHT
            };
            ui.painter().text(
                response.rect.center(),
                eframe::egui::Align2::CENTER_CENTER,
                glyph,
                eframe::egui::FontId::proportional(12.0),
                skin.weak,
            );
        }),
        None => header,
    }
}

impl NativeWorkstationApp {
    /// Movable, resizable Edit-group popover: color, rename, and the two
    /// lock toggles. Save commits, Cancel/Escape dismisses.
    pub(super) fn show_group_edit_window(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{self, Key, Window};

        if self.sessions_view.group_edit.is_none() {
            return;
        }
        let mut decision: Option<bool> = None; // Some(true)=save, Some(false)=cancel
        let center = ctx.content_rect().center();
        Window::new("Edit group")
            .collapsible(false)
            .resizable(true)
            .movable(true)
            .default_width(320.0)
            .default_pos(center)
            .pivot(eframe::egui::Align2::CENTER_CENTER)
            .show(ctx, |ui| {
                let edit = self
                    .sessions_view
                    .group_edit
                    .as_mut()
                    .expect("group edit state");
                egui::Grid::new("group-edit-grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut edit.name);
                        ui.end_row();

                        ui.label("Color");
                        ui.horizontal(|ui| {
                            let mut rgb = edit.color.unwrap_or([120, 140, 170]);
                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                edit.color = Some(rgb);
                            }
                            if edit.color.is_some() && ui.button("Clear").clicked() {
                                edit.color = None;
                            }
                        });
                        ui.end_row();

                        ui.label("Locks");
                        ui.vertical(|ui| {
                            checkbox(ui, &mut edit.locks.reorder, "Lock reordering");
                            checkbox(ui, &mut edit.locks.additions, "Lock adding new sessions");
                        });
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button(ui.ctx(), "Save")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
            });
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            decision = Some(false);
        }
        match decision {
            Some(true) => {
                if let Some(edit) = self.sessions_view.group_edit.take() {
                    self.commit_group_edit(edit);
                }
            }
            Some(false) => self.sessions_view.group_edit = None,
            None => {}
        }
    }

    /// Modal to move the session in `sessions_view.moving` into a freshly named
    /// group. Enter or Move commits; Escape or Cancel dismisses.
    pub(super) fn show_session_move_window(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{Align2, Key, Window};

        let Some((session, _)) = self.sessions_view.moving.clone() else {
            return;
        };
        let mut decision: Option<bool> = None; // Some(true)=move, Some(false)=cancel
        Window::new("Move to new group")
            .collapsible(false)
            .resizable(true)
            .movable(true)
            .default_pos(ctx.content_rect().center())
            .pivot(Align2::CENTER_CENTER)
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label(format!("New group for \u{201c}{session}\u{201d}:"));
                let (_, draft) = self.sessions_view.moving.as_mut().expect("move state");
                let edit = ui.text_edit_singleline(draft);
                edit.request_focus();
                if edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    decision = Some(true);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(primary_button(ui.ctx(), "Move")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
            });
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            decision = Some(false);
        }
        match decision {
            Some(true) => {
                if let Some((session, draft)) = self.sessions_view.moving.take() {
                    let folder = draft.trim();
                    if !folder.is_empty() {
                        if let Err(error) = self.model.set_session_group(&session, folder) {
                            self.notices.error(error);
                        }
                    }
                }
            }
            Some(false) => self.sessions_view.moving = None,
            None => {}
        }
    }

    /// The saved-sessions list's keyboard: a focus owner over the rows, and
    /// the file-manager keys ([`crate::controllers::listing_keys`]) over
    /// `visible`, the sessions in drawing order. Enter connects, F2 renames,
    /// Alt+Enter edits, Delete asks first.
    pub(super) fn sessions_keyboard(
        &mut self,
        ui: &mut eframe::egui::Ui,
        list_top: f32,
        visible: &[String],
        clicked_row: bool,
        renaming_before: bool,
        action: &mut Option<SessionAction>,
    ) {
        use crate::controllers::listing_keys::{move_target, ListingAction};

        let area = eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(ui.min_rect().left(), list_top),
            eframe::egui::pos2(
                ui.min_rect().right(),
                ui.min_rect().bottom().max(list_top + 1.0),
            ),
        );
        // An inline rename ended from the keyboard leaves the keys here.
        let rename_ended = renaming_before
            && self.sessions_view.rename.is_none()
            && ui.input(|input| {
                input.key_pressed(eframe::egui::Key::Enter)
                    || input.key_pressed(eframe::egui::Key::Escape)
            });
        let requested = std::mem::take(&mut self.sessions_view.focus);
        if requested && self.sessions_view.selected.is_none() {
            self.sessions_view.selected = visible.first().cloned();
        }
        let owns = listing_keyboard_owner(
            ui,
            area,
            sessions_keyboard_id(),
            SESSIONS_KEYBOARD_ACCESSIBLE_NAME,
            clicked_row || requested || rename_ended,
            false,
        );
        if !owns {
            return;
        }
        let dialog_open = self.sessions_view.pending_delete.is_some()
            || self.dialogs.pending_quit.is_some()
            || self.sessions_view.wizard.is_some();
        if dialog_open || self.sessions_view.rename.is_some() || rename_ended {
            return;
        }
        let actions = ui.input(|input| listing_key_actions(&input.events));
        let selected = self
            .sessions_view
            .selected
            .clone()
            .filter(|name| visible.contains(name));
        for key_action in actions {
            match key_action {
                ListingAction::Move { to, .. } => {
                    let from = selected
                        .as_ref()
                        .and_then(|name| visible.iter().position(|listed| listed == name));
                    if let Some(index) = move_target(from, to, visible.len()) {
                        self.sessions_view.selected = Some(visible[index].clone());
                        self.sessions_view.scroll_to = Some(visible[index].clone());
                        ui.ctx().request_repaint();
                    }
                }
                ListingAction::Open => {
                    *action = selected.clone().map(SessionAction::Connect);
                }
                ListingAction::Properties => {
                    *action = selected.clone().map(SessionAction::Edit);
                }
                ListingAction::Rename => {
                    if let Some(name) = &selected {
                        self.sessions_view.rename = Some((name.clone(), name.clone()));
                        self.sessions_view.rename_focus = true;
                    }
                }
                ListingAction::Delete => {
                    if selected.is_some() {
                        self.sessions_view.pending_delete = selected.clone();
                    }
                }
                ListingAction::Escape => {
                    if self.sessions_view.selected.is_some() {
                        ui.input_mut(|input| {
                            input.consume_key(
                                eframe::egui::Modifiers::NONE,
                                eframe::egui::Key::Escape,
                            )
                        });
                        self.sessions_view.selected = None;
                    } else {
                        let terminal_shown = matches!(self.active_tab, TabView::Terminal(_));
                        leave_listing(ui, sessions_keyboard_id(), terminal_shown);
                    }
                }
                // Sessions have no parent folder to go to, no listing to fetch
                // again, and no second pane.
                ListingAction::Parent | ListingAction::Refresh | ListingAction::Pane(_) => {}
            }
        }
    }

    pub(super) fn show_sessions_sidebar(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{self, Color32, RichText};
        use egui_phosphor::regular as ph;

        let modern = skin(ui.ctx());
        if modern.is_some() {
            // The rows line up under their group's name and keep the width.
            ui.spacing_mut().indent = 16.0;
            ui.spacing_mut().item_spacing.y = 1.0;
        }
        ui.heading("Sessions");
        let gradients = self.prefs.shaded();

        // Precompute each session's own color so the render loop borrows
        // neither the store nor prefs while it mutates group colors.
        let groups: Vec<SidebarGroup> = self
            .model
            .grouped_sessions()
            .into_iter()
            .map(|(folder, members)| {
                let members = members
                    .into_iter()
                    .map(|(name, favorite)| SidebarSessionRow {
                        color: self.model.session_own_color(&name),
                        kind: self
                            .model
                            .session(&name)
                            .map_or(SessionKind::Ssh, |profile| profile.kind),
                        name,
                        favorite,
                    })
                    .collect();
                (folder, members)
            })
            .collect();

        // Existing group names (for the per-session "Move to group" submenu).
        let group_names: Vec<String> = groups
            .iter()
            .map(|(folder, _)| folder.clone())
            .filter(|folder| !folder.is_empty())
            .collect();

        let mut action: Option<SessionAction> = None;
        let mut group_action: Option<GroupAction> = None;
        let mut session_drop: Option<(String, String, DropZone)> = None;
        let mut prefs_dirty = false;
        let mut collapse_all = false;
        let mut expand_all = false;
        // Folders as a tree: a subfolder ("Production/Databases") sits inside
        // its parent instead of beside it, and a parent with no session of its
        // own still gets a header. Every per-folder setting stays keyed by the
        // full path.
        let mut members_by_folder: std::collections::BTreeMap<String, Vec<SidebarSessionRow>> =
            std::collections::BTreeMap::new();
        let mut ungrouped_members: Option<Vec<SidebarSessionRow>> = None;
        for (raw_folder, members) in &groups {
            let key = crate::controllers::session_tree::normalized_folder(raw_folder);
            if key.is_empty() {
                ungrouped_members
                    .get_or_insert_with(Vec::new)
                    .extend(members.iter().cloned());
            } else {
                members_by_folder
                    .entry(key)
                    .or_default()
                    .extend(members.iter().cloned());
            }
        }
        let rows = crate::controllers::session_tree::folder_rows(
            members_by_folder.keys().map(String::as_str),
        );
        let no_members: Vec<SidebarSessionRow> = Vec::new();
        // The sessions as the keys walk them: the order they are drawn in,
        // skipping collapsed groups.
        let visible: Vec<String> = {
            let collapsed = |path: &str| self.prefs.collapsed_groups.contains(path);
            let mut visible: Vec<String> = Vec::new();
            for row in &rows {
                if collapsed(&row.path)
                    || crate::controllers::session_tree::hidden_by_collapsed_parent(
                        &row.path,
                        |path| collapsed(path),
                    )
                {
                    continue;
                }
                if let Some(members) = members_by_folder.get(&row.path) {
                    visible.extend(members.iter().map(|row| row.name.clone()));
                }
            }
            if let Some(members) = &ungrouped_members {
                if !collapsed("") {
                    visible.extend(members.iter().map(|row| row.name.clone()));
                }
            }
            visible
        };
        let keyboard_owned = ui
            .ctx()
            .memory(|memory| memory.focused() == Some(sessions_keyboard_id()));
        let scroll_to = self.sessions_view.scroll_to.take();
        let mut clicked_row = false;
        let renaming_before = self.sessions_view.rename.is_some();
        let list_top = ui.cursor().top();
        for row in &rows {
            if crate::controllers::session_tree::hidden_by_collapsed_parent(&row.path, |path| {
                self.prefs.collapsed_groups.contains(path)
            }) {
                continue;
            }
            let folder = &row.path;
            let members = members_by_folder.get(folder).unwrap_or(&no_members);
            let indent = row.depth as f32 * ui.spacing().indent;
            if modern.is_some() && row.depth == 0 {
                ui.add_space(4.0);
            }
            let mut room = ui.available_rect_before_wrap();
            room.min.x += indent;
            ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
                let group_color = self.prefs.group_colors.get(folder).copied();
                let locked = self
                    .prefs
                    .group_locks
                    .get(folder)
                    .copied()
                    .unwrap_or_default()
                    .any();
                // A padlock precedes the name while the group is locked.
                let title = if locked {
                    format!("{} {}", ph::LOCK, row.name)
                } else {
                    row.name.clone()
                };
                let header = match group_color {
                    Some(color) => RichText::new(title)
                        .color(match &modern {
                            Some(skin) => session_mark(skin, color),
                            None => Color32::from_rgb(color[0], color[1], color[2]),
                        })
                        .strong(),
                    None => RichText::new(title).strong(),
                };
                // Honor the persisted collapsed state; a header click toggles it.
                let collapsed = self.prefs.collapsed_groups.contains(folder);
                let response = group_header(ui, header)
                    .open(Some(!collapsed))
                    .show(ui, |ui| {
                        show_members(
                            ui,
                            members,
                            group_color,
                            &group_names,
                            &mut self.sessions_view.selected,
                            &mut self.sessions_view.rename,
                            &mut self.sessions_view.rename_focus,
                            &mut self.sessions_view.rename_pending,
                            &mut action,
                            &mut session_drop,
                            gradients,
                            keyboard_owned,
                            scroll_to.as_deref(),
                            &mut clicked_row,
                        );
                    });
                // A primary click on the header toggles (and persists) collapse.
                if response.header_response.clicked() {
                    if collapsed {
                        self.prefs.collapsed_groups.remove(folder);
                    } else {
                        self.prefs.collapsed_groups.insert(folder.clone());
                    }
                    prefs_dirty = true;
                }
                // Right-click the group header for group-wide actions.
                context_menu(&response.header_response, |ui| {
                    // A parent holding only subfolders has nothing of its
                    // own to connect.
                    if !members.is_empty() {
                        if ui
                            .button(format!("Connect all ({})", members.len()))
                            .clicked()
                        {
                            group_action = Some(GroupAction::ConnectAll(folder.clone()));
                            ui.close();
                        }
                        ui.separator();
                    }
                    if ui.button("Edit group\u{2026}").clicked() {
                        group_action = Some(GroupAction::Edit(folder.clone()));
                        ui.close();
                    }
                    if ui.button("Ungroup sessions").clicked() {
                        group_action = Some(GroupAction::Ungroup(folder.clone()));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Collapse all groups").clicked() {
                        collapse_all = true;
                        ui.close();
                    }
                    if ui.button("Expand all groups").clicked() {
                        expand_all = true;
                        ui.close();
                    }
                });
            });
        }
        if let Some(members) = &ungrouped_members {
            if modern.is_some() {
                ui.add_space(4.0);
            }
            // Ungrouped sessions live in their own collapsible "Ungrouped"
            // group (collapse state keyed by the empty string).
            let collapsed = self.prefs.collapsed_groups.contains("");
            let response = group_header(ui, RichText::new("Ungrouped").weak())
                .id_salt("ungrouped-sessions")
                .open(Some(!collapsed))
                .show(ui, |ui| {
                    show_members(
                        ui,
                        members,
                        None,
                        &group_names,
                        &mut self.sessions_view.selected,
                        &mut self.sessions_view.rename,
                        &mut self.sessions_view.rename_focus,
                        &mut self.sessions_view.rename_pending,
                        &mut action,
                        &mut session_drop,
                        gradients,
                        keyboard_owned,
                        scroll_to.as_deref(),
                        &mut clicked_row,
                    );
                });
            if response.header_response.clicked() {
                if collapsed {
                    self.prefs.collapsed_groups.remove("");
                } else {
                    self.prefs.collapsed_groups.insert(String::new());
                }
                prefs_dirty = true;
            }
        }

        self.sessions_keyboard(
            ui,
            list_top,
            &visible,
            clicked_row,
            renaming_before,
            &mut action,
        );

        // Collapse/expand-all operate over the non-empty groups just listed.
        if collapse_all {
            // Every folder in the tree, parents with no session of their own
            // included.
            for row in &rows {
                self.prefs.collapsed_groups.insert(row.path.clone());
            }
            prefs_dirty = true;
        }
        if expand_all {
            self.prefs.collapsed_groups.clear();
            prefs_dirty = true;
        }

        if prefs_dirty {
            let _ = self.prefs.save();
        }
        if let Some(action) = action {
            self.apply_session_action(action);
        }
        if let Some(group_action) = group_action {
            self.apply_group_action(group_action);
        }
        if let Some((dragged, target, zone)) = session_drop {
            // Honor the target group's locks (reorder within / add from
            // outside). Dropping onto an ungrouped target makes a fresh group,
            // which no lock guards.
            let target_folder = self.model.session_folder(&target);
            let dragged_folder = self.model.session_folder(&dragged);
            let blocked = target_folder.as_deref().is_some_and(|group| {
                let locks = self
                    .prefs
                    .group_locks
                    .get(group)
                    .copied()
                    .unwrap_or_default();
                let same_group = dragged_folder.as_deref() == Some(group);
                !drop_allowed(locks, same_group)
            });
            if blocked {
                self.notices.error("This group is locked.".to_string());
            } else {
                let result = match zone {
                    DropZone::Onto => {
                        let name = new_group_name(&group_names);
                        self.model.group_sessions(&dragged, &target, &name)
                    }
                    DropZone::Before => self.model.move_session(&dragged, &target, false),
                    DropZone::After => self.model.move_session(&dragged, &target, true),
                };
                match result {
                    Ok(()) => {
                        self.notices.acknowledge_all();
                        self.invalidate_saved_session_bindings(None);
                    }
                    Err(error) => self.notices.error(error),
                }
            }
        }
    }

    /// Run an action chosen from a session group's header context menu.
    pub(super) fn apply_group_action(&mut self, action: GroupAction) {
        match action {
            GroupAction::ConnectAll(folder) => {
                for name in self.model.sessions_in_group(&folder) {
                    self.open_session_terminal(&name);
                }
            }
            GroupAction::Ungroup(folder) => match self.model.rename_group(&folder, "") {
                Ok(_) => {
                    self.prefs.group_colors.remove(&folder);
                    self.prefs.collapsed_groups.remove(&folder);
                    self.prefs.group_locks.remove(&folder);
                    let _ = self.prefs.save();
                    self.notices.acknowledge_all();
                    self.invalidate_saved_session_bindings(None);
                }
                Err(error) => self.notices.error(error),
            },
            GroupAction::Edit(folder) => {
                // Seed the popover from the group's current settings.
                self.sessions_view.group_edit = Some(GroupEdit {
                    color: self.prefs.group_colors.get(&folder).copied(),
                    locks: self
                        .prefs
                        .group_locks
                        .get(&folder)
                        .copied()
                        .unwrap_or_default(),
                    name: folder.clone(),
                    original: folder,
                });
            }
        }
    }

    /// Commit the Edit-group popover: apply color and locks, and - if the
    /// name changed - move all member sessions and migrate the group's color,
    /// collapsed state, and locks to the new name.
    pub(super) fn commit_group_edit(&mut self, edit: GroupEdit) {
        let GroupEdit {
            original,
            name,
            color,
            locks,
        } = edit;
        let new = name.trim().to_string();
        // Apply color + locks under the (possibly old) name first.
        match color {
            Some(rgb) => {
                self.prefs.group_colors.insert(original.clone(), rgb);
            }
            None => {
                self.prefs.group_colors.remove(&original);
            }
        }
        if locks.any() {
            self.prefs.group_locks.insert(original.clone(), locks);
        } else {
            self.prefs.group_locks.remove(&original);
        }
        // Rename if requested (and valid), carrying prefs to the new key.
        if !new.is_empty() && new != original {
            match self.model.rename_group(&original, &new) {
                Ok(_) => {
                    if let Some(color) = self.prefs.group_colors.remove(&original) {
                        self.prefs.group_colors.entry(new.clone()).or_insert(color);
                    }
                    if self.prefs.collapsed_groups.remove(&original) {
                        self.prefs.collapsed_groups.insert(new.clone());
                    }
                    if let Some(locks) = self.prefs.group_locks.remove(&original) {
                        self.prefs.group_locks.entry(new.clone()).or_insert(locks);
                    }
                    self.notices.acknowledge_all();
                    self.invalidate_saved_session_bindings(None);
                }
                Err(error) => self.notices.error(error),
            }
        }
        let _ = self.prefs.save();
    }

    /// Run a saved-session action chosen from the sidebar context menu.
    /// Editing populates the session form and switches to the SSH Sessions
    /// workspace so the form is visible; deleting also drops any live tab
    /// bindings to the removed session.
    pub(super) fn apply_session_action(&mut self, action: SessionAction) {
        match action {
            SessionAction::Connect(name) => {
                self.open_into_blank_pane(|app| app.open_session_terminal(&name))
            }
            SessionAction::ConnectInSplit(name) => self.connect_in_split(&name),
            SessionAction::Rename(name) => {
                self.sessions_view.selected = Some(name.clone());
                self.sessions_view.rename = Some((name.clone(), name));
                self.sessions_view.rename_focus = true;
            }
            SessionAction::Sftp(name) => self.open_sftp_browser(&name),
            SessionAction::CopyCommand(name) => {
                match self
                    .model
                    .session_profile(&name)
                    .ok_or_else(|| format!("session '{name}' not found"))
                    .and_then(|profile| {
                        crate::ssh::SshCommand::from_profile(&profile)
                            .map(|command| command.with_remote_command(&profile))
                            .map_err(|error| error.to_string())
                    }) {
                    Ok(command) => {
                        self.terminal_view.pending_clipboard = Some(command.command_line());
                        self.notices.acknowledge_all();
                    }
                    Err(error) => self.notices.error(error),
                }
            }
            SessionAction::CopyAddress(name) => match self.model.session_endpoint(&name) {
                Some(endpoint) => {
                    self.terminal_view.pending_clipboard = Some(endpoint);
                    self.notices.acknowledge_all();
                }
                None => self.notices.error(format!("session '{name}' not found")),
            },
            // Editing opens the same wizard, straight to the saved session's
            // own kind, so a serial or local session is edited with its own
            // fields rather than through the SSH-shaped form.
            SessionAction::TestX11(name) => self.test_session_x11(&name),
            SessionAction::Edit(name) => self.open_session_wizard_for_edit(&name),
            SessionAction::Duplicate(name) => {
                if let Err(error) = self.model.duplicate_session(&name) {
                    self.notices.error(error);
                }
            }
            SessionAction::MoveToGroup(name, folder) => {
                // Respect a locked target group's "no additions" setting when
                // moving in from a different group.
                let same_group =
                    self.model.session_folder(&name).as_deref() == Some(folder.as_str());
                let locks = self
                    .prefs
                    .group_locks
                    .get(&folder)
                    .copied()
                    .unwrap_or_default();
                if !folder.is_empty() && !drop_allowed(locks, same_group) {
                    self.notices.error("This group is locked.".to_string());
                } else if let Err(error) = self.model.set_session_group(&name, &folder) {
                    self.notices.error(error);
                } else {
                    self.notices.acknowledge_all();
                }
            }
            SessionAction::MoveToNewGroup(name) => {
                self.sessions_view.moving = Some((name, String::new()));
            }
            SessionAction::RenameCommit(old, new) => match self.model.rename_session(&old, &new) {
                Ok(()) => {
                    self.invalidate_saved_session_bindings(Some(&old));
                    self.sessions_view.selected = Some(new);
                    self.notices.acknowledge_all();
                }
                Err(error) => self.notices.error(error),
            },
            // Asked first: a saved session is the user's work, and nothing
            // brings it back.
            SessionAction::Delete(name) => self.sessions_view.pending_delete = Some(name),
        }
    }
}
