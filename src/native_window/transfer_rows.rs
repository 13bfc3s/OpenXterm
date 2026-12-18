//! Transfer rows under the remote files listing: progress, cancel, and a
//! failed transfer's dismiss and retry.

use super::*;

/// The row button pressed this frame, if any.
#[derive(Default)]
pub(super) struct TransferRowActions {
    pub(super) cancel: Option<TransferId>,
    pub(super) dismiss: Option<TransferId>,
    pub(super) retry: Option<(TransferId, String, FileOperationPlan)>,
}

/// One row per transfer in flight or failed.
pub(super) fn sidebar_transfer_rows(
    ui: &mut eframe::egui::Ui,
    transfers: &[SidebarTransfer],
) -> TransferRowActions {
    let mut rows = TransferRowActions::default();
    for transfer in transfers {
        let SidebarTransfer {
            id,
            label,
            status,
            bytes,
            total,
            ..
        } = transfer;
        if *status == TransferStatus::Failed {
            ui.horizontal(|ui| {
                let dismiss = ui
                    .small_button(egui_phosphor::regular::X)
                    .on_hover_text("Dismiss");
                accessible_name(&dismiss, "Dismiss failed transfer");
                if dismiss.clicked() {
                    rows.dismiss = Some(*id);
                }
                if let Some((session, plan)) = &transfer.retry {
                    let retry = ui
                        .small_button(egui_phosphor::regular::ARROW_CLOCKWISE)
                        .on_hover_text("Retry");
                    accessible_name(&retry, "Retry transfer");
                    if retry.clicked() {
                        rows.retry = Some((*id, session.clone(), plan.clone()));
                    }
                }
                ui.colored_label(ui.visuals().error_fg_color, "failed");
                ui.add(eframe::egui::Label::new(label.as_str()).truncate())
                    .on_hover_text(label.as_str());
            });
            if let Some(error) = &transfer.error {
                ui.add(
                    eframe::egui::Label::new(
                        eframe::egui::RichText::new(
                            crate::controllers::file_transfer::transfer_error_summary(error),
                        )
                        .color(ui.visuals().error_fg_color),
                    )
                    .wrap(),
                )
                .on_hover_text(error);
            }
            continue;
        }
        ui.horizontal(|ui| {
            let cancel = ui
                .small_button(egui_phosphor::regular::X)
                .on_hover_text("Cancel this transfer");
            accessible_name(&cancel, "Cancel this transfer");
            if cancel.clicked() {
                rows.cancel = Some(*id);
            }
            let bar = match (status, transfer_fraction(*bytes, *total)) {
                (TransferStatus::Pending, _) => eframe::egui::ProgressBar::new(0.0).text("queued"),
                (_, Some(fraction)) => eframe::egui::ProgressBar::new(fraction)
                    .text(format!("{:.0}%", fraction * 100.0)),
                (_, None) => eframe::egui::ProgressBar::new(0.0)
                    .animate(true)
                    .text(format_size(*bytes)),
            };
            ui.add(bar.desired_width(72.0));
            ui.add(eframe::egui::Label::new(label.as_str()).truncate())
                .on_hover_text(label.as_str());
        });
    }
    rows
}
