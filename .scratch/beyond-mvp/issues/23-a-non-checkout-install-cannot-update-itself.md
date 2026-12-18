# A non-checkout install cannot update itself

Status: resolved

Priority: P2 · Effort: M · Supersedes the closed draft PR #165

## Problem

*Narrowed 2026-10-27:* installs made with `cargo install --git` are now their
own `InstallKind::CargoInstall` and update by re-running that same command
(`openxterm --update`, or Help > Check for updates), checked against the
commit cargo recorded. That is a source build by the user's own choice, not
the approach rejected below. What remains here is the tarball install,
`Standalone`.

`InstallKind::can_self_update` is true only for `SourceCheckout`. A user who
installed from the release tarball gets `Standalone` and is told to fetch the
archive and swap the binary by hand; `release-process.md` lists this under what
is not automated, as "installed users have no upgrade path".

That gap was worth closing before and is worth closing now, but for a different
reason than it was in July. The design has changed under it.

## Why the previous attempt is not the answer

Draft PR #165 aimed at this and was closed unmerged. Its approach was to build
the canonical `main` revision with `cargo install --git … --rev …` into private
per-user staging, validate the staged ELF, and atomically replace
`~/.local/bin/openxterm`. That was reasonable *because nothing was published*:
a source build was the only way to obtain a newer binary.

`v0.1.0` changed that. There is now a release carrying
`openxterm-<version>-linux-x86_64.tar.gz`, `openxterm_<version>_amd64.deb`, and
a `.sha256` beside each. Downloading a published artifact is strictly better
than rebuilding one:

- no Rust toolchain is needed on the user's machine, which a source build
  requires and a tarball user has no reason to have;
- the `.sha256` is a real integrity check, where a local build only proves that
  whatever was fetched compiled;
- it is a fraction of the code - no cargo process group to supervise, cancel, or
  parse progress out of.

So the goal survives and the mechanism does not. Do not port #165's diff. Its
head also shares no ancestor with `main` after the history rewrite, so there is
nothing to rebase even if the approach were still right.

## Shape of the work

- Ask the release API for the newest tag and compare it to the running
  version. `src/updater.rs` already has the "is there something newer" and
  "what may this installation do" decisions; only the source of the answer
  changes for this install kind.
- Download the tarball and its `.sha256`, verify the digest before unpacking
  anything, and reject a mismatch loudly. The existing `verify-x86_64.sh`
  reasoning applies to the unpacked binary too.
- Reuse what already works: `InstallKind` keeps `SystemPackage` pointed at the
  package manager and must keep refusing to overwrite it, and the existing
  replace-and-rollback shape (write, mode, sync, rename, keep a handle to
  restore) is the part of #165 worth learning from rather than copying.
- Keep the pure decisions in a controller with a test file, per
  `docs/architecture/controllers.md`. Nothing that names an `egui` type.

## Watch out for

- **This downloads and executes code.** The digest check is the whole security
  argument; nothing may run before it passes. A private repository's release
  assets also need credentials to fetch, so an unauthenticated download of a
  private release returns a 9-byte "Not Found" - a plausible way to "verify"
  nothing at all if the checksum step is skipped or its failure ignored.
- Attestation is skipped while the repository is private
  (`release-artifacts.yml`), so provenance cannot be verified yet even though
  the docs describe how. Do not write code that claims to check it.
- The advice strings are user-visible and went stale once already because a
  test only asserted they were non-empty. Assert what they *say*.

## Resolution

2026-12-17. Closed by `cffc096` and `8660965` (#158): `packaging/install.sh`
downloads a release tarball, verifies it before unpacking, installs per user
and records the installation, which `updater::InstallKind::ReleaseInstall`
then updates from Help > Check for updates or `openxterm --update` by running
the verified installer copy (`self_update::run_release_installer`). A binary
unpacked by hand stays `Standalone`, and its advice sends the user to
`install.sh` once, after which it updates itself. Downloading into an
unrecorded location was deliberately not built: the installer's record is
what makes the replace-and-rollback safe.
