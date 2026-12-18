# Separate domain state from view state

Status: resolved

Phase: 4 · Priority: P1 · Effort: L

## Problem

`NativeWorkstationApp` (`src/native_window.rs:6709`) is an 82-field struct that
mixes view state, domain state, IO handles and thread channels with no
separation. In one struct: `path_input: String` and `telnet_port: String` (raw
text-edit buffers) sit beside `transfer_events: Receiver<TransferEvent>`,
`hostkey_sender`, `remote_edit_staging`, `host_stats_poller`, `terminal_tabs:
Vec<TerminalTab>` (owning live PTYs), and render caches like `applied_ui_theme`.

The only domain-shaped struct, `NativeWorkstationModel` (`:1536`), has 8 fields
and holds the session store, transfer queue and two form strings. The other ~70
fields of real application state live outside it.

Consequences: there is no domain-state object to construct in a test, snapshot,
or reason about, and every method takes `&mut self` and may touch any of the 82
fields. Business logic is also written inside `&mut egui::Ui` methods and is
therefore inseparable from immediate-mode draw calls — `render_terminal_pane`
(`:8842-9676`) is 835 lines mixing selection model, word/line span, mouse
reporting modes, alternate-screen wheel translation, OSC-52 clipboard policy and
link detection with `ui.painter()` calls in the same statements.

There is also a hazard specific to changing this code: four parallel pane-indexed
vectors (`panes`, `pane_kinds`, `pane_origins`, `split_fractions`) plus four
index-holding transient fields must all be remapped by hand at every insert and
remove site. An edit that finds some of the sites produces a build that compiles
and passes every test while being silently wrong.

## Why this is marked for a human

This is a design decision about the app's state model, not a mechanical
extraction. It sets the shape every later contribution follows, and the
index-remapping hazard above means a partial mechanical attempt is worse than
none. Worth pairing with `/codebase-design` before any code moves.

## Depends on

Tickets `09` and `16`.

## Resolution

2026-12-17, decided by the owner and recorded as
[ADR 0004](../../../docs/architecture/adr/0004-app-state-grouped-by-concern.md).
The 147 fields are now 9 core fields plus 16 groups, one `state_*.rs` file per
concern, with the worker channels beside the state they feed. The parallel pane
vectors had already become `Pane`. The three index-holding fields are remapped
only by `TerminalView::{tab_moved, tab_removed, pane_removed}`, tested in
`src/native_window/tests.rs`. Open follow-up: move methods that touch one group
onto that group's type.
