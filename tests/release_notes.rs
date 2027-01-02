//! The release-notes extraction, driven as the release workflow drives it.
//!
//! The old inline `awk '/^## Unreleased/{flag=1; next} /^## /{flag=0} flag'`
//! only terminated if a second `## ` heading existed. CHANGELOG.md had exactly
//! one, so every tagged release would have shipped the whole 53 KB file as its
//! notes and no release would have recorded what went into it.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn script() -> PathBuf {
    repo().join("tools/release-notes.sh")
}

/// Run the extractor against a changelog of our choosing.
fn extract(changelog: &Path, version: &str) -> Result<String, String> {
    let output = Command::new("bash")
        .arg(script())
        .arg(version)
        .env("OPENXTERM_CHANGELOG", changelog)
        .output()
        .expect("the extractor should be runnable");
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

/// A scratch changelog, removed on drop.
struct Changelog(PathBuf);

impl Changelog {
    fn new(label: &str, body: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "openxterm-changelog-{}-{label}.md",
            std::process::id()
        ));
        std::fs::write(&path, body).expect("scratch changelog should be writable");
        Self(path)
    }
}

impl Drop for Changelog {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const SAMPLE: &str = "\
# Changelog

## Unreleased

- something in flight

## 1.2.0

- the headline feature
- a smaller fix

## 1.1.0

- older news
";

#[test]
fn a_version_section_stops_at_the_next_heading() {
    let changelog = Changelog::new("bounded", SAMPLE);
    let notes = extract(&changelog.0, "1.2.0").expect("1.2.0 has entries");

    assert!(notes.contains("the headline feature"));
    assert!(notes.contains("a smaller fix"));
    assert!(
        !notes.contains("older news"),
        "the section must stop at the next heading, got:\n{notes}"
    );
    assert!(
        !notes.contains("something in flight"),
        "the section must not reach back into Unreleased, got:\n{notes}"
    );
}

/// The defect itself: with a single heading the old awk never cleared its flag.
/// Extracting by version terminates at end of file instead of running on.
#[test]
fn a_changelog_with_one_heading_still_extracts_only_that_section() {
    let changelog = Changelog::new("single", "# Changelog\n\n## 9.9.9\n\n- the only entry\n");
    let notes = extract(&changelog.0, "9.9.9").expect("the only section has entries");
    assert_eq!(notes.trim(), "- the only entry");
}

/// A tag with no matching section must fail the release rather than publish
/// notes that do not describe it.
#[test]
fn a_missing_section_fails_instead_of_publishing_the_wrong_notes() {
    let changelog = Changelog::new("missing", SAMPLE);
    let error = extract(&changelog.0, "7.0.0").expect_err("7.0.0 has no section");
    assert!(
        error.contains("no entries under"),
        "the error should say what is missing, got: {error}"
    );
}

/// An empty section is as bad as a missing one — it would publish a blank body.
#[test]
fn an_empty_section_fails_too() {
    let changelog = Changelog::new("empty", "# Changelog\n\n## 2.0.0\n\n## 1.0.0\n\n- real\n");
    assert!(extract(&changelog.0, "2.0.0").is_err());
}

/// The workflow hands over a tag name, so a leading `v` has to be accepted.
#[test]
fn a_tag_name_is_accepted_as_well_as_a_bare_version() {
    let changelog = Changelog::new("tagname", SAMPLE);
    assert_eq!(
        extract(&changelog.0, "v1.2.0").expect("v-prefixed"),
        extract(&changelog.0, "1.2.0").expect("bare")
    );
}

/// A prefixed version must not match a longer one: `## 1.2.0-rc1` is not
/// `1.2.0`.
#[test]
fn a_version_does_not_match_a_longer_prerelease_heading() {
    let changelog = Changelog::new(
        "prerelease",
        "# Changelog\n\n## 1.2.0-rc1\n\n- candidate\n\n## 1.2.0\n\n- final\n",
    );
    assert_eq!(
        extract(&changelog.0, "1.2.0").expect("final").trim(),
        "- final"
    );
    assert_eq!(
        extract(&changelog.0, "1.2.0-rc1")
            .expect("candidate")
            .trim(),
        "- candidate"
    );
}

/// The repository's own changelog must be releasable: the version in
/// Cargo.toml needs a section, or tagging it would fail in CI.
#[test]
fn the_current_version_has_a_changelog_section() {
    let manifest =
        std::fs::read_to_string(repo().join("Cargo.toml")).expect("Cargo.toml should be readable");
    let version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = "))
        .map(|value| value.trim().trim_matches('"'))
        .expect("Cargo.toml should declare a version");

    let notes = extract(&repo().join("CHANGELOG.md"), version)
        .unwrap_or_else(|error| panic!("version {version} must be releasable: {error}"));
    assert!(
        !notes.trim().is_empty(),
        "version {version} should have real notes"
    );
}
