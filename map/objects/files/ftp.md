---
type: object
cluster: files
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/ftp.rs
description: "FTP and FTPS for the remote files pane, with certificate checks"
---

# ftp

FTP and FTPS for the remote files pane, with certificate checks.

## Why this shape

A native client so FTPS certificate problems can be shown and decided per host.

## Shape

- `FtpPlan`: `src/ftp.rs:54`
- `FtpSession`: `src/ftp.rs:298`
- `certificate_fault`: `src/ftp.rs:132`

## Connected to

- **joins:** [remote-connection](remote-connection.md)

## If you change this

- **Hits:** `tests/ftp.rs`, `tests/live_ftp.rs`, FTP password/certificate prompts in `app_remote_browser.rs`.
- **Does not hit:** SSH sessions.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_remote_browser.rs` | drives |

## See

- Source: `src/ftp.rs`
