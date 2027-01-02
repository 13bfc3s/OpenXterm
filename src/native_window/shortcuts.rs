//! Workstation keyboard chords and OS window helpers.

use super::*;

/// Every chord the window takes from the keyboard before a terminal sees it.
/// [`workstation_shortcut`] says what each one does; this says which keys to
/// look for, and a test holds the two to each other, so a shortcut added to
/// one cannot be dead because it was left out of the other.
pub const WORKSTATION_CHORDS: [(eframe::egui::Key, eframe::egui::Modifiers); 33] = {
    use eframe::egui::{Key, Modifiers};
    // `Modifiers::CTRL | Modifiers::SHIFT`, spelled out because `|` is not
    // const.
    const CTRL_SHIFT: Modifiers = Modifiers {
        alt: false,
        ctrl: true,
        shift: true,
        mac_cmd: false,
        command: false,
    };
    [
        (Key::T, CTRL_SHIFT),
        (Key::W, CTRL_SHIFT),
        (Key::D, CTRL_SHIFT),
        (Key::E, CTRL_SHIFT),
        (Key::ArrowRight, CTRL_SHIFT),
        (Key::ArrowLeft, CTRL_SHIFT),
        (Key::F, CTRL_SHIFT),
        (Key::Plus, Modifiers::CTRL),
        (Key::Equals, Modifiers::CTRL),
        (Key::Minus, Modifiers::CTRL),
        (Key::Num0, Modifiers::CTRL),
        (Key::PageDown, Modifiers::CTRL),
        (Key::PageUp, Modifiers::CTRL),
        (Key::PageDown, CTRL_SHIFT),
        (Key::PageUp, CTRL_SHIFT),
        (Key::F11, Modifiers::NONE),
        (Key::B, CTRL_SHIFT),
        (Key::O, CTRL_SHIFT),
        (Key::Comma, Modifiers::CTRL),
        (Key::Z, CTRL_SHIFT),
        (Key::Q, CTRL_SHIFT),
        (Key::M, CTRL_SHIFT),
        (Key::Num1, Modifiers::ALT),
        (Key::Num2, Modifiers::ALT),
        (Key::Num3, Modifiers::ALT),
        (Key::Num4, Modifiers::ALT),
        (Key::Num5, Modifiers::ALT),
        (Key::Num6, Modifiers::ALT),
        (Key::Num7, Modifiers::ALT),
        (Key::Num8, Modifiers::ALT),
        (Key::Num9, Modifiers::ALT),
        // Ctrl+Tab and Ctrl+Shift+Tab arrive through raw_input_hook, not
        // here; listed so the coverage test sees every chord
        // workstation_shortcut answers.
        (Key::Tab, Modifiers::CTRL),
        (Key::Tab, CTRL_SHIFT),
    ]
};

/// Map global keyboard input to a workstation action. Exact modifier matching
/// keeps terminal control sequences available unless a documented shortcut owns
/// the combination.
pub fn workstation_shortcut(
    key: eframe::egui::Key,
    modifiers: eframe::egui::Modifiers,
) -> Option<WorkstationShortcut> {
    let ctrl_shift = eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT;
    match (key, modifiers) {
        (eframe::egui::Key::T, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::OpenLocalTerminal)
        }
        (eframe::egui::Key::W, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::CloseActiveTerminal)
        }
        (eframe::egui::Key::M, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::OpenMenuBar)
        }
        (eframe::egui::Key::D, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::SplitActiveTerminalPane)
        }
        (eframe::egui::Key::E, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::SplitActiveTerminalPaneDown)
        }
        (eframe::egui::Key::ArrowRight, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::NextTerminalPane)
        }
        (eframe::egui::Key::ArrowLeft, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::PreviousTerminalPane)
        }
        (eframe::egui::Key::F, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::FocusTerminalSearch)
        }
        (eframe::egui::Key::Plus | eframe::egui::Key::Equals, modifiers)
            if modifiers == eframe::egui::Modifiers::CTRL =>
        {
            Some(WorkstationShortcut::IncreaseTerminalFontSize)
        }
        (eframe::egui::Key::Minus, modifiers) if modifiers == eframe::egui::Modifiers::CTRL => {
            Some(WorkstationShortcut::DecreaseTerminalFontSize)
        }
        (eframe::egui::Key::Num0, modifiers) if modifiers == eframe::egui::Modifiers::CTRL => {
            Some(WorkstationShortcut::ResetTerminalFontSize)
        }
        // Ctrl+Tab and Ctrl+Shift+Tab as well: the pair every tabbed program
        // answers to. A shell gets nothing from Ctrl+Tab that plain Tab
        // doesn't already send.
        (eframe::egui::Key::PageDown | eframe::egui::Key::Tab, modifiers)
            if modifiers == eframe::egui::Modifiers::CTRL =>
        {
            Some(WorkstationShortcut::NextTerminalTab)
        }
        (eframe::egui::Key::Tab, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::PreviousTerminalTab)
        }
        (eframe::egui::Key::PageUp, modifiers) if modifiers == eframe::egui::Modifiers::CTRL => {
            Some(WorkstationShortcut::PreviousTerminalTab)
        }
        (eframe::egui::Key::PageUp, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::MoveTerminalTabLeft)
        }
        (eframe::egui::Key::PageDown, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::MoveTerminalTabRight)
        }
        (eframe::egui::Key::F11, modifiers) if modifiers == eframe::egui::Modifiers::NONE => {
            Some(WorkstationShortcut::ToggleFullscreen)
        }
        (eframe::egui::Key::B, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::ToggleSidebar)
        }
        (eframe::egui::Key::O, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::FocusRemoteFiles)
        }
        // Ctrl+Comma is where GNOME apps, VS Code and most editors keep it;
        // a terminal sends nothing for it, so no program loses a key.
        (eframe::egui::Key::Comma, modifiers) if modifiers == eframe::egui::Modifiers::CTRL => {
            Some(WorkstationShortcut::OpenSettings)
        }
        (eframe::egui::Key::Z, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::ToggleMaximizedPane)
        }
        (eframe::egui::Key::Q, modifiers) if modifiers == ctrl_shift => {
            Some(WorkstationShortcut::Quit)
        }
        (key, modifiers) if modifiers == eframe::egui::Modifiers::ALT => {
            tab_number_key(key).map(WorkstationShortcut::SelectTerminalTab)
        }
        _ => None,
    }
}

/// The width of a terminal cell in points: the font's advance rounded to
/// whole physical pixels, so every column starts on one. The font is spaced to
/// match; see [`crate::term_render::line_layout_on_grid`].
pub fn terminal_cell_width(advance: f32, pixels_per_point: f32) -> f32 {
    let pixels_per_point = if pixels_per_point > 0.0 {
        pixels_per_point
    } else {
        1.0
    };
    ((advance * pixels_per_point).round() / pixels_per_point).max(1.0 / pixels_per_point)
}

/// Keep the window being drawn from holding up the main one; see
/// [`crate::frame_pacing`]. Asked for as part of the drawing, because that is
/// when the window is the one OpenGL is drawing to.
fn draw_without_waiting(ctx: &eframe::egui::Context) {
    let callback = eframe::egui_glow::CallbackFn::new(|_, _| {
        crate::frame_pacing::stop_waiting_for_the_screen();
    });
    ctx.layer_painter(eframe::egui::LayerId::background())
        .add(eframe::egui::PaintCallback {
            rect: ctx.content_rect(),
            callback: std::sync::Arc::new(callback),
        });
}

/// Show `add_contents` in a window drawn inside the main one, for a window
/// that has to stay above it where the desktop cannot be asked to keep it
/// there. Says whether it was closed this frame, as [`show_os_window`] does.
pub(super) fn show_inside_main_window(
    ctx: &eframe::egui::Context,
    title: &str,
    size: [f32; 2],
    frame: eframe::egui::Frame,
    add_contents: impl FnOnce(&mut eframe::egui::Ui),
) -> bool {
    use eframe::egui::{Align2, Frame, Margin, Window};

    let in_popup = eframe::egui::Popup::is_any_open(ctx);
    // The main window can be smaller than the size asked for.
    let room = ctx.content_rect().shrink2(eframe::egui::vec2(24.0, 40.0));
    let mut open = true;
    Window::new(title)
        .collapsible(false)
        .default_size(room.size().min(size.into()))
        .min_size([320.0, 200.0])
        .pivot(Align2::CENTER_CENTER)
        .default_pos(room.center())
        .frame(Frame::window(&ctx.global_style()).inner_margin(Margin::ZERO))
        .open(&mut open)
        .show(ctx, |ui| {
            // A window shrinks to its contents, and panels, which is what
            // these are, count for nothing in that.
            ui.set_min_size(ui.available_size());
            frame.show(ui, add_contents);
        });
    !open || (!in_popup && ctx.input(|input| input.key_pressed(eframe::egui::Key::Escape)))
}

/// Show `add_contents` in a window of its own on the desktop, and say whether
/// it was closed this frame (its close button, or Escape while it has focus).
/// With a dropdown or color picker open, Escape closes that and not the window.
///
/// Settings, the keyboard shortcuts and the other tool windows used to be
/// drawn inside the main window, so they could not be moved beside it or onto
/// another screen, and the terminal underneath had to be told to ignore them.
/// As desktop windows they are the window manager's to place. Where a backend
/// cannot open a second window, egui draws it inside the main one instead.
pub(super) fn show_os_window(
    ctx: &eframe::egui::Context,
    id: impl eframe::egui::AsIdSalt,
    title: &str,
    size: [f32; 2],
    add_contents: impl FnMut(&mut eframe::egui::Ui),
) -> bool {
    let frame = eframe::egui::Frame::central_panel(&ctx.global_style());
    let kind = eframe::egui::X11WindowType::Normal;
    show_os_window_framed(ctx, id, title, size, frame, kind, add_contents)
}

/// [`show_os_window`] with its contents in `frame`, for a window that draws
/// to its own edges, and as a `kind` of window: a dialog has no minimize
/// button.
pub(super) fn show_os_window_framed(
    ctx: &eframe::egui::Context,
    id: impl eframe::egui::AsIdSalt,
    title: &str,
    size: [f32; 2],
    frame: eframe::egui::Frame,
    kind: eframe::egui::X11WindowType,
    mut add_contents: impl FnMut(&mut eframe::egui::Ui),
) -> bool {
    use eframe::egui::{ViewportBuilder, ViewportClass, ViewportId};

    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size([320.0, 200.0])
        .with_window_type(kind);
    ctx.show_viewport_immediate(ViewportId::from_hash_of(id), builder, |ui, class| {
        let ctx = &ui.ctx().clone();
        if class != ViewportClass::EmbeddedWindow && ctx.cumulative_frame_nr() < 3 {
            draw_without_waiting(ctx);
        }
        // Asked before the contents draw: a popup that Escape closes is
        // already gone by the end of the frame.
        let in_popup = eframe::egui::Popup::is_any_open(ctx);
        let escape = |ctx: &eframe::egui::Context| {
            !in_popup && ctx.input(|input| input.key_pressed(eframe::egui::Key::Escape))
        };
        if class == ViewportClass::EmbeddedWindow {
            let mut open = true;
            eframe::egui::Window::new(title)
                .collapsible(false)
                .default_size(size)
                .open(&mut open)
                .show(ctx, &mut add_contents);
            return !open || escape(ctx);
        }
        eframe::egui::CentralPanel::default()
            .frame(frame)
            .show(ui, &mut add_contents);
        // A key pressed here reaches this window's input, not the main
        // window's, so the main window's shortcuts never see it. Quit is the
        // one that must work from anywhere: it asks the main window to close,
        // which runs the usual quit guard, and this window closes so the
        // confirmation is not left hidden behind it.
        // Matched as the main window matches it (`consume_key` compares
        // modifiers logically: on Linux, egui reports Ctrl as `command` too).
        let quit = ctx.input_mut(|input| {
            WORKSTATION_CHORDS.into_iter().any(|(key, modifiers)| {
                workstation_shortcut(key, modifiers) == Some(WorkstationShortcut::Quit)
                    && input.consume_key(modifiers, key)
            })
        });
        if quit {
            ctx.send_viewport_cmd_to(
                eframe::egui::ViewportId::ROOT,
                eframe::egui::ViewportCommand::Close,
            );
        }
        quit || escape(ctx) || ctx.input(|input| input.viewport().close_requested())
    })
}
