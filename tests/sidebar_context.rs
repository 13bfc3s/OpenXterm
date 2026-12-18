use openxterm::controllers::sidebar_context::sidebar_for_context;
use openxterm::ui_prefs::SidebarMode::{RemoteFiles, Sessions, Snippets, Tools};

#[test]
fn a_local_tab_moves_remote_files_aside_and_remembers_it() {
    assert_eq!(
        sidebar_for_context(RemoteFiles, None, false),
        (Sessions, Some(RemoteFiles))
    );
}

#[test]
fn returning_to_a_remote_tab_brings_the_files_back() {
    let (mode, restore) = sidebar_for_context(RemoteFiles, None, false);
    assert_eq!(
        sidebar_for_context(mode, restore, true),
        (RemoteFiles, None)
    );
}

#[test]
fn a_mode_the_user_picked_meanwhile_is_kept() {
    // On the local tab the user opened Snippets: going back to the remote tab
    // must not take it away from them.
    assert_eq!(
        sidebar_for_context(Snippets, Some(RemoteFiles), true),
        (Snippets, None)
    );
    assert_eq!(
        sidebar_for_context(Tools, Some(RemoteFiles), true),
        (Tools, None)
    );
}

#[test]
fn nothing_moves_without_a_reason() {
    assert_eq!(sidebar_for_context(Sessions, None, true), (Sessions, None));
    assert_eq!(sidebar_for_context(Sessions, None, false), (Sessions, None));
    assert_eq!(
        sidebar_for_context(RemoteFiles, None, true),
        (RemoteFiles, None)
    );
    // Several local tabs in a row keep the pending restore.
    assert_eq!(
        sidebar_for_context(Sessions, Some(RemoteFiles), false),
        (Sessions, Some(RemoteFiles))
    );
}
