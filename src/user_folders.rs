//! This user's folders on this system. See [`crate::controllers::user_folders`].

use crate::controllers::user_folders::{self, System};
use std::path::PathBuf;

pub fn home() -> Option<PathBuf> {
    user_folders::home(System::CURRENT, |name| std::env::var_os(name))
}

pub fn config() -> Option<PathBuf> {
    user_folders::config(System::CURRENT, |name| std::env::var_os(name))
}

pub fn state() -> Option<PathBuf> {
    user_folders::state(System::CURRENT, |name| std::env::var_os(name))
}
