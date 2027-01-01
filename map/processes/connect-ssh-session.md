---
type: process
status: verified
verified: 2026-12-17 @ db09260
description: "A saved session becomes a running terminal tab"
consumes: [../objects/sessions/session-profile.md, ../objects/sessions/host-keys.md, ../objects/sessions/ssh-command.md]
produces: [../objects/terminal/embedded-terminal.md]
---

# connect-ssh-session

A saved session becomes a running terminal tab.

## Input → Movement → Output

Input is a `SessionProfile`. The host key is checked, the ssh argv built, a PTY spawned. Output is a tab whose pane names the new terminal.

## Why this shape

Host-key gating before spawn: a changed key must stop the launch, not warn after login.

## Steps

1. Open the session: `src/native_window/app_session_launch.rs:12`
2. Check the host key: `src/native_window/app_events.rs:63`
3. Build the argv: `src/ssh.rs:511`
4. Spawn on a PTY: `src/embedded_terminal.rs:163`

## If you change this

- **Hits:** Every SSH tab; `tests/live_ssh.rs`.
- **Does not hit:** SFTP listing (separate flow, shares the master).

## See

- Objects: [session-profile](../objects/sessions/session-profile.md), [host-keys](../objects/sessions/host-keys.md), [ssh-command](../objects/sessions/ssh-command.md), [embedded-terminal](../objects/terminal/embedded-terminal.md)
