//! Where the pointer is over the window while files are dragged onto it.
//!
//! winit (0.29) reports that something is hovering but not where: the XDND
//! position messages carry the coordinates, and winit drops them. To outline
//! the folder a drop would go into, the file panes need the position. Two
//! sources, best first:
//!
//! - The drag's own `XdndPosition` messages. They arrive on winit's Xlib
//!   connection, so the decoding of client messages there is hooked
//!   (`XESetWireToEvent`) to note the coordinates on the way past. This is the
//!   only source when the drag comes from a Wayland app through XWayland: the
//!   compositor drives the drag on the Wayland side, and the X pointer does
//!   not move until the drop.
//! - `QueryPointer` on our own window, for a drag from an X11 app before the
//!   first position message has been seen.
//!
//! Only possible on X11 (which includes XWayland, the default on Wayland
//! desktops); on native Wayland there is no position and a drop goes into the
//! folder on screen.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Once;

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt;
use x11rb::rust_connection::RustConnection;

/// A connection to the X server and the window to measure against.
pub struct WindowPointer {
    connection: RustConnection,
    window: u32,
    root: u32,
}

impl WindowPointer {
    /// For the X11 window behind `window`; `None` on any other window system
    /// or when the X server cannot be reached. With an Xlib `display` (winit's
    /// own), the drag's position messages are watched there as well.
    pub fn for_window(window: RawWindowHandle, display: Option<RawDisplayHandle>) -> Option<Self> {
        let window = match window {
            RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok()?,
            RawWindowHandle::Xcb(handle) => handle.window.get(),
            _ => return None,
        };
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        if let Some(RawDisplayHandle::Xlib(handle)) = display {
            if let Some(display) = handle.display {
                watch_drag_positions(&connection, display.as_ptr().cast());
            }
        }
        Some(Self {
            connection,
            window,
            root,
        })
    }

    /// The pointer's position in the window, in physical pixels: where the
    /// drag last said it was, or else where the X pointer is.
    pub fn position(&self) -> Option<(f32, f32)> {
        match unpack_root_position(LAST_DRAG_POSITION.load(Ordering::Relaxed)) {
            Some((x, y)) => self.root_to_window(x, y),
            None => self.query(),
        }
    }

    /// Forget the last drag's position, so the next drag does not start at it.
    pub fn drag_ended(&self) {
        LAST_DRAG_POSITION.store(NO_POSITION, Ordering::Relaxed);
    }

    fn root_to_window(&self, x: i16, y: i16) -> Option<(f32, f32)> {
        let reply = self
            .connection
            .translate_coordinates(self.root, self.window, x, y)
            .ok()?
            .reply()
            .ok()?;
        Some((f32::from(reply.dst_x), f32::from(reply.dst_y)))
    }

    /// The window this measures against.
    pub fn window(&self) -> u32 {
        self.window
    }

    /// Where the X pointer is relative to the window, in physical pixels,
    /// even when it is outside it.
    pub fn query(&self) -> Option<(f32, f32)> {
        let reply = self
            .connection
            .query_pointer(self.window)
            .ok()?
            .reply()
            .ok()?;
        reply
            .same_screen
            .then_some((f32::from(reply.win_x), f32::from(reply.win_y)))
    }
}

/// Nothing recorded; a recorded position has [`HAS_POSITION`] set.
const NO_POSITION: u64 = 0;
const HAS_POSITION: u64 = 1 << 32;

/// The root coordinates of the latest `XdndPosition`, packed as XDND sends
/// them (`x << 16 | y`), with [`HAS_POSITION`] set.
static LAST_DRAG_POSITION: AtomicU64 = AtomicU64::new(NO_POSITION);
/// The `XdndPosition` atom; 0 until interned.
static XDND_POSITION: AtomicU64 = AtomicU64::new(0);
/// Xlib's own converter for client messages, which the hook calls first.
static PREVIOUS_CONVERTER: AtomicUsize = AtomicUsize::new(0);
static WATCH: Once = Once::new();

fn unpack_root_position(packed: u64) -> Option<(i16, i16)> {
    if packed & HAS_POSITION == 0 {
        return None;
    }
    // Each half is a signed 16-bit coordinate.
    let x = ((packed >> 16) & 0xffff) as u16 as i16;
    let y = (packed & 0xffff) as u16 as i16;
    Some((x, y))
}

type WireToEvent = unsafe extern "C" fn(
    *mut x11_dl::xlib::Display,
    *mut x11_dl::xlib::XEvent,
    *mut x11_dl::xlib::xEvent,
) -> std::os::raw::c_int;

/// Hook client-message decoding on winit's display, once per process.
fn watch_drag_positions(connection: &RustConnection, display: *mut x11_dl::xlib::Display) {
    WATCH.call_once(|| {
        let Some(atom) = connection
            .intern_atom(false, b"XdndPosition")
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return;
        };
        let Ok(xlib) = x11_dl::xlib::Xlib::open() else {
            return;
        };
        XDND_POSITION.store(u64::from(atom.atom), Ordering::Relaxed);
        // SAFETY: `display` is winit's live Xlib display, and this runs on the
        // event-loop thread, the only one that uses it. Events are decoded on
        // that same thread too, so the previous converter is stored before
        // the hook can run.
        unsafe {
            let previous = (xlib.XESetWireToEvent)(
                display,
                x11_dl::xlib::ClientMessage,
                Some(note_drag_position),
            );
            PREVIOUS_CONVERTER.store(
                previous.map_or(0, |converter| converter as usize),
                Ordering::Relaxed,
            );
        }
        // Dropping `xlib` only gives back this handle on libX11; winit holds
        // its own on the same library for the life of the display, so the
        // hook's caller stays loaded.
    });
}

/// Decode a client message as Xlib would, and note an `XdndPosition`'s
/// coordinates. The event reaches winit unchanged.
unsafe extern "C" fn note_drag_position(
    display: *mut x11_dl::xlib::Display,
    event: *mut x11_dl::xlib::XEvent,
    wire: *mut x11_dl::xlib::xEvent,
) -> std::os::raw::c_int {
    let previous = PREVIOUS_CONVERTER.load(Ordering::Relaxed);
    if previous == 0 {
        return 0;
    }
    // SAFETY: stored from the function pointer `XESetWireToEvent` returned.
    let previous: WireToEvent = unsafe { std::mem::transmute(previous) };
    // SAFETY: Xlib's own arguments, passed straight through.
    let converted = unsafe { previous(display, event, wire) };
    if converted != 0 {
        // SAFETY: the hook is registered for client messages only, and Xlib
        // has just filled the event in.
        let message = unsafe { &(*event).client_message };
        let atom = XDND_POSITION.load(Ordering::Relaxed);
        // `Atom` is a C `unsigned long`: 64 bits here, 32 on 32-bit targets.
        #[allow(clippy::useless_conversion)]
        let message_type = u64::from(message.message_type);
        if atom != 0 && message_type == atom && message.format == 32 {
            let packed = message.data.get_long(2) as u64 & 0xffff_ffff;
            LAST_DRAG_POSITION.store(packed | HAS_POSITION, Ordering::Relaxed);
        }
    }
    converted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_signed_root_coordinates() {
        assert_eq!(unpack_root_position(NO_POSITION), None);
        assert_eq!(
            unpack_root_position(HAS_POSITION | (1200 << 16) | 340),
            Some((1200, 340))
        );
        // A monitor left of the primary has negative coordinates.
        assert_eq!(
            unpack_root_position(HAS_POSITION | (0xfff6 << 16) | 5),
            Some((-10, 5))
        );
    }
}
