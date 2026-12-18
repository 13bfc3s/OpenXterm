//! Which window system OpenXterm opens its window through.
//!
//! On a Wayland desktop the window can be native Wayland or go through
//! XWayland. winit 0.29, under eframe 0.28, delivers files dropped from a
//! file manager only on X11, so a native Wayland window could not take a
//! drag-and-drop upload. XWayland is therefore the default there; native
//! Wayland is a setting, for sharper text at fractional scaling. The shells
//! OpenXterm starts keep `WAYLAND_DISPLAY` either way.

/// The environment variable that overrides the setting for one run:
/// `x11` (XWayland) or `wayland`.
pub const BACKEND_OVERRIDE_VAR: &str = "OPENXTERM_BACKEND";

/// Whether to ask winit for its X11 backend.
///
/// Only on a Wayland desktop that also has an X server (`DISPLAY`) to use:
/// on plain X11 winit picks X11 anyway, and without XWayland there is
/// nothing else to choose. The override, when it names a backend, wins over
/// the setting.
pub fn use_x11_backend(
    prefer_native_wayland: bool,
    wayland_display: bool,
    x11_display: bool,
    override_value: Option<&str>,
) -> bool {
    if !(wayland_display && x11_display) {
        return false;
    }
    match override_value.map(|value| value.trim().to_ascii_lowercase()) {
        Some(value) if value == "x11" || value == "xwayland" => true,
        Some(value) if value == "wayland" => false,
        _ => !prefer_native_wayland,
    }
}
