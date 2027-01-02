//! The pointer during a drag, where there is no X11: not known, as on native
//! Wayland. A drop goes into the folder on screen.

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::convert::Infallible;

/// There is never one.
pub struct WindowPointer(Infallible);

impl WindowPointer {
    pub fn for_window(_: RawWindowHandle, _: Option<RawDisplayHandle>) -> Option<Self> {
        None
    }

    pub fn position(&self) -> Option<(f32, f32)> {
        match self.0 {}
    }

    pub fn drag_ended(&self) {
        match self.0 {}
    }

    pub fn window(&self) -> u32 {
        match self.0 {}
    }

    pub fn query(&self) -> Option<(f32, f32)> {
        match self.0 {}
    }
}
