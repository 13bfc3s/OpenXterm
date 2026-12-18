---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/remote_files.rs
description: "The remote files pane's connection, whichever protocol the session uses (`RemoteConnection`)"
---

# remote-connection

The remote files pane's connection, whichever protocol the session uses (`RemoteConnection`).

## Why this shape

One enum so the pane's code is protocol-blind.

## Shape

- `RemoteConnection`: `src/remote_files.rs:24`
- `Tick`: `src/remote_files.rs:34`

## Connected to

- **owns:** [sftp](sftp.md) or [ftp](ftp.md)
- **joins:** [file-browser](file-browser.md)

## If you change this

- **Hits:** both protocols' pane behaviour.
- **Does not hit:** Transfers already queued ([transfer-queue](transfer-queue.md)).

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_sidebars.rs` | remote files sidebar |

## See

- Source: `src/remote_files.rs`
