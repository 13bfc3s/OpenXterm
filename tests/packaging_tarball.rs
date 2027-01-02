#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn tarball_packaging_script_creates_runnable_linux_artifact() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after unix epoch")
        .as_nanos();
    let out_dir = std::env::temp_dir().join(format!("openxterm-packaging-test-{unique}"));
    fs::create_dir_all(&out_dir).expect("failed to create temporary package output directory");

    let script = format!("{repo}/packaging/tarball/build.sh");
    let output = Command::new("bash")
        .arg(&script)
        .env("OPENXTERM_PACKAGE_OUT_DIR", &out_dir)
        .output()
        .expect("failed to run tarball packaging script");

    assert!(
        output.status.success(),
        "packaging script should succeed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let artifact = out_dir.join(format!(
        "openxterm-{}-linux-x86_64.tar.gz",
        env!("CARGO_PKG_VERSION")
    ));
    assert!(artifact.is_file(), "expected artifact at {artifact:?}");

    let listing = Command::new("tar")
        .arg("-tzf")
        .arg(&artifact)
        .output()
        .expect("failed to inspect tarball");
    assert!(listing.status.success(), "tarball should be readable");
    let files = String::from_utf8(listing.stdout).expect("tar listing should be utf-8");

    assert!(
        files.contains("openxterm/bin/openxterm"),
        "tarball should include runnable binary: {files}"
    );
    assert!(
        files.contains("openxterm/README.md"),
        "tarball should include README: {files}"
    );
    assert!(
        files.contains("openxterm/INSTALL.md"),
        "tarball should include install instructions: {files}"
    );
    assert!(
        files.contains("openxterm/VERSION"),
        "tarball should include a version marker: {files}"
    );
    assert!(
        files.contains("openxterm/share/applications/openxterm.desktop"),
        "tarball should include a desktop entry: {files}"
    );
    for font in ["OpenXtermSymbols", "Geist"] {
        assert!(
            files.contains(&format!("openxterm/LICENSES/{font}-LICENSE.txt")),
            "bundled font license must ship with the tarball: {files}"
        );
    }
    for license in [
        "Ubuntu-UFL-1.0.txt",
        "NotoEmoji-OFL-1.1.txt",
        "Hack-LICENSE.txt",
        "emoji-icon-font-MIT.txt",
    ] {
        assert!(
            files.contains(&format!("openxterm/LICENSES/egui-fonts/{license}")),
            "egui's embedded font license {license} must ship with the tarball: {files}"
        );
    }

    let checksum = out_dir.join(format!(
        "openxterm-{}-linux-x86_64.tar.gz.sha256",
        env!("CARGO_PKG_VERSION")
    ));
    assert!(
        checksum.is_file(),
        "expected sha256 checksum file at {checksum:?}"
    );
    let checksum_text = fs::read_to_string(&checksum).expect("checksum should be readable");
    assert!(
        checksum_text.contains(&format!(
            "openxterm-{}-linux-x86_64.tar.gz",
            env!("CARGO_PKG_VERSION")
        )),
        "checksum should name the artifact: {checksum_text}"
    );
    assert_eq!(
        checksum_text.split_whitespace().next().map(str::len),
        Some(64),
        "checksum should start with a sha256 digest: {checksum_text}"
    );

    let extract_dir = out_dir.join("extract");
    fs::create_dir_all(&extract_dir).expect("failed to create extraction directory");
    let extract = Command::new("tar")
        .arg("-xzf")
        .arg(&artifact)
        .arg("-C")
        .arg(&extract_dir)
        .output()
        .expect("failed to extract tarball");
    assert!(extract.status.success(), "tarball should extract cleanly");
    let version_text = fs::read_to_string(extract_dir.join("openxterm/VERSION"))
        .expect("VERSION marker should be readable");
    assert_eq!(version_text.trim(), env!("CARGO_PKG_VERSION"));
    let architecture = Command::new("bash")
        .arg(format!("{repo}/packaging/verify-x86_64.sh"))
        .arg(extract_dir.join("openxterm/bin/openxterm"))
        .output()
        .expect("inspect packaged executable architecture");
    assert!(
        architecture.status.success(),
        "tarball executable must be x86_64: {}",
        String::from_utf8_lossy(&architecture.stderr)
    );

    fs::remove_dir_all(&out_dir).expect("failed to remove temporary package output directory");
}

#[test]
fn ci_builds_and_uploads_linux_release_artifact_with_checksum() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow_path = repo.join(".github/workflows/release-artifacts.yml");
    assert!(
        workflow_path.is_file(),
        "release artifact workflow should exist at {workflow_path:?}"
    );

    let workflow = fs::read_to_string(&workflow_path).expect("workflow should be readable");
    // The packages are built by the container script, which runs both
    // packaging scripts; see `release_packages_are_built_on_the_glibc_floor`.
    let container_build = fs::read_to_string(repo.join("tools/build-release-in-container.sh"))
        .expect("container build script should be readable");
    assert!(
        workflow.contains("tools/build-release-in-container.sh")
            && container_build.contains("packaging/tarball/build.sh")
            && container_build.contains("packaging/deb/build.sh"),
        "workflow should build the tarball and deb artifacts"
    );
    assert!(
        workflow.contains("actions/upload-artifact"),
        "workflow should upload the built artifact"
    );
    assert!(
        workflow.contains("*.tar.gz") && workflow.contains("*.tar.gz.sha256"),
        "workflow should upload both tarball and checksum"
    );
    assert!(
        workflow.contains("permissions:") && workflow.contains("contents: read"),
        "workflow should run with read-only contents permissions and no release secrets"
    );
    assert!(
        workflow.contains("packaging/verify-x86_64.sh"),
        "workflow should independently inspect packaged executable architecture"
    );
    assert!(
        workflow.contains("dpkg-deb --field") && workflow.contains("Architecture"),
        "workflow should independently verify Debian architecture metadata"
    );
    // The invariant is that every extraction cleans up after itself, not that
    // there happen to be two of them. Asserting a frozen count made this fail
    // when a third extraction was added, which says nothing about correctness.
    let extractions = workflow.matches("extract_dir=$(mktemp -d)").count();
    let cleanups = workflow
        .matches("trap 'rm -rf \"$extract_dir\"' EXIT")
        .count();
    assert!(extractions > 0, "the workflow should extract the artifact");
    assert_eq!(
        cleanups, extractions,
        "every extraction should clean its temporary directory"
    );
    assert!(
        !workflow.contains(r#"trap 'rm -rf \"$extract_dir\"' EXIT"#),
        "cleanup trap must not preserve backslashes around the directory"
    );
}

#[test]
fn tarball_packaging_rejects_non_x86_64_target_before_build() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("openxterm-arch-reject-{unique}"));
    let fake_bin = root.join("bin");
    fs::create_dir_all(&fake_bin).expect("create fake bin directory");
    let fake_cargo = fake_bin.join("cargo");
    fs::write(
        &fake_cargo,
        "#!/bin/sh\nprintf 'unexpected cargo invocation\\n' >&2\nexit 99\n",
    )
    .expect("write fake cargo");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755))
        .expect("make fake cargo executable");
    let path = format!(
        "{}:{}",
        fake_bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let output = Command::new("bash")
        .arg(format!("{repo}/packaging/tarball/build.sh"))
        .env("PATH", path)
        .env("OPENXTERM_PACKAGE_TARGET", "linux-i686")
        .env("OPENXTERM_PACKAGE_OUT_DIR", root.join("out"))
        .output()
        .expect("run tarball packaging script");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "unsupported target must fail");
    assert!(stderr.contains("linux-x86_64"), "{stderr}");
    assert!(!stderr.contains("unexpected cargo invocation"), "{stderr}");

    fs::remove_dir_all(root).expect("remove temporary architecture test directory");
}

/// A `v*` tag used to run release-artifacts.yml and nothing else: ci.yml
/// triggers on `push: branches`, which does not match a tag ref, and the
/// publish job depended only on the two build jobs. So a tag could publish a
/// release with no fmt, clippy, build or test having run on it, against a
/// release process that requires "CI green on release commit".
///
/// Cross-workflow triggers cannot express that dependency, which is why the
/// gates are a callable workflow the publish job lists in `needs`.
#[test]
fn publishing_a_release_depends_on_the_quality_gates() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let release = fs::read_to_string(repo.join(".github/workflows/release-artifacts.yml"))
        .expect("release workflow should be readable");
    let ci = fs::read_to_string(repo.join(".github/workflows/ci.yml"))
        .expect("ci workflow should be readable");

    assert!(
        ci.contains("workflow_call:"),
        "the quality gates must be callable, or the release cannot depend on them"
    );
    assert!(
        release.contains("uses: ./.github/workflows/ci.yml"),
        "the release workflow must invoke the quality gates"
    );

    let needs = release
        .lines()
        .find(|line| line.trim_start().starts_with("needs: [gates"))
        .expect("the publish job must list the gates first in its needs");
    assert!(
        needs.contains("linux-packages"),
        "the publish job must still depend on the packaging job, got {needs:?}"
    );
}

/// A release built on the runner itself inherits the runner's glibc, and the
/// self-hosted runner has 2.43: its binaries do not start on Ubuntu 24.04 or
/// Debian 13, the distributions `docs/user/supported-platforms.md` promises.
/// So the packages must come from the container build on the floor, and the
/// clean-machine install test must pass on them before either is uploaded,
/// since an upload on a tag is what `publish-release` attaches to the release.
#[test]
fn release_packages_are_built_on_the_glibc_floor_and_install_tested_before_upload() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = fs::read_to_string(repo.join(".github/workflows/release-artifacts.yml"))
        .expect("release workflow should be readable");
    let container_build = fs::read_to_string(repo.join("tools/build-release-in-container.sh"))
        .expect("container build script should be readable");

    assert!(
        container_build.contains("ubuntu:24.04")
            && container_build.contains("OPENXTERM_GLIBC_FLOOR:-2.39"),
        "the container build must pin the floor distribution and check glibc 2.39"
    );
    assert!(
        !workflow.contains("run: packaging/tarball/build.sh")
            && !workflow.contains("run: packaging/deb/build.sh"),
        "a package built directly on the runner takes the runner's glibc"
    );

    let line_of = |needle: &str| {
        workflow
            .lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("the release workflow should contain {needle:?}"))
    };
    let build = line_of("run: tools/build-release-in-container.sh");
    let smoke = line_of("run: tools/install-smoke.sh ubuntu:24.04 debian:trixie");
    let first_upload = line_of("actions/upload-artifact");
    assert!(
        build < smoke && smoke < first_upload,
        "build, then install-test both images, then upload"
    );
}

/// The publish job downloads what the build jobs upload, and both are gated on
/// a `v*` tag — so the two conditions have to agree.
///
/// The uploads became conditional because Actions artifact storage is a finite
/// per-account quota: a release-mode tarball and deb uploaded on every pull
/// request push filled it, and `upload-artifact` then fails, which reads as a
/// broken packaging job rather than a full disk. A pull request already extracts
/// and executes the package in-job, so nothing was lost by only keeping the
/// artifact when a release will consume it. What *would* be lost is a release:
/// narrow the condition further — to `workflow_dispatch` alone, say — and
/// `publish-release` finds nothing to download and attests nothing.
#[test]
fn the_artifact_is_kept_whenever_a_release_will_consume_it() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = fs::read_to_string(repo.join(".github/workflows/release-artifacts.yml"))
        .expect("release workflow should be readable");
    let lines: Vec<&str> = workflow.lines().collect();
    let tag_predicate = "startsWith(github.ref, 'refs/tags/v')";

    let mut uploads = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if !line.contains("actions/upload-artifact") {
            continue;
        }
        uploads += 1;
        // The step's `if:` sits between its `- name:` and this `uses:`.
        let condition = lines[..index]
            .iter()
            .rev()
            .take_while(|line| !line.trim_start().starts_with("- name:"))
            .find(|line| line.trim_start().starts_with("if:"))
            .copied()
            .unwrap_or_default();
        assert!(
            condition.contains(tag_predicate),
            "an upload must still run on a v* tag, or the release publishes nothing; \
             the condition above line {} is {condition:?}",
            index + 1
        );
    }
    assert_eq!(
        uploads, 3,
        "expected the tarball, the deb, and the rpm and AppImage uploads"
    );

    // And the consumer is gated on the same predicate, so the two cannot drift
    // into a release that expects an artifact nobody produced.
    let publish = workflow
        .split("publish-release:")
        .nth(1)
        .expect("the publish job should exist");
    assert!(
        publish.contains(tag_predicate),
        "the publish job should be gated on the same tag predicate as the uploads"
    );
}

/// Attestation must not be able to fail the publish job.
///
/// GitHub does not offer Sigstore attestation to a user-owned private
/// repository: `actions/attest` returns "Feature not available for user-owned
/// private repositories". On the first tag, v0.1.0, every gate and both
/// packaging jobs passed and then this step failed the job, which skipped
/// `gh release create` — a green pipeline that published nothing. The step is
/// therefore conditional on the repository being public rather than fatal when
/// it is not.
///
/// The condition reads the repository's own visibility, so it is a no-op the
/// moment the repository is made public and provenance resumes with no edit
/// here. Which is why this asserts the condition exists rather than asserting
/// the repository is private.
#[test]
fn attestation_cannot_fail_a_release_on_a_private_repository() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = fs::read_to_string(repo.join(".github/workflows/release-artifacts.yml"))
        .expect("release workflow should be readable");
    let lines: Vec<&str> = workflow.lines().collect();

    let attest = lines
        .iter()
        .position(|line| line.contains("actions/attest-build-provenance"))
        .expect("the publish job should attest build provenance");

    // The step's `if:` sits between its `- name:` and this `uses:`, the same
    // shape `the_artifact_is_kept_whenever_a_release_will_consume_it` reads.
    let condition = lines[..attest]
        .iter()
        .rev()
        .take_while(|line| !line.trim_start().starts_with("- name:"))
        .find(|line| line.trim_start().starts_with("if:"))
        .copied()
        .unwrap_or_default();

    assert!(
        condition.contains("github.event.repository.private"),
        "the attest step must be gated on repository visibility, or a private \
         repository's release publishes nothing; the condition found was {condition:?}"
    );

    // And the release must still be created when attestation is skipped: a
    // condition on `Create release with artifacts` that also excluded a private
    // repository would reintroduce exactly the failure this guards.
    let create = lines
        .iter()
        .position(|line| line.contains("Create release with artifacts"))
        .expect("the publish job should create the release");
    let create_condition = lines[create..]
        .iter()
        .take_while(|line| !line.contains("run:"))
        .find(|line| line.trim_start().starts_with("if:"))
        .copied()
        .unwrap_or_default();
    assert!(
        !create_condition.contains("github.event.repository.private"),
        "creating the release must not depend on attestation being available; \
         the condition found was {create_condition:?}"
    );
}

/// A run on a tag must never be cancelled by another run.
///
/// This workflow had no `concurrency` group of its own, so the only one in play
/// was `ci.yml`'s — and `github.workflow` there resolves to the *calling*
/// workflow's name, which put two runs' `gates` jobs in one group with
/// `cancel-in-progress: true`. Pushing v0.1.0 twice in twelve seconds was
/// enough: the second run's gates evicted the first run's, `publish-release`
/// was skipped for want of its dependency, and a green build published nothing.
///
/// `release-process.md` tells a maintainer to re-tag when a publish fails, so
/// two runs on one tag is a situation this workflow is documented into and has
/// to survive. Queueing the second is what makes it survivable: it eventually
/// fails on `gh release create` because the release exists, which is a red run
/// rather than a missing release.
#[test]
fn a_run_on_a_tag_is_never_cancelled_by_another_run() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = fs::read_to_string(repo.join(".github/workflows/release-artifacts.yml"))
        .expect("release workflow should be readable");
    let lines: Vec<&str> = workflow.lines().collect();

    // The workflow-level block, not a job-level one: it starts at column zero.
    let start = lines
        .iter()
        .position(|line| *line == "concurrency:")
        .expect("the release workflow should declare a concurrency group");
    let block: Vec<&str> = lines[start + 1..]
        .iter()
        .take_while(|line| line.starts_with(char::is_whitespace))
        .copied()
        .collect();

    let group = block
        .iter()
        .find(|line| line.trim_start().starts_with("group:"))
        .expect("the concurrency block should name a group");
    assert!(
        group.contains("github.ref"),
        "the group must be per-ref, or unrelated tags and branches serialise \
         against each other; the group found was {group:?}"
    );

    let cancel = block
        .iter()
        .find(|line| line.trim_start().starts_with("cancel-in-progress:"))
        .copied()
        .unwrap_or_default();
    let setting = cancel
        .split_once("cancel-in-progress:")
        .map(|(_, value)| value.trim())
        .unwrap_or_default();
    assert_ne!(
        setting, "true",
        "cancelling unconditionally is what lost the first v0.1.0 release: a \
         second push of a tag must queue behind the first, not evict it"
    );
    assert!(
        setting.contains("refs/tags/"),
        "the cancel setting must exempt tags specifically, so a superseded \
         branch build is still dropped; the setting found was {setting:?}"
    );
}

/// No gate may depend on a third-party apt repository.
///
/// `apt-get update` exits non-zero if *any* configured repository serves a bad
/// index, and the runner image ships lists this build never installs from. On
/// 2026-09-09 Google's Chrome repository published a Release file that
/// disagreed with its own `Packages.gz`; `Install terminal compatibility
/// fixtures` failed twice in a row, and because the gates run in order, fmt,
/// lint, build and test never ran at all — on a change that touched none of it.
///
/// Every package the workflows install comes from Ubuntu's archives, which the
/// image keeps in `/etc/apt/sources.list`, so each `apt-get update` is pointed
/// at an empty `sources.list.d` and never consults a third party at all.
///
/// This asserts the flag rather than a neighbouring line, because the first
/// attempt at this fix deleted the lists by name — and `rm -f` matches nothing
/// silently, so it changed nothing while reading like a fix and the failure
/// came straight back. An assertion satisfied by a line that merely *mentions*
/// the directory would have been satisfied by that broken version too.
#[test]
fn no_apt_get_update_runs_with_third_party_repositories_configured() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0usize;
    for workflow in [
        ".github/workflows/ci.yml",
        ".github/workflows/release-artifacts.yml",
        ".github/workflows/security.yml",
        ".github/workflows/historical-verification.yml",
    ] {
        let text = fs::read_to_string(repo.join(workflow))
            .unwrap_or_else(|error| panic!("{workflow} should be readable: {error}"));
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            // Comments explaining the prune mention the command too, and they
            // sit above it by construction.
            if !line.contains("apt-get update") || line.trim_start().starts_with('#') {
                continue;
            }
            checked += 1;
            // The prune sits in the same `run:` block, above the update.
            assert!(
                line.contains("Dir::Etc::sourceparts="),
                "{workflow} line {} runs `apt-get update` across every configured \
                 repository, so a bad index at any third party the runner image \
                 happens to ship fails this gate; point it at an empty \
                 sources.list.d instead",
                index + 1
            );
        }
    }
    // ci.yml's; the release workflow no longer runs apt on the runner at all
    // (its packages are built and installed in containers).
    assert!(
        checked >= 1,
        "expected to find the apt-get update steps; found {checked}"
    );
}

/// Every external action must be pinned to a full commit digest.
///
/// The threat model names the build and release pipeline as a trust boundary
/// and asks for pinned automation, and the release job runs with
/// `contents: write`. A moving tag like `@v4` means whoever controls that tag
/// controls what runs with that token.
///
/// One subtlety worth keeping in the test rather than in a comment somewhere:
/// resolving a tag is not always the same as resolving a commit.
/// `gitleaks/gitleaks-action`'s `v2` is an *annotated* tag, so
/// `refs/tags/v2` names a tag object and only `refs/tags/v2^{}` names the
/// commit. Pinning the tag object would not work.
///
/// A second one, for whoever bumps these next. A digest hides the version, so
/// the trailing comment is the only thing saying what was pinned — and the
/// version number does not tell you which Node runtime the action declares.
/// When the Node 20 deprecation forced a bump, `actions/checkout@v5` and
/// `actions/cache@v5` were `node24` while `actions/upload-artifact@v5` and
/// `actions/download-artifact@v5` were still `node20`; those needed v6 and v7.
/// Read it rather than infer it:
///
/// ```text
/// git init probe && cd probe && git remote add origin https://github.com/<repo>
/// git fetch --filter=blob:none --depth 1 origin refs/tags/<tag>:refs/tags/<tag>
/// git cat-file -p refs/tags/<tag>^{tree}          # find the action.yml blob
/// git cat-file -p <blob> | grep -A3 '^runs:'      # and read `using:`
/// ```
///
/// Checking the inputs the workflow passes still exist in the same blob is
/// what stops a runtime bump from silently becoming a behaviour change.
#[test]
fn every_external_action_is_pinned_to_a_commit_digest() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows");
    let mut checked = 0usize;

    for entry in fs::read_dir(&workflows).expect("workflow directory should be readable") {
        let path = entry.expect("directory entry should be readable").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("workflow should be readable");
        for (number, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            let Some(reference) = trimmed
                .strip_prefix("- uses:")
                .or_else(|| trimmed.strip_prefix("uses:"))
            else {
                continue;
            };
            let reference = reference.trim();
            // A local reusable workflow is this repository's own code.
            if reference.starts_with("./") {
                continue;
            }
            let (_, pin) = reference.split_once('@').unwrap_or_else(|| {
                panic!(
                    "{}:{} uses an action with no ref at all: {reference}",
                    path.display(),
                    number + 1
                )
            });
            // Trailing `# v4`-style comments are the readable half of the pin.
            let digest = pin.split_whitespace().next().unwrap_or("");
            assert!(
                digest.len() == 40 && digest.chars().all(|c| c.is_ascii_hexdigit()),
                "{}:{} is not pinned to a 40-character commit digest: {reference}",
                path.display(),
                number + 1
            );
            checked += 1;
        }
    }

    assert!(
        checked >= 8,
        "expected to find the pipeline's actions, only checked {checked}"
    );
}
