//! Window entry point: plan description, icon, run loop.

use super::*;

pub fn describe_native_window_plan() -> String {
    let model = NativeWorkstationModel::default();
    let mut lines = vec![
        "program: native eframe workstation".to_string(),
        format!("title: {}", model.title()),
        format!("sidebar: {}", model.sidebar_title()),
        format!("toolbar: {}", model.toolbar_actions().join(", ")),
        format!("active: {}", model.active_section()),
        format!("status: {}", model.status()),
    ];

    for section in model.sections() {
        lines.push(format!("section: {section}"));
    }

    for name in model.session_names() {
        lines.push(format!("saved-session: {name}"));
    }

    lines.join("\n")
}

/// The application icon at 256 px, from the hicolor set the packages install
/// (winit takes pixels, not SVG). The window, the Home page and Help > About
/// all show it, and the desktop entry's `Icon=openxterm` names the same set.
pub(super) const LOGO_PNG: &[u8] =
    include_bytes!("../../assets/icons/hicolor/256x256/apps/openxterm.png");

/// The window's icon.
pub fn window_icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(LOGO_PNG).unwrap_or_default()
}

/// What egui would otherwise do by itself.
pub(super) fn set_egui_options(ctx: &eframe::egui::Context) {
    ctx.options_mut(|options| {
        // The workstation owns Ctrl+=/Ctrl+- (terminal font size) and Ctrl+0
        // (font reset), and the UI scale is a managed preference; egui's
        // built-in browser-style keyboard zoom would fight both.
        options.zoom_with_keyboard = false;
        // Ctrl+Q belongs to the program in the terminal (it resumes output
        // stopped with Ctrl+S); egui would quit on it.
        options.quit_shortcuts.clear();
        // egui would set the window's own theme to the scheme's, and then read
        // it back as the desktop's, which "System default" follows.
        options.sync_window_theme = false;
    });
    ctx.add_plugin(ClipboardChords);
}

pub fn run_native_workstation() -> Result<(), eframe::Error> {
    crate::quit_signals::install();
    if let Some(runtime_dir) = crate::control_master::runtime_dir_from_env() {
        std::thread::spawn(move || sweep_stale_masters(&runtime_dir));
    }
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([900.0, 560.0])
            .with_icon(window_icon()),
        ..Default::default()
    };
    // Through XWayland on a Wayland desktop unless the user chose native
    // Wayland: only X11 receives files dropped from a file manager. Asked of
    // winit directly rather than by clearing WAYLAND_DISPLAY, which every
    // shell started here would then have lost.
    let override_value =
        std::env::var(crate::controllers::display_backend::BACKEND_OVERRIDE_VAR).ok();
    if crate::controllers::display_backend::use_x11_backend(
        UiPrefs::load().native_wayland,
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty()),
        std::env::var_os("DISPLAY").is_some_and(|value| !value.is_empty()),
        override_value.as_deref(),
    ) {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }

    eframe::run_native(
        crate::APP_NAME,
        options,
        Box::new(|cc| {
            crate::terminal_fonts::install_terminal_fonts(&cc.egui_ctx);
            set_text_sizes(&cc.egui_ctx);
            set_egui_options(&cc.egui_ctx);
            let mut app = NativeWorkstationApp::default();
            if app.prefs.persistent_local_shells
                && app.persistence.terminal_workspace.only_persistent_locals()
            {
                app.restore_workspace();
            }
            app.render.desktop_reduces_motion = read_desktop_reduces_motion();
            // Install the saved terminal font before the first paint so a
            // custom family does not flash the default for a frame.
            app.apply_terminal_font(&cc.egui_ctx);
            crate::quit_signals::attach(&cc.egui_ctx);
            for name in app.model.tunnels_to_start_at_launch() {
                app.start_tunnel(&name);
            }
            for (name, _) in app.model.tunnels_held_back_at_launch() {
                app.notices.warn(format!(
                    "Did not start the tunnel for '{name}' at launch: other computers could \
                     use it. Start it from Tunneling, where you can confirm that."
                ));
            }
            cc.egui_ctx
                .set_zoom_factor(crate::ui_prefs::clamp_ui_scale(app.prefs.ui_scale));
            Ok(Box::new(app))
        }),
    )
}
