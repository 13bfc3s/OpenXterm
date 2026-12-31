# Troubleshooting

The messages below are the ones OpenXterm shows, with what they mean. A
terminal tab also shows `ssh`'s own output, which is usually the most
specific explanation.

## Connecting

| Message | Meaning, and what to do |
| --- | --- |
| "refusing to connect to '…': REMOTE HOST IDENTIFICATION HAS CHANGED …" | The server's key differs from the one in `known_hosts`. Find out why (reinstall? key rotation? someone in between?) before removing the old entry with `ssh-keygen -R <host>`. |
| "the server's host key could not be verified" / "Host key verification failed" | `ssh` does not know or does not accept the key. Use **Check key** (Sessions › Manage sessions…) to see its fingerprint, verify it, then **Trust key**. |
| "the server refused the login: … Permission denied (publickey…)" | Wrong user, a key the server does not accept, or an agent without the key. Check the session's username and Authentication; `ssh -v <host>` in a local terminal shows which keys were tried. |
| "Credential storage operation failed" | The desktop keyring is locked, missing or refused the request. Unlock it (GNOME Keyring / KWallet), or use a key or agent instead of a stored password. |
| "ssh-keyscan returned no keys for host:port (host down or port closed?)" | The server is unreachable from here, or not listening on that port. |
| A tab ends at once with "Session stopped (exit code 255)" | `ssh` could not connect at all; the lines above it in the tab say why. |

## Tunnels

| Message | Meaning |
| --- | --- |
| "port N on this computer is already in use by another program" | Pick another local port, or stop what holds it (`ss -ltnp \| grep :N`). |
| "the server would not listen on port N (in use there, or not allowed)" | For a remote forward: the port is taken on the server, or its `sshd` forbids remote forwarding (`AllowTcpForwarding`). |
| "Stopped the tunnel for '…': the session was removed or renamed, or has no port forwards now" | The tunnel's session is gone; start it again from its new name. |
| Tunnel shows **down** and keeps retrying | The connection keeps failing; the row shows the last reason. |

## Files

| Message | Meaning |
| --- | --- |
| Permission denied / Not found / No space left on the destination / Disk quota exceeded / Connection lost / Timed out | A transfer's failure, summarised; the row keeps it, with **↻** to retry once fixed. |
| "sftp printed more than 64 MiB; refusing the result rather than using part of it" | A listing or batch was enormous; nothing partial is shown. |
| "… changed on the server" when uploading an edit | Someone else changed the file since you opened it: compare, save yours beside it, or overwrite theirs. |

## The app itself

| Symptom | What to do |
| --- | --- |
| "Saved sessions unavailable" in the status bar | `sessions.json` could not be read (hover the message for the parse error). It is left untouched; fix or move it, then restart. |
| Window opens but fonts or rendering look wrong | Check the GPU/EGL libraries are installed (the `.deb` depends on them); `LIBGL_ALWAYS_SOFTWARE=1 openxterm` rules the driver out. |
| "no file picker is available …" | The desktop portal (`xdg-desktop-portal`) is not running: drag files onto the listing to upload; downloads go to your Downloads folder, or your home folder if there is none; the notice says which. |
| Files dragged from the file manager do nothing | On Wayland that needs the default XWayland window; see [X11 and Wayland](x11-wayland.md). |
| A program in a tab ends with "Killed" | Linux ran out of memory and stopped it. Other tabs are not affected: each terminal runs in a systemd group of its own. `systemctl --user list-units 'openxterm-tab-*'` lists them; where systemd is not running there are none, and terminals open all the same. |
| Browsing is slow on every folder | Connection sharing is off: check `XDG_RUNTIME_DIR` is set (your login session normally sets it). |

The diagnostic log is at `~/.local/state/openxterm/openxterm.log`.
