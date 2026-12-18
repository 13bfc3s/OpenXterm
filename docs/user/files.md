# Files

## Remote files

When an SSH session opens, the **Remote files** sidebar shows the server's
home folder beside the terminal (turn that off in Settings › General). Its
toolbar holds Up, Home, Refresh, Upload, Download, Copy, Cut, Paste, New
folder, Rename, Delete and Open terminal here; right-clicking a file or the
empty space below the list offers the same.

- **Follow / Pinned**: Follow moves the listing when the shell changes
  folder; Pinned leaves it where you browse.
- **Double-click** a folder to open it, a file to edit it (below).
- **Keyboard**: `Ctrl+Shift+O` gives the listing the keys; arrows, `Enter`,
  `Backspace`, `F2`, `Delete`, `F5`, `Ctrl+C`/`X`/`V`. See
  [keyboard shortcuts](../design/keyboard-shortcuts.md).
- **Hover** a row for its full details: exact size, permissions and what
  they mean, modified time, link target.

## FTP and FTPS

SFTP over the session's own SSH login is the default and needs nothing set up.
For a server that only offers FTP, set **Remote files over** in the session's
settings (SSH and SFTP sessions) to **FTPS** or **FTP**:

- **Host, port and login** default to the session's host, port 21 (990 for
  implicit FTPS) and username. They never use the SSH port or the SSH
  password.
- **The password** is asked for the first time the files are opened. It can
  be remembered in the desktop keyring under the session's own FTP entry,
  and is never written to `sessions.json`.
- **Which identity is in use** is always shown under the Remote files heading,
  for example `FTPS · alice@files.example.com:21`. A session set to FTP or FTPS
  is never browsed over SFTP instead.
- **FTPS checks the server's certificate** against this computer's trusted
  authorities, and its name against the host. A certificate that fails is
  refused before anything is sent, with the reason and its SHA-256
  fingerprint. If the server's administrator confirms that fingerprint,
  **Trust this certificate** accepts exactly that certificate for that
  session's endpoint. Changing the host, port or TLS mode forgets it. A
  revoked certificate cannot be trusted.
- **Plain FTP** sends the password and every file unencrypted. It is used only
  when chosen, and the pane says so for as long as it is in use.

Upload, download, rename, new folder, delete, copy and paste work the same as
over SFTP. Following the shell's folder is SFTP's only: an FTP login is
usually another account, and the shell's folder means nothing there.

## The SFTP workspace

**Open full SFTP workspace** (or the SFTP toolbar button) opens a tab with
this machine on the left and the server on the right. Drag between them, or
use Upload selected / Download selected. `Tab` switches pane from the
keyboard.

## Transfers

Uploads and downloads show progress in the sidebar and the workspace, and
can be cancelled. Dragging files from your file manager onto the listing
uploads them. A failed transfer stays listed with the reason (Permission
denied, Not found, No space left, …), and **↻** retries it.

Nothing is overwritten without asking: when a name is taken, you choose
**Overwrite**, **Save as** a free name it suggests, or **Skip**.

## Copy, cut and paste

Copy and Cut work on the selection; Paste puts it in the folder shown.
Copies are made **on the server** (`sftp cp`), so nothing is downloaded and
re-uploaded; a folder is copied with everything in it. Cut and Paste moves.
Pasting where a name is taken creates "report copy.txt", then
"report copy 2.txt". A folder cannot be pasted inside itself. Copied paths
also go on your clipboard as text.

## Editing a remote file

Double-click a file (or **Edit** on its menu) to open a private local copy in
your editor (`$VISUAL`, then `$EDITOR`, then nano or vi) in a new tab. When
you save, the status bar says "Saved …, not uploaded yet" and the file's
**Upload edits** button is marked ●. Uploading checks the server's copy
first:

- unchanged since you opened it: your version is written over it;
- changed by someone else: **Show differences**, **Save mine beside it**
  (as `name.mine-<time>.ext`), **Overwrite theirs**, or **Cancel**;
- deleted on the server: **Upload anyway** or Cancel.

**Save mine beside it** uploads your version as `name.mine-<time>.ext` and
leaves theirs alone; the edit then follows your copy, so further saves upload
there, still checked for conflicts. **Done** removes the local copy. Local copies live in a private folder that is
removed when OpenXterm quits; quitting with an unsent save warns first.
