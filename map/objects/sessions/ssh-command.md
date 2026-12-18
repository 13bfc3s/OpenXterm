---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/ssh.rs
description: "Builds the structured `ssh` argv for a session (`SshCommand`, `SshLaunchPlan`)"
---

# ssh-command

Builds the structured `ssh` argv for a session (`SshCommand`, `SshLaunchPlan`).

## Why this shape

Process construction lives in adapters so every spawn is auditable as a set; argv is structured, hosts are allowlisted, never shell strings.

## Shape

- `SshCommand`: `src/ssh.rs:5`
- `SshLaunchPlan`: `src/ssh.rs:511`
- X11 probe: `src/ssh.rs:256`
- other spawns: `src/launchers.rs:59`

## Connected to

- **joins:** [control-master](control-master.md), [session-profile](session-profile.md)
- **looks-like-but-is-not:** `src/launchers.rs`: non-ssh programs (network tools, serial, VNC, RDP)

## If you change this

- **Hits:** `tests/ssh.rs`, `tests/launchers.rs`, `tests/live_ssh.rs`; security review of argv.
- **Does not hit:** `src/native_window/`: `grep -rn 'Command::new("' src/native_window/` must stay empty.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_session_launch.rs` | calls |
| `src/native_window/app_events.rs` (`test_session_x11`) | calls; verdict in `controllers::x11_probe` |

## See

- Source: `src/ssh.rs`
