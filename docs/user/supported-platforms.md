# Supported Platforms

## Architecture

64-bit x86 (`x86_64` / `amd64`) Linux only. Release binaries target
`x86_64-unknown-linux-gnu`; the package builders refuse any other
architecture and verify the binary's ELF header. 32-bit and other CPU
architectures are not built.

## Windows and macOS

Not released and not supported yet. The source builds on both, and its tests
run there for every change, but nobody uses it there. What is missing is listed
in [ADR 0005](../architecture/adr/0005-windows-and-macos.md). To try it, build it
with `cargo build --release` (Rust 1.95 or newer, and on Windows the Visual
Studio C++ build tools).

## Distributions

OpenXterm is a glibc program, and a binary runs on any x86_64 distribution
whose glibc is at least as new as the one it was built against. **Release
builds are made on the oldest supported distribution so that this floor is
known**; the release check refuses an artifact that needs a newer glibc than
the documented floor (`OPENXTERM_GLIBC_FLOOR`, default 2.39).

With that floor:

| Distribution | Status |
| --- | --- |
| Ubuntu 24.04 LTS and newer | supported (`.deb` or tarball) |
| Debian 13 (trixie) and newer | supported (`.deb` or tarball) |
| Fedora 40+, openSUSE Tumbleweed | supported (`.rpm`, AppImage or tarball) |
| Arch and other glibc ≥ 2.39 distributions | AppImage or tarball |
| Ubuntu 22.04, Debian 12 and other glibc < 2.39 | not supported by release builds; build from source |
| musl distributions (Alpine) | not supported |

## Runtime dependencies

| Need | Why |
| --- | --- |
| `openssh-client` (`ssh`, `sftp`, `ssh-keyscan`) | every remote operation is OpenSSH's |
| glibc, libgcc | linked directly |
| EGL/OpenGL (`libEGL`, `libGL`) | drawing the window |
| X11 (`libX11`, `libX11-xcb`, `libXcursor`, `libXi`, `libxkbcommon-x11`) or Wayland (`libwayland-client`, `libwayland-egl`) with `libxkbcommon` | the window and keyboard; loaded when the window opens |
| A Secret Service keyring (GNOME Keyring, KWallet) | only to store passwords; everything else works without one |
| `xauth` and a local X server | only for X11 forwarding |
| `gpg` (GnuPG) | only for `install.sh`, which verifies the release signature |
| `xdg-desktop-portal` | only for the desktop's file picker; without it, Upload asks you to drag files onto the listing, and Download saves to your Downloads folder (your home folder if there is none), saying where |
| vim, nano, tmux, … | nothing: OpenXterm runs whatever you start |

The `.deb`'s `Depends` line is derived from the built binary and the
libraries it loads, resolved to package names on the build machine, plus
`openssh-client`; it is never written by hand. The `.rpm` requires the same
libraries by soname (`libEGL.so.1()(64bit)` and so on) and `/usr/bin/ssh` by
path, so one package resolves on Fedora and openSUSE alike. The AppImage
bundles only OpenXterm itself: the libraries above come from the desktop, as
they do for the tarball.
