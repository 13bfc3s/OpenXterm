use openxterm::controllers::remote_files_toolbar::{
    terminal_directory, toolbar, Selected, Toolbar, ToolbarInput, UploadTarget,
};

fn input<'a>(here: &'a str, selected: &'a [Selected<'a>]) -> ToolbarInput<'a> {
    ToolbarInput {
        here,
        selected,
        has_parent: true,
        ready: true,
        shell: true,
        clipboard: false,
    }
}

const FILE: Selected = Selected {
    name: "notes.txt",
    directory: false,
};
const DIR: Selected = Selected {
    name: "logs",
    directory: true,
};

#[test]
fn nothing_selected_offers_folder_actions_only() {
    assert_eq!(
        toolbar(input("/srv", &[])),
        Toolbar {
            up: true,
            upload: true,
            new_folder: true,
            download: false,
            copy: false,
            paste: false,
            rename: false,
            delete: false,
            open_terminal: Some("/srv".to_string()),
        }
    );
}

#[test]
fn one_selected_row_can_be_renamed_and_several_cannot() {
    assert!(toolbar(input("/srv", &[FILE])).rename);
    let both = toolbar(input("/srv", &[FILE, DIR]));
    assert!(!both.rename);
    assert!(both.download && both.delete);
}

#[test]
fn the_root_has_no_up() {
    let mut at_root = input("/", &[]);
    at_root.has_parent = false;
    assert!(!toolbar(at_root).up);
}

#[test]
fn a_placeholder_folder_accepts_nothing_new() {
    let mut loading = input("~", &[]);
    loading.ready = false;
    let bar = toolbar(loading);
    assert!(!bar.upload && !bar.new_folder);
    assert_eq!(bar.open_terminal, None);
}

#[test]
fn an_sftp_only_session_has_no_terminal_to_open() {
    let mut sftp = input("/srv", &[]);
    sftp.shell = false;
    assert_eq!(toolbar(sftp).open_terminal, None);
}

#[test]
fn a_terminal_opens_in_the_one_selected_folder() {
    assert_eq!(terminal_directory("/srv", &[DIR]), "/srv/logs");
    assert_eq!(terminal_directory("/", &[DIR]), "/logs");
}

#[test]
fn a_selected_file_or_several_rows_mean_the_folder_shown() {
    assert_eq!(terminal_directory("/srv", &[FILE]), "/srv");
    assert_eq!(terminal_directory("/srv", &[DIR, DIR]), "/srv");
}

#[test]
fn picked_files_go_only_where_they_were_picked_for() {
    let target = UploadTarget {
        session: "web".to_string(),
        directory: "/srv".to_string(),
    };
    assert!(target.still_matches(Some("web"), Some("/srv")));
    assert!(!target.still_matches(Some("web"), Some("/tmp")));
    assert!(!target.still_matches(Some("db"), Some("/srv")));
    assert!(!target.still_matches(None, None));
}

#[test]
fn copy_needs_a_selection_and_paste_needs_a_clipboard() {
    assert!(toolbar(input("/srv", &[FILE])).copy);
    let mut waiting = input("/srv", &[]);
    waiting.clipboard = true;
    assert!(toolbar(waiting).paste);
    waiting.ready = false;
    assert!(!toolbar(waiting).paste);
}
