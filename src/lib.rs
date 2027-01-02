//! OpenXterm application library.
//!
//! Core modules will be added here as the terminal, SSH session manager,
//! secure storage, and file-transfer layers are implemented.
//!
//! A module that one system needs in another form has the same public functions
//! in `windows/` or, for what only Linux has, in `elsewhere/`. Its callers then
//! need no `cfg` of their own (ADR 0005).

pub mod askpass;
pub mod color_schemes;
pub mod control_master;
pub mod controllers;
pub mod credentials;
pub mod diagnostics;
pub mod embedded_terminal;
pub mod file_browser;
#[cfg_attr(not(target_os = "linux"), path = "elsewhere/folder_portal.rs")]
pub mod folder_portal;
#[cfg_attr(not(target_os = "linux"), path = "elsewhere/frame_pacing.rs")]
pub mod frame_pacing;
pub mod ftp;
pub mod host_keys;
pub mod host_stats;
pub mod launchers;
pub mod local_time;
pub mod logging;
pub mod mobaxterm_export;
pub mod mobaxterm_import;
pub mod native_window;
pub mod notices;
#[cfg_attr(windows, path = "windows/persistent_shell.rs")]
pub mod persistent_shell;
#[cfg_attr(windows, path = "windows/quit_signals.rs")]
pub mod quit_signals;
pub mod recovery;
pub mod remote_files;
pub mod secret_entry;
#[cfg_attr(windows, path = "windows/secure_storage.rs")]
pub mod secure_storage;
pub mod self_update;
pub mod session_store;
pub mod sessions;
pub mod sftp;
pub mod ssh;
pub mod ssh_config;
#[cfg_attr(not(target_os = "linux"), path = "elsewhere/tab_group.rs")]
pub mod tab_group;
pub mod term_render;
pub mod term_screen;
pub mod terminal_fonts;
pub mod terminal_history;
pub mod transfer_queue;
pub mod tunnels;
pub mod ui_prefs;
pub mod updater;
pub mod user_folders;
pub mod wiping_alloc;
pub mod workspace_state;
pub mod workstation;
pub mod x11;
#[cfg_attr(not(target_os = "linux"), path = "elsewhere/x11_pointer.rs")]
pub mod x11_pointer;
#[cfg_attr(not(target_os = "linux"), path = "elsewhere/x11_stacking.rs")]
pub mod x11_stacking;

/// Product display name.
pub const APP_NAME: &str = "OpenXterm";

/// Short product summary.
pub const SUMMARY: &str = if cfg!(target_os = "linux") {
    "Linux-native terminal and remote-access suite"
} else {
    "Terminal and remote-access suite"
};

/// The source commit this binary was built from, as `build.rs` found it.
pub fn build_identity() -> controllers::build_identity::BuildIdentity {
    controllers::build_identity::BuildIdentity::from_build_env(
        env!("OPENXTERM_COMMIT"),
        env!("OPENXTERM_COMMIT_SHORT"),
        env!("OPENXTERM_COMMIT_MODIFIED"),
    )
}
