# SSH Sessions

OpenXterm runs the system's `ssh` for every SSH session, so `~/.ssh/config`,
your agent and your keys work as they do in a terminal.

## Saved sessions

A saved session holds a host, port, username, authentication choice and
options. Create one with **Session** on the toolbar; edit one with
`Alt+Enter` in the Sessions list or **Edit session…** on its right-click
menu. Sessions can be grouped into folders, coloured, starred, renamed in
place (`F2`) and dragged to reorder. Deleting one asks first.

Other session types sit beside SSH: SFTP-only, Telnet, rsh, raw socket,
serial console, VNC, RDP and local shell. The editor asks only for the
fields the chosen type uses.

**Import and export** (Sessions › Manage sessions…): import `Host` entries from
`~/.ssh/config`, import a MobaXterm session export (passwords are not
imported), and export or import OpenXterm's own session file. Exports never
contain passwords.

## Quick connect

`Ctrl+K` focuses the quick-connect field above the sidebar. Type part of a
session's name, host, user, folder or tag and press `Enter` to open the best
match; press `Down` to move into the list instead. It works whichever sidebar
is showing, and when the sidebar is collapsed.

## Authentication

| Choice | What happens |
| --- | --- |
| Automatic | `ssh` uses the key file if one is set, otherwise your agent and default keys. |
| SSH agent | `ssh` uses your agent. |
| Key file | `ssh -i <file>`. A passphrase is asked for by `ssh` in the terminal, or by your agent. |
| Password | The password is kept in your desktop keyring (Tools › Secure Credentials › Store in keyring) and handed to `ssh` through `SSH_ASKPASS` when it asks. It is never written to a file, and never typed into the terminal. |

**Agent forwarding** (`-A`) and **compression** (`-C`) are per-session
options, off by default. **Keepalive seconds** sets `ServerAliveInterval`.

## Jump hosts

The **Jump host** field (with optional user and port) connects through a
bastion with `ssh -J`. Everything that session does, terminal, files and
tunnels, goes through it.

## Host keys

`ssh` itself checks the server's key against `~/.ssh/known_hosts`, as it
always does. OpenXterm adds a check you can run before connecting: **Check
key** beside each session in Sessions › Manage sessions… scans the server's keys (`ssh-keyscan`) and
compares them with `known_hosts`:

- **Matches**: nothing to do.
- **Unknown**: the fingerprint is shown; verify it with the server's owner,
  then **Trust key** writes it to `known_hosts`.
- **Changed**: OpenXterm refuses to connect that session, with "REMOTE HOST
  IDENTIFICATION HAS CHANGED" and both fingerprints, until you resolve it.
  This is what a man-in-the-middle looks like, and also what a reinstalled
  server looks like; find out which before trusting the new key.

An unknown key does not block a connection, because hashed `known_hosts`
entries (the Debian and Ubuntu default) cannot be matched by the check; `ssh`
still refuses a key it cannot verify.

## Connection sharing

Everything that talks to one server (the terminal, Remote files listings,
transfers, tunnels' status) shares one authenticated connection through
OpenSSH's ControlMaster, so browsing does not pay a login per folder. The
shared connection's socket lives in a folder only you can open, it outlives
its last user by 90 seconds, and every shared connection is closed when
OpenXterm quits. See [security](security.md).

## When a session ends

A tab whose session ends stays open with "Session stopped" (and the exit code
when it is not zero): `Enter` closes the tab, `R` reconnects, `S` saves its
text to a file.
