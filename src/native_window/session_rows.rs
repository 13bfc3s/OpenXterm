//! A sessions-sidebar group's rows: colour, favourite, rename, menu, drag.

use super::*;
use crate::controllers::look;
use eframe::egui::{self, Color32, RichText};
use egui_phosphor::regular as ph;

/// Renders a group's sessions. Each row is a filled frame + label wrapped in
/// one click-and-drag interaction: click connects, drag reorders (drop on a
/// row edge) or groups (drop on a row center), with a theme-colored drop
/// indicator.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_members(
    ui: &mut egui::Ui,
    members: &[SidebarSessionRow],
    group_color: Option<[u8; 3]>,
    groups: &[String],
    selected: &mut Option<String>,
    rename: &mut Option<(String, String)>,
    rename_focus: &mut bool,
    pending_rename: &mut Option<(String, f64)>,
    action: &mut Option<SessionAction>,
    drop: &mut Option<(String, String, DropZone)>,
    gradients: bool,
    keyboard_owned: bool,
    scroll_to: Option<&str>,
    clicked: &mut bool,
) {
    let modern = skin(ui.ctx());
    for row in members {
        let SidebarSessionRow {
            name,
            favorite,
            color: own,
            kind,
        } = row;
        // Inline rename: a second single click on the selected row
        // swaps in an editor. Enter/blur commits, Escape cancels.
        if rename
            .as_ref()
            .is_some_and(|(original, _)| original == name)
        {
            let (_, draft) = rename.as_mut().expect("rename state");
            let edit =
                ui.add(egui::TextEdit::singleline(draft).desired_width(ui.available_width()));
            if std::mem::take(rename_focus) {
                edit.request_focus();
            }
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                *rename = None;
            } else if edit.lost_focus() {
                if let Some((original, draft)) = rename.take() {
                    let new = draft.trim().to_string();
                    if !new.is_empty() && new != original {
                        *action = Some(SessionAction::RenameCommit(original, new));
                    }
                }
            }
            continue;
        }

        let effective = own.or(group_color);
        let is_selected = selected.as_deref() == Some(name.as_str());
        let text = if *favorite {
            format!("{} {name}", ph::STAR)
        } else {
            name.clone()
        };
        let drag_id = ui.make_persistent_id(("session-drag", name.as_str()));
        let is_dragged = ui.ctx().is_being_dragged(drag_id);

        // One full-width, left-aligned row; a selected row gets a
        // highlight fill and a bounding box.
        let render_row = |ui: &mut egui::Ui| -> egui::Rect {
            if let Some(skin) = &modern {
                // The session's color is its icon's, so the list keeps one
                // even left edge and every name one readable color.
                let size = egui::vec2(ui.available_width(), look::ROW_HEIGHT);
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let hovered = !is_dragged && ui.rect_contains_pointer(rect);
                let row = Row {
                    icon: session_kind_icon(*kind),
                    icon_color: effective.map_or(skin.weak, |color| session_mark(skin, color)),
                    text: name,
                    note: "",
                    selected: is_selected,
                };
                if is_dragged {
                    ui.painter()
                        .rect_filled(rect, look::CONTROL_RADIUS, skin.raised);
                }
                paint_row(ui, rect, skin, &row, hovered);
                if *favorite {
                    ui.painter().text(
                        rect.right_center() - egui::vec2(8.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        ph::STAR,
                        egui::FontId::proportional(13.0),
                        skin.weak,
                    );
                }
                return rect;
            }
            let fill = match (effective, is_selected) {
                (Some([r, g, b]), _) => Color32::from_rgb(r, g, b),
                (None, true) => ui.visuals().selection.bg_fill,
                // An uncolored, unselected row had no fill, so there was
                // nothing to light. It gets the idle widget fill, which
                // turns the list into a column of raised blocks.
                (None, false) => ui.visuals().widgets.inactive.weak_bg_fill,
            };
            let stroke = if is_selected {
                ui.visuals().selection.stroke
            } else {
                egui::Stroke::NONE
            };
            let text_color = effective.map(contrast_text_color);
            let rounding = egui::CornerRadius::same(4);
            let inner = egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(rounding)
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    // Above the fill, below the label, so a session's own
                    // or its group's accent color is lit rather than
                    // recolored - and `contrast_text_color` still picks
                    // the readable label color for that same accent.
                    let gloss = gloss_slot(ui, gradients);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let mut label = RichText::new(text.as_str());
                            if let Some(color) = text_color {
                                label = label.color(color);
                            }
                            ui.add(egui::Label::new(label).selectable(false).truncate());
                        },
                    );
                    gloss
                });
            paint_gloss(ui, inner.inner, inner.response.rect, rounding);
            inner.response.rect
        };

        // While dragging, float a copy at the pointer so the row stays
        // visible.
        if is_dragged {
            egui::DragAndDrop::set_payload(ui.ctx(), SessionDragPayload(name.clone()));
            let layer_id = egui::LayerId::new(egui::Order::Tooltip, drag_id);
            let rect = ui
                .scope_builder(egui::UiBuilder::new().layer_id(layer_id), |ui| {
                    render_row(ui)
                })
                .inner;
            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                let delta = pointer - rect.center();
                ui.ctx().transform_layer_shapes(
                    layer_id,
                    egui::emath::TSTransform::from_translation(delta),
                );
            }
            continue;
        }

        let rect = render_row(ui);
        let response = ui.interact(rect, drag_id, egui::Sense::click_and_drag());
        if modern.is_some() {
            // The Legacy Look's row holds a label, which names itself. This
            // one is painted, its star too.
            let (kind, enabled) = (egui::WidgetType::Button, ui.is_enabled());
            response.widget_info(|| {
                let favorite = if *favorite { ", favorite" } else { "" };
                egui::WidgetInfo::selected(kind, enabled, is_selected, format!("{name}{favorite}"))
            });
        }
        // The keyboard's row: a second, outer ring while the list
        // has the keys, so it reads as focused, not just selected.
        if keyboard_owned && is_selected {
            // Inside the row in the modern look, whose rows touch.
            let (outline, radius) = match &modern {
                Some(_) => (rect.shrink(0.5), f32::from(look::CONTROL_RADIUS)),
                None => (rect.expand(2.0), 5.0),
            };
            ui.painter().rect_stroke(
                outline,
                radius,
                ui.visuals().selection.stroke,
                eframe::egui::StrokeKind::Middle,
            );
        }
        if scroll_to == Some(name.as_str()) {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            *clicked = true;
        }
        // Double-click opens; a first click selects; clicking the
        // already-selected row starts an inline rename - but only after
        // the double-click window has passed, since the first click of
        // a double-click is otherwise indistinguishable from a rename.
        let now = ui.input(|input| input.time);
        match session_row_click(
            response.clicked(),
            response.double_clicked(),
            is_selected,
            now,
        ) {
            SessionRowAction::Open => {
                *action = Some(SessionAction::Connect(name.clone()));
                *rename = None;
                *pending_rename = None;
            }
            SessionRowAction::Select => {
                *selected = Some(name.clone());
                *pending_rename = None;
            }
            SessionRowAction::DeferRename(at) => {
                *pending_rename = Some((name.clone(), at));
            }
            SessionRowAction::Nothing => {}
        }
        // Promote a remembered click once no second click can still
        // arrive. The repaint request is what makes this fire when the
        // pointer is sitting still after the click.
        if let Some((pending_name, at)) = pending_rename.clone() {
            if pending_name == *name {
                if pending_rename_due(at, now) {
                    *rename = Some((name.clone(), name.clone()));
                    *rename_focus = true;
                    *pending_rename = None;
                } else {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(
                            RENAME_CLICK_GRACE,
                        ));
                }
            }
        }
        // A drag is never a rename.
        if response.dragged() {
            *pending_rename = None;
        }
        if response.dragged() {
            egui::DragAndDrop::set_payload(ui.ctx(), SessionDragPayload(name.clone()));
        }
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let zone = || {
            pointer
                .map(|p| drop_zone(p.y, rect.top(), rect.height()))
                .unwrap_or(DropZone::Onto)
        };
        // Drop indicator (theme highlight): a line to reorder, a box
        // around the row to group onto it.
        if let Some(payload) = response.dnd_hover_payload::<SessionDragPayload>() {
            if payload.0 != *name {
                let stroke = ui.visuals().selection.stroke;
                match zone() {
                    DropZone::Before => {
                        ui.painter().hline(rect.x_range(), rect.top(), stroke);
                    }
                    DropZone::After => {
                        ui.painter().hline(rect.x_range(), rect.bottom(), stroke);
                    }
                    DropZone::Onto => {
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(4),
                            stroke,
                            eframe::egui::StrokeKind::Middle,
                        );
                    }
                }
            }
        }
        if let Some(payload) = response.dnd_release_payload::<SessionDragPayload>() {
            if payload.0 != *name {
                *drop = Some((payload.0.clone(), name.clone(), zone()));
            }
        }
        context_menu(&response, |ui| {
            for entry in session_context_actions(name) {
                if matches!(entry, SessionAction::Edit(_)) {
                    ui.separator();
                }
                if ui.button(entry.label()).clicked() {
                    *action = Some(entry);
                    ui.close();
                }
            }
            // Move-to-group submenu: existing groups, ungroup, or a
            // freshly named group.
            ui.separator();
            menu_button(ui, "Move to group", |ui| {
                for group in groups {
                    if ui.button(group).clicked() {
                        *action = Some(SessionAction::MoveToGroup(name.clone(), group.clone()));
                        ui.close();
                    }
                }
                if !groups.is_empty() {
                    ui.separator();
                }
                if ui.button("New group\u{2026}").clicked() {
                    *action = Some(SessionAction::MoveToNewGroup(name.clone()));
                    ui.close();
                }
                if ui.button("Ungroup").clicked() {
                    *action = Some(SessionAction::MoveToGroup(name.clone(), String::new()));
                    ui.close();
                }
            });
        });
    }
}
