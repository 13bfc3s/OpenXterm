//! Quitting when the system asks. Windows closes the window at a sign-out or a
//! shutdown, which is handled like a click on its close button, so there is no
//! signal to wait for.

pub fn install() {}

pub fn attach(_context: &eframe::egui::Context) {}

pub fn requested() -> bool {
    false
}
