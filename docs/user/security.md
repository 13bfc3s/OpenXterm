# Security Model

OpenXterm holds the keys to other machines, so it keeps as little as it can,
keeps that where only you can read it, and leaves the cryptography to
OpenSSH. The design notes are in
[secure storage](../security/secure-storage.md) and the
[threat model](../security/threat-model.md).

## What is stored, and where

| What | Where | Notes |
| --- | --- | --- |
| Saved sessions: names, hosts, ports, usernames, key-file paths, options, forwards | `~/.config/openxterm/sessions.json` | Owner-only file. No passwords: a password session stores a keyring *reference*. |
| Settings | `~/.config/openxterm/prefs.json` | Owner-only. |
| Tab and split layout | `~/.config/openxterm/workspace.json` | Owner-only; which sessions were open, not their contents. |
| Passwords and passphrases you choose to keep | Your desktop keyring (Secret Service: GNOME Keyring, KWallet) | Never in a file. Without a keyring, OpenXterm refuses to store one rather than fall back to plain text. |
| Trusted host keys | `~/.ssh/known_hosts` | Shared with `ssh`; OpenXterm writes to it only when you click **Trust key**. |
| Terminal history | Off by default. When turned on (Settings › Logging), per-host files under `~/.config/openxterm/history/` or a folder you choose | Owner-only. Anything echoed to a terminal, a pasted secret included, can end up here, which is why it is opt-in. |
| Local shells | Recent output and folder of persistent local shells, encrypted, in `~/.config/openxterm/recovery/`. The key is in the desktop's keyring. |
| A diagnostic log | `~/.local/state/openxterm/openxterm.log` | Values marked secret are redacted before they are written. |

`OPENXTERM_CONFIG_DIR` moves all of the config files to another folder.

## What is never stored

- Passwords typed at a prompt (unless you store one in the keyring).
- What a remote terminal shows, unless you turn history on or save a transcript.
  What a local one shows is saved encrypted; see [Output of local
  shells](#output-of-local-shells).
- Your clipboard.
- Live state: running connections, tunnels and transfers are not restored
  from a file; a session is reconnected, never resumed.

## Passwords in memory

A password is in OpenXterm's memory only while it is needed, and is overwritten
after that. So are the copies made on the way by the libraries OpenXterm uses:
every block of memory up to 64 KiB is overwritten when it is freed.

- A password field gives the toolkit that draws it the dots, never the text.
- An FTP password is held while Remote files shows its session and while a
  transfer runs. One you chose not to save in the keyring, or that could not be
  saved, is held until OpenXterm closes.
- A password you paste is also in the clipboard, where other programs can read
  it. OpenXterm does not clear it from there.

## Connections

- **OpenSSH does the SSH.** OpenXterm runs the system's `ssh` and `sftp`;
  host-key checking, ciphers and authentication are OpenSSH's.
- **Passwords reach `ssh` through `SSH_ASKPASS`**, a call back into
  OpenXterm that reads the keyring, with `SSH_ASKPASS_REQUIRE=force` so a
  password is never typed onto a terminal.
- **Shared connections** (ControlMaster) let everything for one server reuse
  one login. Their sockets live in `$XDG_RUNTIME_DIR/openxterm/<instance>`, a
  folder only you can open and that belongs to one running OpenXterm; without
  `XDG_RUNTIME_DIR`, sharing is turned off rather than placed anywhere else. A
  shared connection closes 90 seconds after its last user, and all of an
  OpenXterm's close when it quits, including when the system asks it to
  (SIGTERM at shutdown, SIGHUP at logout, SIGINT): a new login then is the
  price of nothing staying logged in. One killed outright (SIGKILL, a crash)
  cannot close its own; the next OpenXterm to start ends them before anything
  can reuse them. A second OpenXterm window never touches the first's.
- **FTP and FTPS** run inside OpenXterm, not through another program, so the
  FTP password goes from the keyring to the server and nowhere else: never
  into a command line, the environment or a log. FTPS verifies the server's
  certificate and name before the login is sent. The only exception is a
  certificate you chose to trust for one session's endpoint, matched by its
  SHA-256 and forgotten when that endpoint changes. Plain FTP is unencrypted,
  is used only when chosen, and is labelled while in use.
- **Tunnels** end when you stop them or quit, and the kernel ends them if
  OpenXterm dies.
- **Host keys**: a key that differs from the one in `known_hosts` blocks the
  connection before it is made (see [SSH sessions](ssh-sessions.md)).

## Output of local shells

Persistent local shells save their recent output and folder, so that they can be
brought back after a restart of the computer. The files are in `recovery/` in
the settings folder, readable only by you, and encrypted with a key that is in
your desktop's keyring. Without a keyring nothing is saved. Closing the terminal
or leaving the shell with `exit` deletes its file.

This protects a copy of your files: a backup, a stolen disk. It does not protect
against a program running as you while the keyring is unlocked. Turn the setting
off, and close the shells you have, if nothing should be saved at all.

## What a remote program can and cannot do

Output from a server is treated as untrusted:

- **Clipboard writes** (OSC 52) are off by default; when allowed, only the
  pane you are looking at may write, and only a small amount.
- **Pasting** several lines into a program that would run them as they
  arrive, or text with hidden control characters, shows them to you first.
- **Links** in output open only with `Ctrl+click`, and ask before following.
- Titles, listings and other output are size-limited, so a hostile stream
  cannot exhaust memory. A remote file name holding control characters is
  left out of listings and can never be built into a command.

## Files you edit

A remote file opened for editing is copied into a private folder with an
unpredictable name in your temporary directory, removed when OpenXterm quits
(an empty one left by a crash is removed at the next start). Uploading
checks the server's copy first and never overwrites someone else's change
without asking.

## Verifying a download

Releases are signed with the OpenXterm release key:

```text
019C 6BBF AC90 8D91 1961  8BE0 36B3 490B 4493 6147
ed25519, 13bfc3s, expires 2028-10-28
```

The same key is on the owner's GitHub profile (`https://github.com/13bfc3s.gpg`)
and in the repository at `packaging/signing-key.asc`. `install.sh` has it built
in and checks every release against it. To check a download by hand:

```bash
curl -fsSL https://github.com/13bfc3s.gpg | gpg --import
gpg --fingerprint 019C6BBFAC908D9119618BE036B3490B44936147   # compare with the above
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The signature covers `SHA256SUMS`, which covers the tarball, the `.deb`, the
CycloneDX SBOM (`openxterm-<version>.cdx.json`) and
`install.sh`.

A `.sha256` beside a file proves only that the download is intact: whoever
could replace the file on the release page could replace its checksum too. The
signature is what proves the release came from the project.

