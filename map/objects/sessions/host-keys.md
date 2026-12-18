---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/host_keys.rs
description: "known_hosts parsing and the trust decision before a connection proceeds"
---

# host-keys

known_hosts parsing and the trust decision before a connection proceeds.

## Why this shape

Connections are gated on the decision (ticket 01), so a changed key stops the launch rather than warning after.

## Shape

- `HostKeyState`: `src/host_keys.rs:23`
- `HostKeyDecision`: `src/host_keys.rs:100`
- pending checks: `src/controllers/ssh_launch.rs:54`

## Connected to

- **joins:** [ssh-command](ssh-command.md), [session-profile](session-profile.md)

## If you change this

- **Hits:** `tests/host_keys.rs`, `src/native_window/app_events.rs` (`check_session_host_key`).
- **Does not hit:** FTPS certificates: `src/ftp.rs` `certificate_fingerprint`.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_events.rs` | drives |

## See

- Source: `src/host_keys.rs`
