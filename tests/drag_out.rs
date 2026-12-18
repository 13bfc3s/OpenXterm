use std::path::PathBuf;

use openxterm::controllers::drag_out::{left_window, path_from_file_uri};

#[test]
fn the_drag_leaves_the_window_at_any_edge() {
    let size = (800.0, 600.0);
    assert!(!left_window((10.0, 10.0), size));
    assert!(left_window((-1.0, 10.0), size));
    assert!(left_window((10.0, 600.0), size));
    assert!(left_window((800.0, 0.0), size));
}

#[test]
fn a_picked_folder_uri_decodes_to_its_path() {
    assert_eq!(
        path_from_file_uri("file:///home/me/My%20Files/50%25"),
        Some(PathBuf::from("/home/me/My Files/50%"))
    );
    assert_eq!(
        path_from_file_uri("file://localhost/tmp/caf%C3%A9"),
        Some(PathBuf::from("/tmp/café"))
    );
}

#[test]
fn only_local_file_uris_are_paths() {
    assert_eq!(path_from_file_uri("sftp://host/tmp"), None);
    assert_eq!(path_from_file_uri("file://elsewhere/tmp"), None);
    assert_eq!(path_from_file_uri("file:///tmp/%2"), None);
    assert_eq!(path_from_file_uri("file:///tmp/a%00b"), None);
}
