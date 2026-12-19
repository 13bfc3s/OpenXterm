# Packaging

OpenXterm's production architecture is 64-bit x86 Linux only. Release binaries target Rust `x86_64-unknown-linux-gnu`, Debian packages use `amd64`, and artifact names use `x86_64`. The project does not build or advertise 32-bit x86 (`i686`/`i386`) artifacts; other CPU architectures require an explicit project-scope change.

The first packaging proof of concept is a Linux x86_64 tarball. It is intentionally simple while the application stack is still stabilizing: build the application in release mode, stage the binary with install documentation, and archive it under `dist/`.

## Selected Release Artifact Format

- Format: compressed tarball (`.tar.gz`) plus SHA-256 checksum (`.sha256`).
- Output: `dist/openxterm-<version>-linux-x86_64.tar.gz` and `dist/openxterm-<version>-linux-x86_64.tar.gz.sha256`.
- Rationale: works without distribution-specific metadata, is easy to inspect in CI, and proves that the current codebase can produce a runnable Linux artifact before AppImage, Flatpak, deb, or rpm work begins.
- CI: `.github/workflows/release-artifacts.yml` builds the tarball and the `.deb` in an `ubuntu:24.04` container (`tools/build-release-in-container.sh`, so the binary needs glibc 2.39 whatever the runner has) on pull requests that touch packaging-sensitive paths, on `main`, on version tags, and on manual dispatch. It install-tests them on fresh Ubuntu 24.04 and Debian 13 (`tools/install-smoke.sh`), then, on a tag or a manual dispatch, uploads both with their checksums as GitHub Actions artifacts, using read-only repository permissions.
- Architecture gate: both package builders reject non-canonical labels before compiling, then inspect the staged ELF header and require `Class: ELF64`, `Data: 2's complement, little endian`, and `Machine: Advanced Micro Devices X86-64`. Debian verification also requires `Architecture: amd64`; CI independently repeats both checks on extracted artifacts. Building packages therefore requires `readelf` from GNU binutils in addition to the format-specific tools.

## Install from Source and Update

Without a release artifact, build and install the current `main` per user:

```bash
cargo install --git https://github.com/13bfc3s/OpenXterm.git --branch main --locked --root "$HOME/.local"
```

Cargo records where it installed from, so that install can update itself:

```bash
openxterm --check-update   # exit 0: up to date, 10: newer build available
openxterm --update         # rebuild the branch's newest commit and install it
```

Help > Check for updates in the window does the same. A private repository
needs git credentials (a credential helper or SSH key) for both the install
and the update; neither ever prompts for them.

## Build

```bash
packaging/tarball/build.sh
```

To write the artifact somewhere other than `dist/`, set `OPENXTERM_PACKAGE_OUT_DIR`:

```bash
OPENXTERM_PACKAGE_OUT_DIR=/tmp/openxterm-package packaging/tarball/build.sh
```

## Verify the Artifact

```bash
cd dist
sha256sum -c openxterm-<version>-linux-x86_64.tar.gz.sha256
tar -tzf openxterm-<version>-linux-x86_64.tar.gz
mkdir -p /tmp/openxterm-install
tar -xzf openxterm-<version>-linux-x86_64.tar.gz -C /tmp/openxterm-install
/tmp/openxterm-install/openxterm/bin/openxterm --version
```

## Verify the Artifact's Origin

A checksum proves the download is intact. It proves nothing about where the
file came from: a `.sha256` sitting beside its tarball on the same release page
can be replaced by whoever replaced the tarball.

**The release signature is what proves origin.** Every release carries
`SHA256SUMS`, covering the tarball, the `.deb`, the `.rpm`, the AppImage, the SBOM and `install.sh`,
and `SHA256SUMS.asc`, its detached signature by the release key
(`019C 6BBF AC90 8D91 1961  8BE0 36B3 490B 4493 6147`). `install.sh` checks it
before installing anything; by hand:

```bash
curl -fsSL https://github.com/13bfc3s.gpg | gpg --import
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The key, its fingerprint and expiry are in
[docs/user/security.md](../docs/user/security.md#verifying-a-download). The
signature is made by `tools/sign-release.sh` on the machine holding the key,
after CI publishes the tag (see `docs/development/release-process.md`).

**Build provenance, once the repository is public.** The release workflow also
asks for a Sigstore build-provenance attestation, which binds each artifact's
digest to the workflow, commit and repository that built it:

```bash
gh attestation verify openxterm-<version>-linux-x86_64.tar.gz --repo 13bfc3s/OpenXterm
gh attestation verify openxterm_<version>_amd64.deb --repo 13bfc3s/OpenXterm
```

GitHub does not offer attestation to a user-owned private repository, so while
this one is private the step is skipped and these commands find nothing. The
signature above still holds.

## Download, Run, and Update

1. Download both files from the GitHub Actions `openxterm-linux-x86_64` artifact bundle for the desired run or from a tagged release's assets:
   - `openxterm-<version>-linux-x86_64.tar.gz`
   - `openxterm-<version>-linux-x86_64.tar.gz.sha256`
2. Verify the checksum before extracting:

   ```bash
   sha256sum -c openxterm-<version>-linux-x86_64.tar.gz.sha256
   ```

3. Extract and run in-place:

   ```bash
   tar -xzf openxterm-<version>-linux-x86_64.tar.gz
   ./openxterm/bin/openxterm --help
   ```

4. Install for the current user:

   ```bash
   install -Dm755 openxterm/bin/openxterm ~/.local/bin/openxterm
   openxterm --version
   ```

5. Or let `install.sh` do steps 1 to 4 (see below), which also updates.

The tarball includes:

- `openxterm/bin/openxterm`
- `openxterm/install.sh`, the installer that updates this installation later
- `openxterm/share/applications/openxterm.desktop`
- `openxterm/share/icons/hicolor/`, the icon its `Icon=openxterm` names:
  scalable and symbolic SVGs plus PNGs from 16 to 512 px (the `.deb` installs
  them under `/usr/share/icons`, `install.sh` under `~/.local/share/icons`)
- `openxterm/README.md`, `openxterm/INSTALL.md`, `openxterm/LICENSE`,
  `openxterm/LICENSES/`, `openxterm/VERSION`

## Installer and updater (`install.sh`)

`packaging/install.sh` is published beside the tarball as a release asset
(for a first install) and travels inside it (for every update after). It
installs per user under `~/.local` without root:

- **Fetching:** downloads `openxterm-<version>-linux-x86_64.tar.gz` and its
  `.sha256` over HTTPS from this repository's releases. The release is the
  latest one, read from the `releases/latest` redirect, or `--version vX.Y.Z`.
  With `--from-dir DIR` it uses files already downloaded instead.
- **Machine check:** refuses anything but x86_64 Linux with glibc 2.39 or
  newer, before downloading.
- **Verification:** the checksum file must hold exactly one line naming
  exactly this tarball, and the hash must match. The archive is listed before
  extraction and refused if any entry is not a plain file or directory under
  `openxterm/`. The binary must be an x86-64 ELF that reports the expected
  version.
- **Signature:** the release key (`packaging/signing-key.asc`, fingerprint in
  `packaging/signing-key.fingerprint`) is built into the script between
  `# BEGIN RELEASE KEY` and `# END RELEASE KEY`, so a copy downloaded on its
  own carries it. The release's `SHA256SUMS` must carry a valid signature by
  exactly that key, checked in a keyring holding nothing else, and must list
  the tarball's hash. Otherwise nothing is installed: an unsigned release is
  refused, never downgraded to checksum-only. It never trusts a key that the
  release itself supplies. Needs `gpg`. The signature is made after
  publishing, by `tools/sign-release.sh`.
- **Replacement:** the new binary is renamed over the old one, the old one is
  kept as `bin/.openxterm.previous`, and it is put back if the new one does
  not run in place. A binary it did not install, such as a `cargo install`
  copy, is not overwritten without `--replace`.
- **Records:** writes `share/openxterm/install-manifest` (version, tarball
  hash, the source commit the binary reports, source, what was verified). `openxterm --check-update` and
  `--update` read it, and run `share/openxterm/install.sh`, the installer copy
  that arrived verified.
- **Removal:** `--check` changes nothing (exit 10 when an update exists).
  `--uninstall` removes only what it installed, and never configuration.

`tests/install_script.rs` runs it against fake local releases covering:
- first install, update, a no-op on the same version, and pre-release
  ordering;
- rollback, and an interrupted rename;
- truncated or misnamed checksums, archive traversal and symlinks;
- unsupported machines, a foreign binary, uninstall, and tag injection;
- pinned-key signatures.

`tools/install-smoke.sh` runs it on the real tarball in fresh Ubuntu 24.04
and Debian 13.

## Debian package

`packaging/deb/build.sh` builds `openxterm_<version>_<arch>.deb` with
plain `dpkg-deb` (no extra tooling): the release binary in `/usr/bin`,
the desktop entry in `/usr/share/applications`, license and changelog
under `/usr/share/doc/openxterm`, and a control file whose `Depends` is
derived rather than written by hand.

The binary links very little directly — `readelf -d` shows only libc, libgcc_s
and libm — because winit and glutin `dlopen` the GUI backends. Those never
appear in `DT_NEEDED`, so the binary starts fine without them and only fails
when a window is opened, which means `openxterm --version` cannot detect a
missing one. The build script therefore reads `DT_NEEDED` off the binary, adds
a documented list of the dlopened backends, resolves every soname to its
package with `dpkg-query`, and **fails rather than guess a package name**. If a
required library is not installed on the build machine, install it instead of
editing a list: a `Depends` line nobody verified ships a package that cannot
run.

Output lands in `dist/` (override with `OPENXTERM_PACKAGE_OUT_DIR`); a
`.sha256` is written next to the artifact. Install with
`sudo apt install ./openxterm_<version>_amd64.deb`.

## RPM package

`packaging/rpm/build.sh` builds `openxterm-<version>-1.x86_64.rpm` with
`rpmbuild` from the same release binary, on the same Ubuntu build host (the
`rpm` package there provides `rpmbuild`). It lays out the files as the `.deb`
does, with the licenses under `/usr/share/licenses/openxterm`.

`Requires` uses sonames and paths, not package names: `libEGL.so.1()(64bit)`
and friends for the dlopened backends, every `DT_NEEDED` entry read off the
binary, and `/usr/bin/ssh` and `/usr/bin/sftp`. Fedora and openSUSE name their
packages differently, but both resolve these, so one `.rpm` serves both.
rpmbuild's own dependency generator is off (`AutoReqProv: no`), since it
reads the same `DT_NEEDED` and is not guaranteed on a Debian host.

Install with `sudo dnf install ./openxterm-<version>-1.x86_64.rpm`.

## AppImage

`packaging/appimage/build.sh` builds `OpenXterm-<version>-x86_64.AppImage`:
the AppImage runtime with a zstd squashfs of an AppDir appended (the binary,
desktop entry, icons and licenses, and an `AppRun` that runs the binary). It
needs `mksquashfs` and `curl`.

The runtime comes from AppImage/type2-runtime's dated release
`RUNTIME_RELEASE`, checked against `RUNTIME_SHA256` before use, and cached in
`$XDG_CACHE_HOME/openxterm-build` (`OPENXTERM_BUILD_CACHE` overrides;
`OPENXTERM_APPIMAGE_RUNTIME` names a local copy). appimagetool is not used:
it is published only as a moving `continuous` build, which cannot be pinned.

No libraries are bundled. The GUI backends must match the desktop's graphics
driver, so they come from the host, exactly as for the tarball; the glibc
floor is the same 2.39. Inside an AppImage the updater reports
`InstallKind::AppImage` (the runtime sets `APPIMAGE`) and points at the
releases page rather than running `install.sh` from a read-only mount.

## Flatpak

Not built. OpenXterm's job is running host programs (`ssh`, `sftp`, shells,
RDP and VNC viewers) against host files (`~/.ssh`). Inside a Flatpak sandbox
each of those needs `flatpak-spawn --host`, which needs talk access to
`org.freedesktop.Flatpak`: in effect no sandbox, and a permission Flathub
reviews closely. See `docs/development/release-process.md`.

## Build identity

`openxterm --version` prints two lines: `OpenXterm <version>`, which
`install.sh` and the install tests compare exactly, and the commit it was
built from (`commit 1a2b3c4d5e6f`, with `(modified)` when tracked files
differed from it). `build.rs` reads that with git where there is a checkout
(including `cargo install --git`'s and the read-only container mount), else
from `.cargo_vcs_info.json` in a `cargo package` source tarball, else from a
cargo checkout's directory name, and otherwise says `commit unknown` rather
than failing the build. Help › About shows the same line.

## Icon

`assets/icons/hicolor/` is the application icon set (original artwork, MIT),
laid out as the freedesktop hicolor theme so the packages copy it as is:
`scalable/apps/openxterm.svg`, `symbolic/apps/openxterm-symbolic.svg`, and
PNGs from 16 to 512 px. The PNGs are drawn for their size rather than scaled
from the SVG, so replace the whole set together. The window icon, the Home
page and Help › About use the 256 px PNG, compiled into the binary.

