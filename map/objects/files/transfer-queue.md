---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/transfer_queue.rs
description: "Queued uploads/downloads with progress, conflicts and failures"
---

# transfer-queue

Queued uploads/downloads with progress, conflicts and failures.

## Why this shape

Destructive operations need confirmation; the queue holds conflict state until the user decides.

## Shape

- `TransferQueue`: `src/transfer_queue.rs:6`
- `TransferConflict`: `src/transfer_queue.rs:257`
- rules: `src/controllers/remote_transfer.rs:32`

## Connected to

- **joins:** [sftp](sftp.md), [ftp](ftp.md)

## If you change this

- **Hits:** `tests/transfer_queue.rs`, `tests/remote_transfer.rs`, transfer panel in `app_sftp_workspace.rs`, events in `app_events.rs`.
- **Does not hit:** Listings.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_events.rs` | `process_transfer_events` |

## See

- Source: `src/transfer_queue.rs`
