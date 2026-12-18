use openxterm::controllers::entry_details::{
    entry_details, exact_size, permissions_meaning, stamp_text, symbolic_permissions, EntryFacts,
};
use openxterm::controllers::session_log::Stamp;
use openxterm::file_browser::EntryKind;

const STAMP: Stamp = Stamp {
    year: 2026,
    month: 10,
    day: 28,
    hour: 8,
    minute: 4,
    second: 59,
    utc_offset_minutes: -300,
};

#[test]
fn modes_read_as_ls_shows_them() {
    assert_eq!(symbolic_permissions("755").as_deref(), Some("rwxr-xr-x"));
    assert_eq!(symbolic_permissions("640").as_deref(), Some("rw-r-----"));
    assert_eq!(symbolic_permissions("1777").as_deref(), Some("rwxrwxrwt"));
    assert_eq!(symbolic_permissions("4755").as_deref(), Some("rwsr-xr-x"));
    assert_eq!(symbolic_permissions("2644").as_deref(), Some("rw-r-Sr--"));
}

#[test]
fn a_mode_that_is_not_octal_reads_as_nothing() {
    assert_eq!(symbolic_permissions("rwx"), None);
    assert_eq!(symbolic_permissions("98"), None);
    assert_eq!(symbolic_permissions("17777"), None);
}

#[test]
fn execute_means_open_for_a_folder_and_run_for_a_file() {
    assert_eq!(
        permissions_meaning("750", true).as_deref(),
        Some("Owner: read, write, open · Group: read, open · Others: none")
    );
    assert_eq!(
        permissions_meaning("700", false).as_deref(),
        Some("Owner: read, write, run · Group: none · Others: none")
    );
}

#[test]
fn sizes_are_exact_and_grouped() {
    assert_eq!(exact_size(0), "0 bytes");
    assert_eq!(exact_size(1), "1 byte");
    assert_eq!(exact_size(999), "999 bytes");
    assert_eq!(exact_size(1_234_567), "1.2 MiB (1,234,567 bytes)");
}

#[test]
fn times_are_local_to_the_minute() {
    assert_eq!(stamp_text(&STAMP), "2026-10-28 08:04");
}

/// An old listing line carries a date and no time.
#[test]
fn a_date_without_a_time_claims_no_time() {
    let midnight = Stamp {
        hour: 0,
        minute: 0,
        second: 0,
        ..STAMP
    };
    assert_eq!(stamp_text(&midnight), "2026-10-28");
}

#[test]
fn a_file_card_has_every_known_fact() {
    let rows = entry_details(EntryFacts {
        kind: EntryKind::File,
        size: 2048,
        symlink_target: None,
        permissions: Some("644"),
        modified: Some(STAMP),
        modified_relative: "3h ago",
    });
    assert_eq!(
        rows,
        vec![
            ("Type", "File".to_string()),
            ("Size", "2.0 KiB (2,048 bytes)".to_string()),
            ("Modified", "2026-10-28 08:04 (3h ago)".to_string()),
            ("Permissions", "rw-r--r-- (644)".to_string()),
            (
                "",
                "Owner: read, write · Group: read · Others: read".to_string()
            ),
        ]
    );
}

#[test]
fn a_folder_has_no_size_and_unknowns_are_left_out() {
    let rows = entry_details(EntryFacts {
        kind: EntryKind::Directory,
        size: 4096,
        symlink_target: None,
        permissions: None,
        modified: None,
        modified_relative: "",
    });
    assert_eq!(rows, vec![("Type", "Folder".to_string())]);
}

#[test]
fn a_link_says_where_it_goes_when_known() {
    let facts = |target| EntryFacts {
        kind: EntryKind::Symlink,
        size: 7,
        symlink_target: target,
        permissions: None,
        modified: None,
        modified_relative: "",
    };
    assert_eq!(
        entry_details(facts(Some("/srv/data")))[0].1,
        "Link to /srv/data"
    );
    assert!(entry_details(facts(None))[0]
        .1
        .starts_with("Link (double-click"));
}
