---
type: object
cluster: terminal
universe: live
status: verified
verified: 2026-12-17 @ 1c629e5
entity: src/embedded_terminal.rs
description: "One child process on a PTY feeding one `TermScreen`; also maps egui keys to bytes"
---

# embedded-terminal

One child process on a PTY feeding one `TermScreen`; also maps egui keys to bytes.

## Why this shape

Output wakes the UI through `set_output_waker` instead of polling, so idle tabs cost nothing per frame.

## Shape

- `EmbeddedTerminal`: `src/embedded_terminal.rs:65`
- `spawn`: `src/embedded_terminal.rs:164`
- `key_to_bytes`: `src/embedded_terminal.rs:733`
- output waker: `src/embedded_terminal.rs:28`
- systemd group per terminal: `src/tab_group.rs:48`

## Connected to

- **owns:** [term-screen](term-screen.md)
- **owned-by:** [terminal-workspace](terminal-workspace.md) (by `TerminalId`)
- **joins:** [ssh-command](../sessions/ssh-command.md) supplies the argv it runs
- **looks-like-but-is-not:** `ExternalTerminalPlan` in `src/workstation.rs`: launching a separate terminal app

## If you change this

- **Hits:** Key encoding (`tests/embedded_terminal.rs`), OSC 52 authorization, `src/native_window/terminal_input.rs`, mouse reporting (`src/native_window/pane_mouse.rs`, `controllers::mouse_report`).
- **Does not hit:** The argv: built in adapters (`src/ssh.rs`, `src/launchers.rs`), never here.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_terminal_tabs.rs` | creates |
| `src/native_window/app_terminal_pane.rs` | reads/writes |

## See

- Source: `src/embedded_terminal.rs`
