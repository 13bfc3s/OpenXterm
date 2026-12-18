use openxterm::controllers::build_identity::{
    from_cargo_vcs_info, modified_from_status, short_commit_from_cargo_checkout, valid_commit,
    BuildIdentity,
};

const COMMIT: &str = "90e506bd7eac1234567890abcdef1234567890ab";

#[test]
fn a_commit_is_described_short_and_says_when_the_tree_was_modified() {
    let clean = BuildIdentity::from_build_env(COMMIT, "", "0");
    assert_eq!(clean.describe(), "commit 90e506bd7eac");
    let modified = BuildIdentity::from_build_env(COMMIT, "", "1");
    assert_eq!(modified.describe(), "commit 90e506bd7eac (modified)");
    // Modified-ness unknown is not claimed either way.
    assert_eq!(
        BuildIdentity::from_build_env(COMMIT, "", "").describe(),
        "commit 90e506bd7eac"
    );
}

#[test]
fn a_build_without_git_data_says_unknown_rather_than_inventing_one() {
    let unknown = BuildIdentity::from_build_env("", "", "");
    assert_eq!(unknown.commit, None);
    assert_eq!(unknown.describe(), "commit unknown");
    // A stray "modified" with no commit means nothing.
    assert_eq!(BuildIdentity::from_build_env("", "", "1").modified, None);
}

#[test]
fn a_cargo_checkout_path_supplies_a_short_commit_when_git_cannot() {
    let path = "/home/me/.cargo/git/checkouts/openxterm-1a2b3c4d5e6f7a8b/cc38ac3/";
    assert_eq!(
        short_commit_from_cargo_checkout(path).as_deref(),
        Some("cc38ac3")
    );
    let identity = BuildIdentity::from_build_env("", "cc38ac3", "");
    assert_eq!(identity.describe(), "commit cc38ac3");
    assert_eq!(
        short_commit_from_cargo_checkout("/home/me/src/OpenXterm"),
        None
    );
    assert_eq!(
        short_commit_from_cargo_checkout("/x/git/checkouts/openxterm-1/not-a-commit/"),
        None
    );
}

#[test]
fn a_source_package_records_its_commit_in_cargo_vcs_info() {
    let json = format!("{{\n  \"git\": {{\n    \"sha1\": \"{COMMIT}\",\n    \"dirty\": true\n  }},\n  \"path_in_vcs\": \"\"\n}}");
    let identity = from_cargo_vcs_info(&json).unwrap();
    assert_eq!(identity.commit.as_deref(), Some(COMMIT));
    assert_eq!(identity.modified, Some(true));
    let clean = format!("{{\"git\":{{\"sha1\":\"{COMMIT}\"}},\"path_in_vcs\":\"\"}}");
    assert_eq!(from_cargo_vcs_info(&clean).unwrap().modified, Some(false));
    assert_eq!(from_cargo_vcs_info("{}"), None);
    assert_eq!(from_cargo_vcs_info("{\"git\":{\"sha1\":\"nothex\"}}"), None);
}

#[test]
fn only_a_full_hex_hash_is_a_commit_and_only_tracked_changes_are_modified() {
    assert_eq!(
        valid_commit(&format!(" {} \n", COMMIT.to_uppercase())).as_deref(),
        Some(COMMIT)
    );
    assert_eq!(valid_commit(&"a".repeat(64)).map(|c| c.len()), Some(64));
    for bad in [
        "",
        "90e506b",
        "fatal: not a git repository",
        &"g".repeat(40),
    ] {
        assert_eq!(valid_commit(bad), None, "{bad:?}");
    }
    assert!(!modified_from_status(""));
    assert!(!modified_from_status("\n"));
    assert!(modified_from_status(" M src/main.rs\n"));
}

/// The window icon is the hicolor set's 256 px PNG, and decodes.
#[test]
fn the_window_icon_decodes_to_the_rendered_size() {
    let icon = openxterm::native_window::window_icon();
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    // Drawn, not blank: the tile is opaque in the middle.
    let centre = ((128 * 256 + 128) * 4 + 3) as usize;
    assert_eq!(icon.rgba[centre], 255);
    // Transparent outside the rounded tile's corner.
    assert_eq!(icon.rgba[3], 0);
}
