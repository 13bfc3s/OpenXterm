---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/file_browser.rs
description: "A navigable directory over a `FileSystem` (local or remote listing)"
---

# file-browser

A navigable directory over a `FileSystem` (local or remote listing).

## Why this shape

A deferred remote `FileBrowser` has no filesystem, so a blocking remote listing is unavailable, not just discouraged.

## Shape

- `FileSystem`: `src/file_browser.rs:48`
- `DirEntryInfo`: `src/file_browser.rs:24`

## Connected to

- **joins:** [remote-connection](remote-connection.md)

## If you change this

- **Hits:** `tests/file_browser.rs`, `src/native_window/app_file_browser.rs`, listing controllers.
- **Does not hit:** Transfers.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_sftp_workspace.rs` | reads |

## See

- Source: `src/file_browser.rs`
