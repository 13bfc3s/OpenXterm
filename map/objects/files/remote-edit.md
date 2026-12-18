---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/native_window/app_remote_edit.rs
description: "Open a remote file in a local editor, watch saves, upload back, resolve conflicts"
---

# remote-edit

Open a remote file in a local editor, watch saves, upload back, resolve conflicts.

## Why this shape

Staged under a private temp dir and swept on start, so edits never leak into shared /tmp.

## Shape

- app methods: `src/native_window/app_remote_edit.rs:11`
- `RemoteEdit`: `src/native_window/remote_ops.rs:454`
- rules: `src/controllers/remote_edit.rs:24`

## Connected to

- **joins:** [transfer-queue](transfer-queue.md), [sftp](sftp.md)

## If you change this

- **Hits:** `tests/remote_edit.rs`, staging sweep (`controllers::staging_sweep`).
- **Does not hit:** Local files.

## Surfaces

| Surface | Role |
|---|---|
| open-edits strip | user |

## See

- Source: `src/native_window/app_remote_edit.rs`
