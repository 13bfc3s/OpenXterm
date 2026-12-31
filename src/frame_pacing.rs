//! Drawing a window without waiting for the screen to show it.
//!
//! eframe draws every window of ours in one go: the main window's frame is
//! not over until each tool window has been drawn and handed to the screen.
//! Handing over waits for the screen's next refresh, and a window nobody can
//! see gets no refresh. Through XWayland it is given one a second instead, so
//! with Settings behind the main window the terminal ran at 1 frame a second;
//! on native Wayland it is given none, and the terminal froze.
//!
//! The main window still waits, which is what keeps the frame rate at the
//! screen's. The others do not need to.

use std::ffi::{c_void, CStr};
use std::os::raw::{c_int, c_ulong};

/// Stop waiting for the screen on the OpenGL window this thread is drawing
/// to now. Whether that was possible: `false` with no OpenGL window current,
/// or a driver that offers no such switch.
///
/// The setting belongs to the window, so once is enough for each.
pub fn stop_waiting_for_the_screen() -> bool {
    stop_waiting_egl() || stop_waiting_glx()
}

/// OpenGL through EGL: native Wayland, and X11 where GLX is missing.
fn stop_waiting_egl() -> bool {
    type GetCurrentDisplay = unsafe extern "C" fn() -> *mut c_void;
    type SwapInterval = unsafe extern "C" fn(*mut c_void, c_int) -> u32;

    // SAFETY: `RTLD_NOLOAD` only finds a library that is already in use, and
    // the two functions have had these signatures since EGL 1.1. They act on
    // this thread's current context, and do nothing without one.
    unsafe {
        let library = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD);
        if library.is_null() {
            return false;
        }
        let current = libc::dlsym(library, c"eglGetCurrentDisplay".as_ptr());
        let interval = libc::dlsym(library, c"eglSwapInterval".as_ptr());
        let mut stopped = false;
        if !current.is_null() && !interval.is_null() {
            let current: GetCurrentDisplay = std::mem::transmute(current);
            let interval: SwapInterval = std::mem::transmute(interval);
            let display = current();
            stopped = !display.is_null() && interval(display, 0) != 0;
        }
        libc::dlclose(library);
        stopped
    }
}

/// OpenGL through GLX: X11 and XWayland.
fn stop_waiting_glx() -> bool {
    type SwapIntervalExt = unsafe extern "C" fn(*mut x11_dl::xlib::Display, c_ulong, c_int);

    let Ok(glx) = x11_dl::glx::Glx::open() else {
        return false;
    };
    // SAFETY: the display and drawable are the ones this thread is drawing to,
    // so both are alive. The function is only asked for once the display says
    // it has the extension: GLX hands out an address for any name at all.
    unsafe {
        let display = (glx.glXGetCurrentDisplay)();
        let drawable = (glx.glXGetCurrentDrawable)();
        if display.is_null() || drawable == 0 {
            return false;
        }
        let extensions = (glx.glXQueryExtensionsString)(display, 0);
        if extensions.is_null() || !lists(CStr::from_ptr(extensions), "GLX_EXT_swap_control") {
            return false;
        }
        let Some(interval) = (glx.glXGetProcAddressARB)(c"glXSwapIntervalEXT".as_ptr().cast())
        else {
            return false;
        };
        let interval: SwapIntervalExt = std::mem::transmute(interval);
        interval(display, drawable, 0);
        true
    }
}

/// Whether a space-separated extension list has `name` as a whole word:
/// `GLX_EXT_swap_control_tear` is a different extension.
fn lists(extensions: &CStr, name: &str) -> bool {
    extensions
        .to_string_lossy()
        .split_ascii_whitespace()
        .any(|extension| extension == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_nothing_being_drawn_there_is_nothing_to_change() {
        assert!(!stop_waiting_for_the_screen());
    }

    #[test]
    fn an_extension_is_matched_whole() {
        let both = c"GLX_ARB_create_context GLX_EXT_swap_control GLX_EXT_swap_control_tear";
        assert!(lists(both, "GLX_EXT_swap_control"));
        let other = c"GLX_ARB_create_context GLX_EXT_swap_control_tear";
        assert!(!lists(other, "GLX_EXT_swap_control"));
        assert!(!lists(c"", "GLX_EXT_swap_control"));
    }
}
