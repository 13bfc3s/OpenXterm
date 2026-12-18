use openxterm::controllers::remote_clipboard::{
    free_name, plan_paste, ClipEntry, PasteStep, RemoteClipboard,
};

fn clip(cut: bool, entries: &[(&str, bool)]) -> RemoteClipboard {
    RemoteClipboard {
        session: "web".to_string(),
        entries: entries
            .iter()
            .map(|(path, directory)| ClipEntry {
                path: path.to_string(),
                directory: *directory,
            })
            .collect(),
        cut,
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_free_name_is_kept() {
    assert_eq!(free_name("app.log", false, &names(&["other"])), "app.log");
}

#[test]
fn a_taken_name_gets_a_copy_suffix_before_the_extension() {
    assert_eq!(
        free_name("app.log", false, &names(&["app.log"])),
        "app copy.log"
    );
    assert_eq!(
        free_name("app.log", false, &names(&["app.log", "app copy.log"])),
        "app copy 2.log"
    );
}

#[test]
fn folders_and_dotfiles_are_not_split_at_the_dot() {
    assert_eq!(free_name("v1.2", true, &names(&["v1.2"])), "v1.2 copy");
    assert_eq!(
        free_name(".bashrc", false, &names(&[".bashrc"])),
        ".bashrc copy"
    );
}

#[test]
fn copying_into_the_same_folder_pastes_beside_with_a_free_name() {
    let paste = plan_paste(
        &clip(false, &[("/srv/app.log", false)]),
        "/srv",
        &["app.log"],
    );
    assert_eq!(
        paste.steps,
        vec![PasteStep {
            from: "/srv/app.log".to_string(),
            to: "/srv/app copy.log".to_string(),
            directory: false,
            moves: false,
        }]
    );
}

#[test]
fn two_pasted_entries_never_get_the_same_name() {
    let paste = plan_paste(
        &clip(false, &[("/a/x.txt", false), ("/b/x.txt", false)]),
        "/srv",
        &[],
    );
    let targets: Vec<_> = paste.steps.iter().map(|step| step.to.as_str()).collect();
    assert_eq!(targets, ["/srv/x.txt", "/srv/x copy.txt"]);
}

#[test]
fn a_folder_is_never_pasted_inside_itself() {
    let paste = plan_paste(
        &clip(false, &[("/srv/site", true)]),
        "/srv/site/assets",
        &[],
    );
    assert!(paste.steps.is_empty());
    assert_eq!(paste.refused.len(), 1);
    // A sibling whose name only starts the same is fine.
    let paste = plan_paste(&clip(false, &[("/srv/site", true)]), "/srv/site2", &[]);
    assert_eq!(paste.steps.len(), 1);
}

#[test]
fn cut_moves_and_skips_entries_already_there() {
    let paste = plan_paste(
        &clip(true, &[("/srv/a", false), ("/tmp/b", false)]),
        "/srv",
        &["a"],
    );
    assert_eq!(
        paste.steps,
        vec![PasteStep {
            from: "/tmp/b".to_string(),
            to: "/srv/b".to_string(),
            directory: false,
            moves: true,
        }]
    );
}

#[test]
fn pasting_into_the_root_makes_root_paths() {
    let paste = plan_paste(&clip(false, &[("/srv/a", false)]), "/", &[]);
    assert_eq!(paste.steps[0].to, "/a");
}

#[test]
fn a_clipboard_pastes_only_into_its_own_session() {
    let clipboard = clip(false, &[("/srv/a", false)]);
    assert!(clipboard.pastes_into("web"));
    assert!(!clipboard.pastes_into("db"));
    assert!(!clip(false, &[]).pastes_into("web"));
}
