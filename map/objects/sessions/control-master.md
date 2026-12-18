---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/control_master.rs
description: "OpenSSH connection sharing: one authenticated master per destination, reused by terminals, SFTP and stats"
---

# control-master

OpenSSH connection sharing: one authenticated master per destination, reused by terminals, SFTP and stats.

## Why this shape

One login per host instead of one per pane; the ControlPath has a byte budget (sockets are <108 bytes), so the path is built and checked here.

## Shape

- `control_path`: `src/control_master.rs:112`
- `destination_discriminator`: `src/control_master.rs:127`
- shutdown/sweep: `src/native_window/masters.rs:17`

## Connected to

- **joins:** [ssh-command](ssh-command.md), [sftp](../files/sftp.md)

## If you change this

- **Hits:** `tests/control_master.rs`; quitting (masters stopped); `XDG_RUNTIME_DIR` length.
- **Does not hit:** FTP sessions: they never use a master.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_remote_browser.rs` | `ensure_control_master` |

## See

- Source: `src/control_master.rs`
