---
type: object
cluster: terminal
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/term_screen.rs
description: "The terminal screen model: a grid of styled cells plus scrollback, driven by the `vte` parser"
---

# term-screen

The terminal screen model: a grid of styled cells plus scrollback, driven by the `vte` parser. Code name `TermScreen`.

## Why this shape

It is hand-written, not a library emulator, so escape-sequence compatibility is only proven by driving real programs through a real pty (`tests/terminal_apps.rs`), never by asserting on sequences we chose.

## Shape

- `TermScreen`: `src/term_screen.rs:224`
- `Cell` / `CellStyle`: `src/term_screen.rs:121`
- scrollback cap `clamp_scrollback`: `src/term_screen.rs:32`

## Connected to

- **owned-by:** [embedded-terminal](embedded-terminal.md)
- **joins:** [term-render](term-render.md) reads its cells
- **looks-like-but-is-not:** [terminal-workspace](terminal-workspace.md): that owns *which* terminals exist, not what they show

## If you change this

- **Hits:** `term_render` cell layout and inversion (`invert_cursor_cell`, `invert_selected_cells`); `tests/term_screen.rs`, `tests/terminal_apps.rs`, `tests/terminal_compat.rs`; selection in `controllers::terminal_selection`; the pane parts `src/native_window/pane_*.rs`.
- **Does not hit:** Tabs, panes, splits or the workspace file: those hold terminal ids, never screens.

## Surfaces

| Surface | Role |
|---|---|
| `src/embedded_terminal.rs` | writes (pty output) |
| `src/native_window/app_terminal_pane.rs` | reads (draws) |

## See

- Source: `src/term_screen.rs`
