---
type: object
cluster: terminal
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/terminal_history.rs
description: "Optional on-disk terminal history, one file per remote host, with retention rules"
---

# terminal-history

Optional on-disk terminal history, one file per remote host, with retention rules.

## Why this shape

Off by default and per host, because a transcript can hold secrets typed at a prompt.

## Shape

- `HistoryRetention`: `src/terminal_history.rs:22`
- `history_path_for_host`: `src/terminal_history.rs:105`

## Connected to

- **joins:** [session-profile](../sessions/session-profile.md) (host), [ui-prefs](../shell/ui-prefs.md) (enabled)
- **looks-like-but-is-not:** `controllers::session_log`: the user-started session log

## If you change this

- **Hits:** `tests/terminal_history.rs`; files under the history dir.
- **Does not hit:** Scrollback in memory: that is [term-screen](term-screen.md).

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_terminal_tabs.rs` | configures per tab |

## See

- Source: `src/terminal_history.rs`
