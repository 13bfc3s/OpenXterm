use openxterm::controllers::remote_edit::{
    compact_stamp, downloads_dir_from_user_dirs, row_open, says_missing, side_copy_path,
    side_copy_saved, write_back, FileStamp, Observed, RowOpen, SaveWatch, WriteBack,
};
use openxterm::controllers::session_log::Stamp;
use openxterm::file_browser::EntryKind;

#[test]
fn an_unchanged_server_copy_is_written_back() {
    assert_eq!(
        write_back(b"port: 80\n", Some(b"port: 80\n")),
        WriteBack::Upload
    );
}

#[test]
fn a_server_copy_changed_since_opening_is_a_conflict() {
    assert_eq!(
        write_back(b"port: 80\n", Some(b"port: 8080\n")),
        WriteBack::Changed
    );
    // Same length, one byte different: compared by content, not by size.
    assert_eq!(write_back(b"abc", Some(b"abd")), WriteBack::Changed);
}

#[test]
fn a_server_copy_deleted_since_opening_is_a_conflict() {
    assert_eq!(write_back(b"x", None), WriteBack::Deleted);
}

#[test]
fn only_a_missing_file_reads_as_deleted() {
    assert!(says_missing("File \"/srv/app.yaml\" not found."));
    assert!(says_missing(
        "stat /srv/app.yaml: No such file or directory"
    ));
    // Anything else says nothing about the file and must not be guessed at.
    assert!(!says_missing("Connection closed"));
    assert!(!says_missing("Permission denied"));
}

#[test]
fn the_side_copy_sits_next_to_the_original_and_keeps_its_type() {
    let stamp = "20261028-023001";
    assert_eq!(
        side_copy_path("/etc/app/app.yaml", stamp),
        "/etc/app/app.mine-20261028-023001.yaml"
    );
    assert_eq!(
        side_copy_path("/home/u/.bashrc", stamp),
        "/home/u/.bashrc.mine-20261028-023001"
    );
    assert_eq!(
        side_copy_path("/opt/Makefile", stamp),
        "/opt/Makefile.mine-20261028-023001"
    );
    assert_eq!(
        side_copy_path("/a.d/b", stamp),
        "/a.d/b.mine-20261028-023001",
        "a dot in the folder is not the file's extension"
    );
    assert_eq!(
        side_copy_path("notes.tar.gz", stamp),
        "notes.tar.mine-20261028-023001.gz"
    );
}

#[test]
fn the_stamp_is_compact_and_sortable() {
    let stamp = Stamp {
        year: 2026,
        month: 10,
        day: 28,
        hour: 2,
        minute: 30,
        second: 1,
        utc_offset_minutes: -300,
    };
    assert_eq!(compact_stamp(&stamp), "20261028-023001");
}

#[test]
fn the_downloads_folder_comes_from_user_dirs() {
    let file = "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n";
    assert_eq!(
        downloads_dir_from_user_dirs(file, "/home/ada"),
        Some("/home/ada/Downloads".to_string())
    );
    assert_eq!(
        downloads_dir_from_user_dirs("XDG_DOWNLOAD_DIR=\"/data/dl\"\n", "/home/ada"),
        Some("/data/dl".to_string())
    );
    // `$HOME` itself means the folder is disabled; nothing named means none.
    assert_eq!(
        downloads_dir_from_user_dirs("XDG_DOWNLOAD_DIR=\"$HOME/\"\n", "/home/ada"),
        None
    );
    assert_eq!(
        downloads_dir_from_user_dirs("XDG_DESKTOP_DIR=\"$HOME/Desktop\"", "/home/ada"),
        None
    );
    // Anything but `$HOME/...` or an absolute path is not allowed by the spec.
    assert_eq!(
        downloads_dir_from_user_dirs("XDG_DOWNLOAD_DIR=\"Downloads\"", "/home/ada"),
        None
    );
}

#[test]
fn double_clicking_a_remote_file_edits_it_and_a_folder_or_link_goes_in() {
    assert_eq!(row_open(EntryKind::File, true), RowOpen::Edit);
    assert_eq!(row_open(EntryKind::Directory, true), RowOpen::Enter);
    assert_eq!(row_open(EntryKind::Symlink, true), RowOpen::Enter);
    assert_eq!(row_open(EntryKind::Directory, false), RowOpen::Enter);
}

#[test]
fn double_clicking_a_local_file_or_a_device_does_nothing() {
    assert_eq!(row_open(EntryKind::File, false), RowOpen::Nothing);
    assert_eq!(row_open(EntryKind::Other, true), RowOpen::Nothing);
}

fn stamp(len: u64, secs: u64) -> Option<FileStamp> {
    Some(FileStamp {
        len,
        modified: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
    })
}

#[test]
fn a_save_is_announced_once_and_stays_unsent_until_uploaded() {
    let mut watch = SaveWatch::default();
    let opened = watch.observe("a", stamp(5, 1), stamp(5, 1), || false);
    assert_eq!(opened, Observed::default());

    let saved = watch.observe("a", stamp(6, 2), stamp(5, 1), || true);
    assert_eq!(
        saved,
        Observed {
            unsent: true,
            newly: true
        }
    );
    assert!(watch.unsent(&"a"));

    // Saved again before uploading: still unsent, not announced again.
    let again = watch.observe("a", stamp(7, 3), stamp(5, 1), || true);
    assert_eq!(
        again,
        Observed {
            unsent: true,
            newly: false
        }
    );

    // The upload moves the base forward to match.
    let uploaded = watch.observe("a", stamp(7, 3), stamp(7, 4), || false);
    assert_eq!(uploaded, Observed::default());
    assert!(!watch.unsent(&"a"));
}

#[test]
fn the_bytes_are_compared_only_when_a_stamp_changes() {
    let mut watch = SaveWatch::default();
    watch.observe("a", stamp(5, 1), stamp(5, 1), || true);
    let unchanged = watch.observe("a", stamp(5, 1), stamp(5, 1), || {
        panic!("compared files whose stamps had not changed")
    });
    assert_eq!(
        unchanged,
        Observed {
            unsent: true,
            newly: false
        }
    );
}

#[test]
fn a_save_that_puts_the_file_back_as_it_was_is_not_unsent() {
    let mut watch = SaveWatch::default();
    watch.observe("a", stamp(5, 1), stamp(5, 1), || false);
    assert_eq!(
        watch.observe("a", stamp(5, 9), stamp(5, 1), || false),
        Observed::default()
    );
}

#[test]
fn an_edit_already_unsent_when_first_seen_is_not_announced() {
    let mut watch = SaveWatch::default();
    let first = watch.observe("a", stamp(6, 2), stamp(5, 1), || true);
    assert_eq!(
        first,
        Observed {
            unsent: true,
            newly: false
        }
    );
}

#[test]
fn closed_edits_are_forgotten() {
    let mut watch = SaveWatch::default();
    watch.observe("a", stamp(6, 2), stamp(5, 1), || true);
    watch.observe("b", stamp(6, 2), stamp(5, 1), || true);
    watch.retain(|key| *key == "b");
    assert!(!watch.unsent(&"a"));
    assert!(watch.unsent(&"b"));
}

/// After "Save mine beside it", the edit writes back to the user's own side
/// copy: seen live, it stayed marked unsent against the original, so quitting
/// warned that saved work would be lost and Upload edits only conflicted again.
#[test]
fn a_saved_side_copy_becomes_what_the_edit_writes_back_to() {
    let saved = side_copy_saved(
        "/home/tester/notes.txt",
        "/home/tester/notes.mine-20261029-052049.txt",
    );
    assert_eq!(saved.follows, "/home/tester/notes.mine-20261029-052049.txt");
    assert_eq!(
        saved.notice,
        "Saved yours as notes.mine-20261029-052049.txt; notes.txt keeps their changes. \
         Further uploads of this edit go to notes.mine-20261029-052049.txt."
    );
}
