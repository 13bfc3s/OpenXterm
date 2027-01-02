//! The system's own folder and file pickers: not done yet outside Linux.

use std::path::PathBuf;

const MISSING: &str = "choosing a folder is not possible on this system yet";

pub fn pick_folder(_: &str, _: &str, _: &str) -> Result<Option<PathBuf>, String> {
    Err(MISSING.to_string())
}

pub fn pick_files(_: &str, _: &str, _: &str) -> Result<Vec<PathBuf>, String> {
    Err(MISSING.to_string())
}
