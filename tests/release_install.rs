use std::path::Path;

use openxterm::controllers::release_install::{
    classify, installer_path, manifest_path, parse_manifest,
};
use openxterm::launchers::release_installer_argv;
use openxterm::updater::InstallKind;

#[test]
fn the_manifest_sits_in_the_prefix_the_binary_was_installed_into() {
    assert_eq!(
        manifest_path(Path::new("/home/me/.local/bin/openxterm")).as_deref(),
        Some(Path::new(
            "/home/me/.local/share/openxterm/install-manifest"
        ))
    );
    // Not a PREFIX/bin layout: no installer could have written one.
    assert_eq!(manifest_path(Path::new("/home/me/openxterm")), None);
    assert_eq!(
        manifest_path(Path::new("/home/me/src/OpenXterm/target/release/openxterm")),
        None
    );
}

#[test]
fn a_manifest_without_a_plausible_version_is_not_an_installation() {
    let prefix = Path::new("/home/me/.local");
    let install = parse_manifest(
        "version=0.2.0\ntag=v0.2.0\nsha256=ab\nverified=checksum verified\n",
        prefix,
    )
    .unwrap();
    assert_eq!(install.version, "0.2.0");
    assert_eq!(install.verified, "checksum verified");
    assert_eq!(install.prefix, prefix);
    assert_eq!(
        installer_path(&install),
        Path::new("/home/me/.local/share/openxterm/install.sh")
    );

    assert!(parse_manifest("version=0.3.0-rc.1\n", prefix).is_some());
    for bad in [
        "",
        "tag=v0.2.0\n",
        "version=\n",
        "version=latest\n",
        "versions=1.0.0\n",
    ] {
        assert_eq!(parse_manifest(bad, prefix), None, "{bad:?}");
    }
}

#[test]
fn a_release_manifest_decides_how_the_binary_updates_unless_a_package_manager_owns_it() {
    let install = parse_manifest("version=0.2.0\n", Path::new("/home/me/.local")).unwrap();
    for kind in [
        InstallKind::Standalone,
        InstallKind::CargoInstall,
        // Found from the working directory: running a release install from
        // inside a clone must not update the clone.
        InstallKind::SourceCheckout,
    ] {
        assert_eq!(
            classify(kind, Some(&install)),
            InstallKind::ReleaseInstall,
            "{kind:?}"
        );
        assert_eq!(classify(kind, None), kind);
    }
    assert_eq!(
        classify(InstallKind::SystemPackage, Some(&install)),
        InstallKind::SystemPackage
    );
}

#[test]
fn a_release_installation_updates_through_its_installer_not_cargo() {
    let kind = InstallKind::ReleaseInstall;
    // `can_self_update` means "rebuild from source"; a release install has
    // no source to rebuild. It updates in the window through install.sh
    // (controllers::update_flow::updates_in_window), and from a terminal.
    assert!(!kind.can_self_update());
    assert!(openxterm::controllers::update_flow::updates_in_window(kind));
    let advice = kind.advice();
    assert!(
        advice.contains("release key") && advice.contains("openxterm --update"),
        "{advice}"
    );
}

#[test]
fn the_installer_is_run_with_every_value_its_own_argument() {
    let installer = Path::new("/home/me/.local/share/openxterm/install.sh");
    let prefix = Path::new("/home/me/my local; rm -rf ~");
    assert_eq!(
        release_installer_argv(installer, prefix, true),
        [
            "bash",
            "/home/me/.local/share/openxterm/install.sh",
            "--prefix",
            "/home/me/my local; rm -rf ~",
            "--check",
        ]
    );
    assert_eq!(release_installer_argv(installer, prefix, false).len(), 4);
}
