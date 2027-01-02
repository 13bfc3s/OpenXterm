//! Dragging remote files out of the window.
//!
//! A drop on another application cannot be handed remote files, so a drag
//! released outside the window asks where to save them instead, through the
//! desktop's own folder picker ([`crate::folder_portal`]). This module holds
//! the decisions; the picker itself is in that adapter.

use std::path::PathBuf;

/// Whether the pointer, at `position` in window pixels, is outside a window of
/// `size` pixels: the moment a drag stops being the window's own.
pub fn left_window(position: (f32, f32), size: (f32, f32)) -> bool {
    let (x, y) = position;
    x < 0.0 || y < 0.0 || x >= size.0 || y >= size.1
}

/// The local path a `file://` URI from the folder picker names.
///
/// `None` for any other scheme, a remote host, or a path that is not
/// absolute. Percent escapes are decoded byte by byte, so a name that is not
/// UTF-8 survives.
pub fn path_from_file_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = match rest.find('/') {
        Some(0) => rest,
        Some(slash) if &rest[..slash] == "localhost" => &rest[slash..],
        _ => return None,
    };
    let mut bytes = Vec::with_capacity(path.len());
    let mut raw = path.bytes();
    while let Some(byte) = raw.next() {
        if byte == b'%' {
            let high = char::from(raw.next()?).to_digit(16)?;
            let low = char::from(raw.next()?).to_digit(16)?;
            bytes.push((high * 16 + low) as u8);
        } else {
            bytes.push(byte);
        }
    }
    if bytes.contains(&0) {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    #[cfg(not(unix))]
    String::from_utf8(bytes).ok().map(PathBuf::from)
}
