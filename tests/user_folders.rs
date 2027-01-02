use openxterm::controllers::user_folders::{config, home, state, System};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// An environment with these variables in it, and no others.
fn with<'a>(set: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| {
        set.iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.into())
    }
}

fn path(parts: &[&str]) -> Option<PathBuf> {
    Some(parts.iter().collect())
}

#[test]
fn linux_follows_the_xdg_folders_and_falls_back_to_the_home_folder() {
    let home_only = [("HOME", "/home/ada"), ("XDG_CONFIG_HOME", "")];
    assert_eq!(
        config(System::Linux, with(&home_only)),
        path(&["/home/ada", ".config", "openxterm"])
    );
    assert_eq!(
        state(System::Linux, with(&home_only)),
        path(&["/home/ada", ".local", "state", "openxterm"])
    );
    let xdg = [("XDG_CONFIG_HOME", "/c"), ("XDG_STATE_HOME", "/s")];
    assert_eq!(
        config(System::Linux, with(&xdg)),
        path(&["/c", "openxterm"])
    );
    assert_eq!(state(System::Linux, with(&xdg)), path(&["/s", "openxterm"]));
}

#[test]
fn macos_uses_the_library_folder() {
    let set = [("HOME", "/Users/ada"), ("XDG_CONFIG_HOME", "/c")];
    let library = Path::new("/Users/ada").join("Library");
    assert_eq!(
        config(System::MacOs, with(&set)),
        Some(library.join("Application Support").join("OpenXterm"))
    );
    assert_eq!(
        state(System::MacOs, with(&set)),
        Some(library.join("Logs").join("OpenXterm"))
    );
}

/// `HOME` is there as well when Git Bash or the like started OpenXterm, with a
/// path that Windows does not understand.
#[test]
fn windows_uses_its_own_variables() {
    let set = [
        ("HOME", "/c/Users/ada"),
        ("USERPROFILE", r"C:\Users\ada"),
        ("APPDATA", r"C:\Users\ada\AppData\Roaming"),
        ("LOCALAPPDATA", r"C:\Users\ada\AppData\Local"),
    ];
    assert_eq!(home(System::Windows, with(&set)), path(&[r"C:\Users\ada"]));
    assert_eq!(
        config(System::Windows, with(&set)),
        path(&[r"C:\Users\ada\AppData\Roaming", "OpenXterm"])
    );
    assert_eq!(
        state(System::Windows, with(&set)),
        path(&[r"C:\Users\ada\AppData\Local", "OpenXterm"])
    );
}

#[test]
fn without_a_home_folder_there_is_no_folder_at_all() {
    for system in [System::Linux, System::MacOs, System::Windows] {
        for set in [
            &[][..],
            &[("HOME", ""), ("APPDATA", ""), ("LOCALAPPDATA", "")],
        ] {
            assert_eq!(home(system, with(set)), None);
            assert_eq!(config(system, with(set)), None);
            assert_eq!(state(system, with(set)), None);
        }
    }
}
