# ADR 0004: App State Grouped by Concern

Status: Accepted

Date: 2026-12-17

## Context

`NativeWorkstationApp` held 147 fields in one flat struct: text-edit buffers
beside thread channels, render caches beside live PTYs, three settings-window
fields beside the update checker. Every method took `&mut self` and could touch
any field, so no piece of state could be built in a test, read in isolation, or
handed to an agent without the other 146.

Ticket `18` also named an index hazard. The parallel pane vectors it described
had already been folded into `Pane`, but three transient fields still named a
tab or pane by index (`tab_rename`, the terminal selection, the forwarded mouse
press). They were remapped by hand at three sites in `app_panes.rs`, and a new
index-holding field missed at any one of them would compile and pass.

## Decision

1. **The app keeps nine core fields**: `model` (saved sessions), `terminal_tabs`,
   `terminals`, `active_tab`, `prefs`, `notices`, `host_stats_poller`,
   `repaint_ctx` and `ftp_passwords`.
2. **Everything else is in one of sixteen groups**, one struct per concern, each
   in its own `src/native_window/state_<concern>.rs` with its own `Default`.
   View-state groups: `connect`, `settings_view`, `palette`, `sftp`, `sidebar`,
   `sessions_view`, `dialogs`, `terminal_view`. Worker groups keep their
   channels beside the state those channels feed: `transfers`, `cwd`,
   `tunnels`, `host_keys`, `remote_edit`, `persistence`, `updates`. `render`
   holds what was last applied to egui.
3. **Field names drop the group's prefix**: `palette_query` became
   `palette.query` and `session_rename` became `sessions_view.rename`.
4. **The index remapping lives on `TerminalView`.** `tab_moved`, `tab_removed`
   and `pane_removed` sit beside the fields they remap and are tested without
   building the app. `active_tab` is remapped by the two app methods that
   change the strip.
5. **New state joins the group for its concern.** A concern with no group gets a
   new `state_*.rs` file. A method that touches only one group belongs on that
   group's type.

## Consequences

- An agent working on the palette reads `state_palette.rs` (20 lines) and the
  methods that use `self.palette`, not a 600-line struct.
- Disjoint groups are disjoint borrows: a method can hold `&mut self.sftp` while
  reading `self.prefs`, where whole-`self` borrows used to collide.
- Most methods are still `impl NativeWorkstationApp` and still take `&mut self`.
  Moving the ones that touch one group onto that group is the follow-up, done
  file by file, and the step that makes each group testable on its own.
- `Default` for `persistence` and `render` still reads the disk (saved
  workspace, system fonts), as the flat struct's did. Tests that build the app
  replace `persistence.terminal_workspace` after construction.
