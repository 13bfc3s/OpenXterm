//! The remote files sidebar's header: session, identity, path and toolbar.

use super::*;

/// What the header shows.
pub(super) struct RemoteHeaderInput<'a> {
    pub(super) session_name: &'a str,
    pub(super) endpoint: Option<&'a crate::controllers::remote_transfer::TransferEndpoint>,
    pub(super) here: &'a str,
    pub(super) bar: &'a remote_files_toolbar::Toolbar,
    pub(super) paste_tip: &'a str,
    /// A button chosen in the command palette, pressed as if clicked.
    pub(super) palette_button: Option<remote_files_toolbar::ToolbarButton>,
    pub(super) following: bool,
}

/// Draw the header and return the toolbar button pressed (clicked, or from
/// the palette) and whether Follow/Pinned was clicked.
pub(super) fn remote_files_header(
    ui: &mut eframe::egui::Ui,
    input: RemoteHeaderInput<'_>,
) -> (Option<remote_files_toolbar::ToolbarButton>, bool) {
    let RemoteHeaderInput {
        session_name,
        endpoint: transfer_endpoint,
        here,
        bar,
        paste_tip,
        palette_button,
        following,
    } = input;
    use egui_phosphor::regular as ph;
    ui.heading("Remote files");
    ui.label(eframe::egui::RichText::new(session_name).strong());
    // Protocol, login and endpoint, always: which identity the
    // files are reached as is never left to be inferred.
    if let Some(endpoint) = transfer_endpoint.as_ref() {
        ui.add(
            eframe::egui::Label::new(
                eframe::egui::RichText::new(crate::controllers::remote_transfer::identity_line(
                    endpoint,
                ))
                .small(),
            )
            .truncate(),
        );
        if let Some(warning) =
            crate::controllers::remote_transfer::insecurity_warning(endpoint.protocol)
        {
            ui.colored_label(
                eframe::egui::Color32::from_rgb(230, 160, 60),
                eframe::egui::RichText::new(warning).small(),
            );
        }
    }
    ui.add(eframe::egui::Label::new(eframe::egui::RichText::new(here).monospace()).truncate())
        .on_hover_text(here);
    // Icons with tooltips, wrapped: the sidebar is narrow. Every
    // row action is here too, so none depends on finding a row to
    // right-click.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // One table for every button's icon, name and key, so a
        // screen reader hears the same name the tooltip shows.
        use crate::controllers::remote_files_toolbar::ToolbarButton;
        let mut pressed: Option<ToolbarButton> = palette_button;
        for button in ToolbarButton::ALL {
            if button.starts_group() {
                ui.separator();
            }
            let tip = match button {
                ToolbarButton::Paste => paste_tip.to_string(),
                ToolbarButton::Terminal => match &bar.open_terminal {
                    Some(dir) => format!("Open a terminal in {dir}"),
                    None => "Open terminal here (needs an SSH session)".to_string(),
                },
                _ => button.tooltip(),
            };
            let response = ui
                .add_enabled(
                    button.enabled(bar),
                    eframe::egui::Button::new(button.icon()).small(),
                )
                .on_hover_text(&tip)
                .on_disabled_hover_text(&tip);
            accessible_name(&response, button.name());
            if response.clicked() {
                pressed = Some(button);
            }
        }
        // The mode is the label, so which one is on is never a
        // guess: Follow moves with the shell's `cd`, Pinned stays.
        let (icon, text, tip) = if following {
            (
                ph::LINK,
                "Follow",
                "Following the terminal: the listing moves when the shell \
                 changes folder. Click to pin it here.",
            )
        } else {
            (
                ph::PUSH_PIN,
                "Pinned",
                "Pinned: the listing stays where you browse. Click to follow \
                 the terminal's folder.",
            )
        };
        let toggle_follow = ui
            .selectable_label(following, format!("{icon} {text}"))
            .on_hover_text(tip)
            .clicked();
        (pressed, toggle_follow)
    })
    .inner
}
