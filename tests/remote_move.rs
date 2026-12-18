use openxterm::controllers::remote_move::moved_into;

#[test]
fn a_file_moves_into_a_sibling_folder() {
    assert_eq!(
        moved_into("/home/user/report.txt", "/home/user/docs").as_deref(),
        Some("/home/user/docs/report.txt")
    );
}

#[test]
fn a_folder_moves_into_a_sibling_folder() {
    assert_eq!(
        moved_into("/srv/src/", "/srv/archive").as_deref(),
        Some("/srv/archive/src")
    );
}

#[test]
fn moving_into_the_root_keeps_one_slash() {
    assert_eq!(moved_into("/srv/a.txt", "/").as_deref(), Some("/a.txt"));
}

#[test]
fn a_drop_onto_itself_or_its_own_folder_does_nothing() {
    assert_eq!(moved_into("/srv/docs", "/srv/docs"), None);
    assert_eq!(moved_into("/srv/docs/a.txt", "/srv/docs"), None);
    assert_eq!(moved_into("/a.txt", "/"), None);
}

#[test]
fn a_folder_cannot_go_inside_its_own_subtree() {
    assert_eq!(moved_into("/srv/docs", "/srv/docs/old"), None);
    // A name that merely starts the same is a different folder.
    assert_eq!(
        moved_into("/srv/docs", "/srv/docs-old").as_deref(),
        Some("/srv/docs-old/docs")
    );
}

#[test]
fn nothing_to_move_is_no_move() {
    assert_eq!(moved_into("", "/srv"), None);
    assert_eq!(moved_into("/", "/srv"), None);
    assert_eq!(moved_into("/srv/a", ""), None);
}
