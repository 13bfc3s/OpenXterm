# OpenXterm Tarball Install

This release artifact contains a release-built `openxterm` binary, a `VERSION` marker, and the minimum project documentation needed to run it on a Linux host. Verify the adjacent `.sha256` file before extracting artifacts downloaded from CI or releases.

## Verify Before Installing

```bash
sha256sum -c openxterm-<version>-linux-x86_64.tar.gz.sha256
```

## Run Without Installing

```bash
tar -xzf openxterm-<version>-linux-x86_64.tar.gz
./openxterm/bin/openxterm --help
```

## Install

The simplest way is the bundled installer, which verifies the checksum
again, installs under `~/.local` with a desktop entry, and can update and
uninstall later:

```bash
bash openxterm/install.sh --from-dir .
```

Or by hand:

```bash
tar -xzf openxterm-<version>-linux-x86_64.tar.gz
install -Dm755 openxterm/bin/openxterm ~/.local/bin/openxterm
openxterm --version
```

For system-wide installation, install the binary into `/usr/local/bin/openxterm` with appropriate privileges.

To integrate with desktop launchers, install the bundled desktop entry:

```bash
install -Dm644 openxterm/share/applications/openxterm.desktop \
  ~/.local/share/applications/openxterm.desktop
```

## Update

If you installed with `install.sh`, run `openxterm --update`. Otherwise
download the newer tarball and `.sha256`, verify the checksum, extract it,
then replace the installed binary:

```bash
install -Dm755 openxterm/bin/openxterm ~/.local/bin/openxterm
openxterm --version
```

## Current Limitations

- This is a packaging proof of concept for the current Rust application, not a final release format.
- The executable is intentionally restricted to 64-bit x86 Linux; package creation verifies the ELF header with `readelf` and rejects other architectures.
- AppImage, Flatpak, and rpm packaging remain future targets once the application stack stabilizes; Debian packaging is available separately under `packaging/deb`.
