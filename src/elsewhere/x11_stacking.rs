//! Keeping a window above the main one, where there is no X11: not done yet.

pub struct KeepAbove;

impl KeepAbove {
    pub fn new(_main: u32, _title: &str) -> Self {
        Self
    }

    pub fn poll(&mut self) -> bool {
        false
    }
}
