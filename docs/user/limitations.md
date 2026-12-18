# Known Limitations

What this release does not do, so nobody finds out the hard way.

## Platform and packaging

- 64-bit x86 Linux only. No ARM, no 32-bit, no macOS or Windows.
- Packages: a tarball and a Debian `.deb`. No AppImage, Flatpak or RPM yet.
- No APT repository: a `.deb` install is updated by installing the newer
  package. Installs made with `install.sh` or from source update themselves,
  from Help › Check for updates or `openxterm --update`.
- Release signatures are made by hand after CI publishes (the key never
  leaves the owner's machine), so for a short while after a release appears,
  `install.sh` refuses it as not yet signed.
- Released files carry checksums. Build provenance (Sigstore) is attached
  only while the repository is public; until then a download's origin rests
  on the release page it came from.

## Protocols

- SSH, SFTP, Telnet, rsh, raw sockets, serial, VNC and RDP sessions are
  supported; VNC and RDP open in an external viewer.
- A session's files go over SFTP by default, or over FTPS or FTP when the
  session is set to ([Files](files.md#ftp-and-ftps)). Over SFTP they are
  transferred with OpenSSH's `sftp`, one batch at a time per operation.
- FTP has no copy on the server: Copy and Paste over FTP make a round trip
  through a private temporary file on this computer. FTP transfers whole
  files; there is no resume. FTP does not follow the shell's folder. A link to a folder inside a copied folder makes that copy fail
  rather than being followed.

## Files

- The SFTP workspace's panes keep one selection each; multi-select (and
  Shift-extending a selection) is in the Remote files sidebar only.
- Renaming is for remote files; the local pane cannot rename.
- Editing a remote file opens it in a terminal editor (`$VISUAL` /
  `$EDITOR`); there is no built-in text editor.

## Display and input

- On Wayland, a native Wayland window cannot take files dropped from a file
  manager (a limitation of the windowing library); the default XWayland
  window can.
- Characters are drawn at the width terminal programs expect (`wcwidth`).
  Emoji with skin tones, flags and joined sequences are drawn as their parts
  when the font cannot combine them, within their columns.
- Settings and the session-management windows are separate windows; their
  placement is your window manager's.
- **Screen readers do not work yet.** OpenXterm runs and nothing crashes
  with Orca on, but Orca reads nothing from its window. On GNOME 49 with
  Orca 50 (checked 2026-10-29) Orca logged that the accessibility tree
  OpenXterm exposes does not match what it expects (`AccessibleId` of the
  wrong type, no `/org/a11y/atspi/cache`). That tree comes from the UI
  toolkit (egui 0.28 with AccessKit 0.12), which predates those AT-SPI
  changes. The fix is a toolkit upgrade, tracked in #150. Every workflow can
  be done from the keyboard alone ([keyboard shortcuts](../design/keyboard-shortcuts.md)).

## Host keys

- The pre-connect host-key check cannot read hashed `known_hosts` entries
  (the Debian/Ubuntu default), so it cannot tell "never seen" from "seen,
  stored hashed"; it blocks only a key that contradicts a readable entry.
  `ssh` itself still verifies every connection.
