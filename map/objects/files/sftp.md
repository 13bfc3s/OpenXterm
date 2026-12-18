---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/sftp.rs
description: "SFTP via the OpenSSH `sftp` binary in batch mode: plans, listing, remote path algebra"
---

# sftp

SFTP via the OpenSSH `sftp` binary in batch mode: plans, listing, remote path algebra.

## Why this shape

Reusing OpenSSH keeps auth and ControlMaster identical to the terminal; listings are asynchronous by construction.

## Shape

- `SftpConnectionPlan`: `src/sftp.rs:11`
- batch runner: `src/sftp.rs:168`
- `RemotePath`: `src/sftp.rs:929`
- shell-side plans: `src/native_window/remote_ops.rs:6`

## Connected to

- **joins:** [control-master](../sessions/control-master.md), [remote-connection](remote-connection.md)
- **looks-like-but-is-not:** [ftp](ftp.md): a native Rust client, not a subprocess

## If you change this

- **Hits:** `tests/sftp.rs`, `tests/live_ssh.rs`, the remote files pane and SFTP workspace.
- **Does not hit:** Local file listing (`src/file_browser.rs` local `FileSystem`).

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_remote_browser.rs` | drives |

## See

- Source: `src/sftp.rs`
