//! Keeping one of our windows above the main one, on X11 and XWayland.
//!
//! Neither egui nor winit can say that a window belongs to another. X11 can:
//! a window marked as "transient for" the main one is always drawn above it
//! by the window manager, moves between workspaces with it and is minimized
//! with it, while other applications' windows can still cover both.
//!
//! winit keeps the new window's id to itself, so it is found the way a
//! taskbar finds it: the window manager's list of windows, by title. The list
//! is the window manager's to update, so a window that has just opened may
//! not be on it yet and is looked for again.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, PropMode};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// How many frames to look for the window before giving up: about two
/// seconds. A window manager that keeps no list is not going to start.
const MAX_TRIES: u32 = 120;

/// A window of ours that is to be kept above the main one.
pub struct KeepAbove {
    /// `None` once there is nothing left to do.
    search: Option<Search>,
    tries: u32,
}

struct Search {
    connection: RustConnection,
    root: u32,
    main: u32,
    title: String,
    client_list: Atom,
    window_name: Atom,
}

impl KeepAbove {
    /// Keep our window called `title` above `main`, an X11 window id.
    pub fn new(main: u32, title: &str) -> Self {
        Self {
            search: Search::new(main, title),
            tries: 0,
        }
    }

    /// Look for the window and mark it. Whether to call this again next frame.
    pub fn poll(&mut self) -> bool {
        let Some(search) = &self.search else {
            return false;
        };
        self.tries += 1;
        if search.find_and_mark() || self.tries >= MAX_TRIES {
            self.search = None;
        }
        self.search.is_some()
    }
}

impl Search {
    fn new(main: u32, title: &str) -> Option<Self> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        let atom = |name: &[u8]| {
            let cookie = connection.intern_atom(false, name).ok()?;
            Some(cookie.reply().ok()?.atom)
        };
        let client_list = atom(b"_NET_CLIENT_LIST")?;
        let window_name = atom(b"_NET_WM_NAME")?;
        Some(Self {
            connection,
            root,
            main,
            title: title.to_string(),
            client_list,
            window_name,
        })
    }

    fn find_and_mark(&self) -> bool {
        let same_client = !self.connection.setup().resource_id_mask;
        let Some(window) = ours_called(
            &self.windows(),
            self.main,
            same_client,
            &self.title,
            |window| self.title_of(window),
        ) else {
            return false;
        };
        self.connection
            .change_property32(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_TRANSIENT_FOR,
                AtomEnum::WINDOW,
                &[self.main],
            )
            .is_ok_and(|cookie| cookie.check().is_ok())
    }

    fn windows(&self) -> Vec<u32> {
        self.connection
            .get_property(
                false,
                self.root,
                self.client_list,
                AtomEnum::WINDOW,
                0,
                u32::MAX,
            )
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| Some(reply.value32()?.collect()))
            .unwrap_or_default()
    }

    fn title_of(&self, window: u32) -> Option<String> {
        let reply = self
            .connection
            .get_property(false, window, self.window_name, AtomEnum::ANY, 0, 256)
            .ok()?
            .reply()
            .ok()?;
        String::from_utf8(reply.value).ok()
    }
}

/// The newest window in `windows` that this program opened, other than
/// `main`, and that is called `title`.
///
/// The X server gives each program its own range of ids, `same_client` being
/// the bits that tell the ranges apart. Going by the title alone would find
/// another application's "Settings".
fn ours_called(
    windows: &[u32],
    main: u32,
    same_client: u32,
    title: &str,
    title_of: impl Fn(u32) -> Option<String>,
) -> Option<u32> {
    windows
        .iter()
        .rev()
        .copied()
        .filter(|window| *window != main && window & same_client == main & same_client)
        .find(|window| title_of(*window).as_deref() == Some(title))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASK: u32 = !0x001f_ffff;
    const MAIN: u32 = 0x0080_0003;

    fn find(windows: &[(u32, &str)]) -> Option<u32> {
        let ids: Vec<u32> = windows.iter().map(|(id, _)| *id).collect();
        ours_called(&ids, MAIN, MASK, "Settings", |id| {
            windows
                .iter()
                .find(|(window, _)| *window == id)
                .map(|(_, title)| title.to_string())
        })
    }

    #[test]
    fn our_own_window_is_found_by_its_title() {
        let windows = [
            (MAIN, "OpenXterm"),
            (0x0080_0009, "About OpenXterm"),
            (0x0080_000b, "Settings"),
        ];
        assert_eq!(find(&windows), Some(0x0080_000b));
    }

    #[test]
    fn another_programs_window_of_that_name_is_left_alone() {
        assert_eq!(
            find(&[(MAIN, "OpenXterm"), (0x00a0_000b, "Settings")]),
            None
        );
    }

    #[test]
    fn the_main_window_is_never_put_above_itself() {
        assert_eq!(find(&[(MAIN, "Settings")]), None);
        assert_eq!(find(&[]), None);
    }
}
