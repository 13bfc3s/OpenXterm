//! The desktop's own folder and file pickers, through the XDG desktop portal.
//!
//! `org.freedesktop.portal.FileChooser` shows GNOME's, KDE's or whichever
//! dialog the desktop provides, so the picker looks and behaves like every
//! other application's, and works the same inside a sandbox. The call
//! blocks until the user answers, so run it off the UI thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

/// Ask the user for a folder. `parent_window` is the portal's window handle
/// (`x11:<hex id>`, or empty), so the dialog stays above this window.
///
/// `Ok(None)` when the user cancels; `Err` when there is no portal to ask.
pub fn pick_folder(
    parent_window: &str,
    title: &str,
    accept_label: &str,
) -> Result<Option<PathBuf>, String> {
    pick(parent_window, title, accept_label, true)
        .map(|paths| paths.into_iter().next())
        .map_err(|error| error.to_string())
}

/// Ask the user for one or more files, as [`pick_folder`] asks for a folder.
///
/// An empty list when the user cancels.
pub fn pick_files(
    parent_window: &str,
    title: &str,
    accept_label: &str,
) -> Result<Vec<PathBuf>, String> {
    pick(parent_window, title, accept_label, false).map_err(|error| error.to_string())
}

fn pick(
    parent_window: &str,
    title: &str,
    accept_label: &str,
    directory: bool,
) -> zbus::Result<Vec<PathBuf>> {
    static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

    let connection = zbus::blocking::Connection::session()?;
    let sender = connection
        .unique_name()
        .map(|name| name.trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let token = format!(
        "openxterm_{}_{}",
        std::process::id(),
        NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
    );
    // Listening before asking: the answer can arrive before the call returns.
    let expected = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let request = |path: &str| {
        zbus::blocking::Proxy::new(
            &connection,
            PORTAL,
            path.to_string(),
            "org.freedesktop.portal.Request",
        )
    };
    let mut responses = request(&expected)?.receive_signal("Response")?;

    let chooser = zbus::blocking::Proxy::new(
        &connection,
        PORTAL,
        PORTAL_PATH,
        "org.freedesktop.portal.FileChooser",
    )?;
    let options: HashMap<&str, Value> = HashMap::from([
        ("handle_token", Value::from(token.as_str())),
        ("accept_label", Value::from(accept_label)),
        ("directory", Value::from(directory)),
        ("multiple", Value::from(!directory)),
        ("modal", Value::from(true)),
    ]);
    let handle: OwnedObjectPath = chooser.call("OpenFile", &(parent_window, title, options))?;
    // A portal older than handle tokens answers on a path of its own.
    if handle.as_str() != expected {
        responses = request(handle.as_str())?.receive_signal("Response")?;
    }
    let Some(message) = responses.next() else {
        return Ok(Vec::new());
    };
    let (response, mut results): (u32, HashMap<String, OwnedValue>) =
        message.body().deserialize()?;
    if response != 0 {
        return Ok(Vec::new());
    }
    let uris = results
        .remove("uris")
        .and_then(|uris| Vec::<String>::try_from(uris).ok())
        .unwrap_or_default();
    Ok(uris
        .iter()
        .filter_map(|uri| crate::controllers::drag_out::path_from_file_uri(uri))
        .collect())
}
