use std::path::Path;

use openxterm::updater::{
    build_progress, cargo_build_finished, cargo_compiling_crate, detect_install_kind,
    lockfile_package_count, parse_commits_behind, update_commands, with_appimage,
    working_tree_is_clean, InstallKind, UpdateStage,
};

#[test]
fn a_package_managed_binary_is_never_self_updated() {
    // dpkg/rpm own these files. Replacing one behind the package manager's
    // back leaves its database describing a file that no longer matches, so
    // the updater has to refuse - even when a checkout happens to sit nearby,
    // which is the case on a developer's machine.
    let checkout = Path::new("/home/user/src/OpenXterm");
    for packaged in [
        "/usr/bin/openxterm",
        "/usr/local/bin/openxterm",
        "/bin/openxterm",
        "/opt/openxterm/openxterm",
        "/snap/openxterm/current/bin/openxterm",
        "/nix/store/abc123-openxterm/bin/openxterm",
    ] {
        let kind = detect_install_kind(Path::new(packaged), Some(checkout), true);
        assert_eq!(
            kind,
            InstallKind::SystemPackage,
            "{packaged} must be treated as package-managed"
        );
        assert!(!kind.can_self_update(), "{packaged}");
        assert!(
            kind.advice().contains("package manager"),
            "the advice should point at the package manager"
        );
    }
}

#[test]
fn a_checkout_can_self_update_and_a_loose_binary_cannot() {
    let exe = Path::new("/home/user/src/OpenXterm/target/release/openxterm");
    let checkout = Path::new("/home/user/src/OpenXterm");

    let source = detect_install_kind(exe, Some(checkout), true);
    assert_eq!(source, InstallKind::SourceCheckout);
    assert!(source.can_self_update());

    // Same path, but no checkout above it: nothing to pull from.
    let standalone = detect_install_kind(exe, None, false);
    assert_eq!(standalone, InstallKind::Standalone);
    assert!(!standalone.can_self_update());

    // Assert what the advice *says*, not merely that it says something. This
    // was `!is_empty()`, and under that assertion the text went stale without
    // failing anything: it told users "there are no published releases to
    // download yet" for as long as that was true, and kept saying it after
    // v0.1.0 shipped a tarball and a deb. An install that cannot rebuild
    // itself has to be pointed at the release, so the release is what the
    // assertion is about.
    let advice = standalone.advice();
    assert!(
        advice.contains("release"),
        "a standalone install must be pointed at the release archive; got {advice:?}"
    );
    assert!(
        !advice.contains("no published releases"),
        "releases exist; this advice is the stale claim it used to make: {advice:?}"
    );
}

#[test]
fn a_failed_check_is_never_read_as_up_to_date() {
    // The dangerous confusion: git writing an error where a count was expected
    // must not parse as zero, which would tell the user they were current when
    // the check had actually failed.
    assert_eq!(parse_commits_behind("0\n"), Some(0));
    assert_eq!(parse_commits_behind("  12  "), Some(12));

    for not_a_count in [
        "",
        "   ",
        "fatal: no upstream configured for branch 'main'",
        "error: unknown revision",
        "0 12",
        "-1",
        "abc",
    ] {
        assert_eq!(
            parse_commits_behind(not_a_count),
            None,
            "{not_a_count:?} must not parse as a commit count"
        );
    }
}

#[test]
fn a_dirty_working_tree_blocks_the_update() {
    // Pulling and rebuilding over local edits would produce a binary that is
    // neither the user's work nor upstream's.
    assert!(working_tree_is_clean(""));
    assert!(working_tree_is_clean("\n  \n"));
    assert!(!working_tree_is_clean(" M src/native_window.rs\n"));
    assert!(!working_tree_is_clean("?? scratch.txt\n"));
    assert!(!working_tree_is_clean("UU src/conflict.rs\n"));
}

#[test]
fn the_update_can_only_fast_forward() {
    // The safety property of the whole flow: it may advance the checkout to
    // upstream and nothing else. No merge commit, and it fails outright rather
    // than discarding local commits.
    let commands = update_commands();
    let pull = commands
        .iter()
        .find(|argv| argv.first() == Some(&"git") && argv.get(1) == Some(&"pull"))
        .expect("the flow should pull");
    assert!(
        pull.contains(&"--ff-only"),
        "pull must be fast-forward only, got {pull:?}"
    );

    // The rebuild is locked, so an update cannot silently bump dependencies
    // beyond what upstream committed in Cargo.lock.
    let build = commands
        .iter()
        .find(|argv| argv.first() == Some(&"cargo"))
        .expect("the flow should build");
    assert!(
        build.contains(&"--locked"),
        "build must be locked: {build:?}"
    );
    assert!(build.contains(&"--release"));

    // Nothing in the flow may be destructive.
    for argv in &commands {
        for forbidden in ["reset", "checkout", "clean", "rebase", "--force", "-f"] {
            assert!(
                !argv.contains(&forbidden),
                "{argv:?} must not contain {forbidden}"
            );
        }
    }
}

#[test]
fn cargo_progress_lines_are_recognized() {
    assert_eq!(
        cargo_compiling_crate("   Compiling openxterm v0.1.0 (/home/user/src/OpenXterm)"),
        Some("openxterm")
    );
    assert_eq!(
        cargo_compiling_crate("    Fresh libc v0.2.155"),
        Some("libc")
    );
    assert_eq!(
        cargo_compiling_crate("    Finished `release` profile"),
        None
    );
    assert_eq!(cargo_compiling_crate("warning: unused variable"), None);
    assert_eq!(cargo_compiling_crate(""), None);

    assert!(cargo_build_finished(
        "    Finished `release` profile [optimized] target(s) in 1m 23s"
    ));
    assert!(!cargo_build_finished("   Compiling openxterm v0.1.0"));
}

#[test]
fn the_build_total_comes_from_the_lockfile() {
    let lockfile = "\
version = 4

[[package]]
name = \"openxterm\"
version = \"0.1.0\"

[[package]]
name = \"libc\"
version = \"0.2.155\"
";
    assert_eq!(lockfile_package_count(lockfile), 2);
    assert_eq!(lockfile_package_count(""), 0);
    // A mention inside a string value must not be counted as a package header.
    assert_eq!(lockfile_package_count("name = \"[[package]]\"\n"), 0);
}

#[test]
fn build_progress_never_claims_to_be_finished() {
    // Cargo skips fresh crates and compiles build scripts twice, so the count
    // is an estimate. A bar sitting at 100% while the build continued would be
    // worse than one that stops just short.
    assert_eq!(build_progress(0, 0), 0.0);
    assert_eq!(build_progress(5, 0), 0.0);
    assert!(build_progress(0, 300) < 0.01);
    assert!(build_progress(150, 300) > 0.4);
    assert!(build_progress(300, 300) < 1.0);
    // Overshooting the estimate must not push the bar past its cap or wrap.
    assert!(build_progress(900, 300) <= 0.98);
}

#[test]
fn every_update_stage_says_something_and_only_measurable_ones_show_a_bar() {
    let stages = [
        UpdateStage::Idle,
        UpdateStage::Checking,
        UpdateStage::UpToDate,
        UpdateStage::Behind(1),
        UpdateStage::Behind(7),
        UpdateStage::Pulling,
        UpdateStage::Building(3, 300, "libc".to_string()),
        UpdateStage::Ready,
        UpdateStage::Failed("no upstream".to_string()),
    ];
    for stage in &stages {
        assert!(!stage.label().is_empty(), "{stage:?} needs a label");
    }

    // Singular vs plural, since "1 new commits" reads as a bug to a user.
    assert!(UpdateStage::Behind(1).label().contains("1 new commit is"));
    assert!(UpdateStage::Behind(7).label().contains("7 new commits are"));

    // A bar only appears where there is real progress to report.
    assert_eq!(UpdateStage::Idle.progress(), None);
    assert_eq!(UpdateStage::Checking.progress(), None);
    assert_eq!(UpdateStage::UpToDate.progress(), None);
    assert_eq!(UpdateStage::Ready.progress(), Some(1.0));
    assert!(UpdateStage::Building(1, 10, String::new()).progress() > Some(0.0));

    // Buttons are disabled exactly while work is in flight.
    assert!(UpdateStage::Checking.is_busy());
    assert!(UpdateStage::Pulling.is_busy());
    assert!(UpdateStage::Building(1, 2, String::new()).is_busy());
    assert!(!UpdateStage::Idle.is_busy());
    assert!(!UpdateStage::Ready.is_busy());
    assert!(!UpdateStage::Failed(String::new()).is_busy());

    // The failure text is surfaced verbatim so the git or cargo message is not
    // replaced by something vaguer.
    assert!(UpdateStage::Failed("no upstream".to_string())
        .label()
        .contains("no upstream"));
}

const CRATES2: &str = r#"{"installs":{
  "ripgrep 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)":{"bins":["rg"]},
  "openxterm 0.1.0 (git+https://github.com/13bfc3s/OpenXterm.git?branch=main#dd3d859d6fb573bdc635663ffd6b5a187ef59e77)":{"bins":["openxterm"],"profile":"release"}
}}"#;

#[test]
fn a_cargo_git_install_is_read_from_cargos_own_record() {
    use openxterm::updater::{cargo_install_root, read_cargo_install};
    let root = cargo_install_root(Path::new("/home/me/.local/bin/openxterm")).expect("root");
    assert_eq!(root, Path::new("/home/me/.local"));
    assert_eq!(cargo_install_root(Path::new("/home/me/openxterm")), None);

    let install = read_cargo_install(CRATES2, &root).expect("git install");
    assert_eq!(install.git_url, "https://github.com/13bfc3s/OpenXterm.git");
    assert_eq!(install.branch.as_deref(), Some("main"));
    assert_eq!(install.rev, "dd3d859d6fb573bdc635663ffd6b5a187ef59e77");
    assert_eq!(install.root, Path::new("/home/me/.local"));
}

#[test]
fn only_a_git_install_has_somewhere_to_update_from() {
    use openxterm::updater::read_cargo_install;
    let root = Path::new("/r");
    let registry = r#"{"installs":{"openxterm 0.1.0 (registry+https://github.com/rust-lang/crates.io-index)":{"bins":["openxterm"]}}}"#;
    let path =
        r#"{"installs":{"openxterm 0.1.0 (path+file:///src/openxterm)":{"bins":["openxterm"]}}}"#;
    let default_branch = r#"{"installs":{"openxterm 0.1.0 (git+https://example.org/o.git#0123456789abcdef)":{"bins":["openxterm"]}}}"#;
    let hostile = r#"{"installs":{"openxterm 0.1.0 (git+--upload-pack=evil?branch=main#0123456789abcdef)":{"bins":["openxterm"]}}}"#;
    let bad_branch = r#"{"installs":{"openxterm 0.1.0 (git+https://example.org/o.git?branch=--exec#0123456789abcdef)":{"bins":["openxterm"]}}}"#;
    assert_eq!(read_cargo_install(registry, root), None);
    assert_eq!(read_cargo_install(path, root), None);
    assert_eq!(read_cargo_install("not json", root), None);
    assert_eq!(read_cargo_install(hostile, root), None);
    assert_eq!(read_cargo_install(bad_branch, root), None);
    let install = read_cargo_install(default_branch, root).expect("default branch");
    assert_eq!(install.branch, None);
}

#[test]
fn a_cargo_install_updates_with_the_command_that_installed_it() {
    use openxterm::updater::{
        cargo_install_argv, ls_remote_argv, parse_ls_remote, read_cargo_install,
    };
    let install = read_cargo_install(CRATES2, Path::new("/home/me/.local")).expect("install");
    assert_eq!(
        cargo_install_argv(&install),
        [
            "cargo",
            "install",
            "--git",
            "https://github.com/13bfc3s/OpenXterm.git",
            "--branch",
            "main",
            "--locked",
            "--force",
            "--root",
            "/home/me/.local",
            "openxterm"
        ]
    );
    assert_eq!(
        ls_remote_argv(&install),
        [
            "git",
            "ls-remote",
            "--",
            "https://github.com/13bfc3s/OpenXterm.git",
            "refs/heads/main"
        ]
    );
    assert_eq!(
        parse_ls_remote("cc38ac358b11576f042d6029178d49c316f4ef36\trefs/heads/main\n").as_deref(),
        Some("cc38ac358b11576f042d6029178d49c316f4ef36")
    );
    assert_eq!(parse_ls_remote(""), None);
    assert_eq!(parse_ls_remote("fatal: repository not found"), None);
}

#[test]
fn a_cargo_install_is_updatable_unless_a_package_manager_owns_the_path() {
    assert_eq!(
        detect_install_kind(Path::new("/home/me/.local/bin/openxterm"), None, true),
        InstallKind::CargoInstall
    );
    assert!(InstallKind::CargoInstall.can_self_update());
    let advice = InstallKind::CargoInstall.advice();
    assert!(
        advice.contains("cargo install") && advice.contains("same branch"),
        "{advice}"
    );
    assert_eq!(
        detect_install_kind(Path::new("/usr/bin/openxterm"), None, true),
        InstallKind::SystemPackage
    );
    assert_eq!(
        UpdateStage::NewerCommit(
            "dd3d859d6fb573bdc635663ffd6b5a187ef59e77".into(),
            "cc38ac358b11576f042d6029178d49c316f4ef36".into()
        )
        .label(),
        "A newer build is available: cc38ac358 (installed: dd3d859d6)."
    );
}

#[test]
fn an_appimage_is_updated_by_replacing_the_file_never_in_place() {
    // The runtime mounts the image under /tmp and sets APPIMAGE; the mounted
    // path alone would read as a loose binary, or a package under /usr.
    for kind in [
        InstallKind::Standalone,
        InstallKind::SystemPackage,
        InstallKind::ReleaseInstall,
    ] {
        assert_eq!(with_appimage(kind, true), InstallKind::AppImage);
        assert_eq!(with_appimage(kind, false), kind);
    }
    assert!(!InstallKind::AppImage.can_self_update());
    assert!(!openxterm::controllers::update_flow::updates_in_window(
        InstallKind::AppImage
    ));
    assert!(InstallKind::AppImage.advice().contains(".AppImage"));
}
