# Quick Start

## Install

OpenXterm runs on 64-bit x86 Linux (see
[supported platforms](supported-platforms.md)). It uses the system's OpenSSH
(`ssh`, `sftp`, `ssh-keyscan`) for everything remote, so `openssh-client`
must be installed.

**Debian or Ubuntu package.** Download the `.deb` with the release's
`SHA256SUMS` and `SHA256SUMS.asc`, check that the release key signed it, then
install it with apt, which also pulls in the libraries it needs:

```bash
curl -fsSL https://github.com/13bfc3s.gpg | gpg --import
gpg --verify SHA256SUMS.asc SHA256SUMS                # "Good signature" from 019C…6147
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install ./openxterm_<version>_amd64.deb
```

Compare the key's fingerprint with the one in
[security.md](security.md#verifying-a-download) the first time.

This installs `/usr/bin/openxterm` and a desktop entry, so OpenXterm appears
in your application menu.

**Fedora, RHEL-compatible or openSUSE package.** The same checks, then the
`.rpm`:

```bash
sudo dnf install ./openxterm-<version>-1.x86_64.rpm      # openSUSE: sudo zypper install ./openxterm-…rpm
```

**AppImage (any distribution with glibc 2.39 or newer, no install).** One
file that runs where it is. Check it the same way, then:

```bash
chmod +x OpenXterm-<version>-x86_64.AppImage
./OpenXterm-<version>-x86_64.AppImage
```

It needs FUSE to mount itself (`fusermount`, present on most desktops); without
it, run it with `--appimage-extract-and-run`. It adds nothing to your
application menu unless you use a tool such as Gear Lever or AppImageLauncher.

**Installer (any distribution with glibc 2.39 or newer, no root).** Download
the release's `install.sh`, read it (it is short and commented), and run it:

```bash
curl -fsSLO https://github.com/13bfc3s/OpenXterm/releases/latest/download/install.sh
less install.sh
bash install.sh
```

It downloads the release tarball over HTTPS, checks its checksum and the
release's signature against the OpenXterm release key built into the script,
and installs `~/.local/bin/openxterm` plus a desktop entry and icon. It refuses
a release that is not signed by that key, and a machine it cannot run on (not
x86_64, or glibc older than 2.39). It needs `gpg`, which most desktops have
(`sudo apt install gnupg` otherwise). The key's fingerprint is in
[security](security.md#verifying-a-download); compare it with the one at the
top of `install.sh` before you run it. Already downloaded the release files?
Use `bash install.sh --from-dir <folder>`.

**Tarball by hand.** Check, extract, and put the binary on your `PATH`:

```bash
sha256sum -c openxterm-<version>-linux-x86_64.tar.gz.sha256
tar -xzf openxterm-<version>-linux-x86_64.tar.gz
install -Dm755 openxterm/bin/openxterm ~/.local/bin/openxterm
```

**From source.** With a Rust toolchain:

```bash
cargo install --git https://github.com/13bfc3s/OpenXterm.git --branch main --locked --root "$HOME/.local"
```

An install made this way can update itself: `openxterm --check-update`
reports whether a newer build exists (exit code 10), and `openxterm --update`
rebuilds and installs it. Help › Check for updates does the same.

## Updating and uninstalling

| Installed with | Check | Update | Uninstall |
| --- | --- | --- | --- |
| `install.sh` | `openxterm --check-update` | `openxterm --update` | `bash ~/.local/share/openxterm/install.sh --uninstall` |
| the `.deb` | your package manager | install the newer `.deb` | `sudo apt remove openxterm` |
| the `.rpm` | your package manager | install the newer `.rpm` | `sudo dnf remove openxterm` |
| the AppImage | Help › Check for updates says where to look | download the newer AppImage and replace the file | delete the file |
| `cargo install` | `openxterm --check-update` | `openxterm --update` | `cargo uninstall openxterm --root ~/.local` |

For an `install.sh` installation, **Help › Check for updates** does it in the
window as well: it checks, shows the release found, installs it with
progress (Cancel works until files start being replaced), and offers
**Restart now**. It will not start while a file transfer is running or an
edited remote file is not uploaded, and says which. Restarting ends what
quitting would, and says so first. Both it and `openxterm --update` run the copy of the
installer that came inside the verified tarball, not a fresh download. It
verifies the new release the same way before replacing anything. The new
binary goes in with a single rename, and the old one is kept and put back if
the new one will not start. Nothing updates on its own.

Updating or uninstalling never touches your settings, saved sessions,
history or stored passwords.

## First launch

Run `openxterm` (or pick it from the application menu). The window opens on
the Home tab with a local terminal button and, once you have used some,
your recent sessions. Nothing is written until you change something;
settings live in `~/.config/openxterm/` (see [security](security.md)).

## Your first session

1. Click **Session** on the toolbar (or press `Ctrl+Shift+P` and choose
   "New session…").
2. Pick **SSH**. The keyboard is in the Host field: type the server's
   address, and fill in the username if it is not your local one.
3. Leave Authentication on *Automatic* to use your key file or SSH agent as
   `ssh` normally would, or see [SSH sessions](ssh-sessions.md) for the
   other choices.
4. **Save session** (`Ctrl+Enter`).

The session appears in the Sessions sidebar. Double-click it, or press
`Ctrl+K`, type part of its name and press `Enter`, to connect. A terminal tab
opens, and the Remote files sidebar shows the server's home folder beside it.

Already have hosts in `~/.ssh/config`? **Sessions › Manage sessions… ›
Import ~/.ssh/config** adds a session for each `Host` entry.

## Next

- Everything works from the keyboard: `Ctrl+Shift+P` opens the command
  palette, and [keyboard shortcuts](../design/keyboard-shortcuts.md) lists
  the rest.
- Settings: `Ctrl+,`.
