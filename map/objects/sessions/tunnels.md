---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/tunnels.rs
description: "Port forwards (`PortForward`) and the supervisor that runs and restarts them"
---

# tunnels

Port forwards (`PortForward`) and the supervisor that runs and restarts them.

## Why this shape

Supervision rules (restart, backoff) are a controller so they are tested without spawning.

## Shape

- `PortForward`: `src/tunnels.rs:11`
- supervisor: `src/controllers/tunnel_supervisor.rs:70`
- process: `src/native_window/tunnel_process.rs:103`

## Connected to

- **owned-by:** [session-profile](session-profile.md)
- **joins:** [ssh-command](ssh-command.md)

## If you change this

- **Hits:** `tests/tunnels.rs`, `tests/tunnel_supervisor.rs`, `tests/port_forwards.rs`, `src/native_window/app_tunnels.rs`.
- **Does not hit:** Terminal tabs.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_tools.rs` | port forwarding window |

## See

- Source: `src/tunnels.rs`
