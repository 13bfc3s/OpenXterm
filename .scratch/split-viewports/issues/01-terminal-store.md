# Move terminal ownership out of panes into a store with stable ids

Status: resolved

Effort: L · Blocks: 02, 03, 04, 05, 06, 07

## Why

`TerminalTab.panes: Vec<EmbeddedTerminal>` (`native_window.rs:2909`) owns each
process by value, and `impl Drop for EmbeddedTerminal` kills the child
(`embedded_terminal.rs:445`). So `close_active_pane`'s `tab.panes.remove(active)`
(`8113`) *is* the kill. Every later ticket needs a pane to stop viewing a
terminal without ending it.

Indices will not do as handles: `move_terminal_tab` (`8144`) and
`close_terminal_tab` (`8167`) renumber tabs, and four sites already remap
pane-indexed state on every insert, remove and move. Adding pane→terminal
references to that burden invites exactly the class of bug those remaps exist to
prevent. Stable ids remove the class.

## What

- `TerminalId(u64)`, allocated monotonically, never reused.
- A store owning `TerminalEntry { terminal, kind, origin, custom_title, profile,
  seen_output }` — i.e. everything that describes the *process*, moved off the
  pane. `pane_kinds` (`2928`) and `pane_origins` (`2931`) are today per-pane
  copies of per-terminal facts; they move here.
- Panes hold `Option<TerminalId>`.
- `unbind` detaches without dropping; only an explicit close drops.

## Scope discipline

**No user-visible change.** A tab still holds its panes in the same layout, split
still spawns a shell, the strip looks identical. This ticket is the ownership
move and nothing else, so it can be reviewed as a refactor and reverted as one.

## Where it bites

Roughly a hundred sites resolve "the pane" as
`tab.panes[tab.active_pane_index()]`. The ones with their own logic, not just a
deref: status bar (`16968`), copy screen (`16787`), clear scrollback (`16250`,
`16796`), transcript (`9747`), rename seed (`17402`), Duplicate (`17410`),
snippets (`6776`), tunnel liveness (`11870`), scrollback-limit apply-all
(`13401`), the per-frame pump (`16385`), accent colours (`8565`), SFTP drop
targeting (`17664`), OSC 52 (`16081`), activity dots (`16403`).

## Done when

- `cargo test` green with no behaviour change.
- `controllers/terminal_store.rs` + `tests/terminal_store.rs` cover id
  allocation, bind/unbind, and that unbinding never drops a terminal.
- No `Vec<EmbeddedTerminal>` remains outside the store.

## Staging, added 2026-09-12

The inventory came back at 284 call sites across five sweeps, which is too
large for one reviewable change, so this ticket ships in two:

- **1a — ownership (done).** `panes: Vec<EmbeddedTerminal>` becomes
  `Vec<TerminalId>`; an app-owned `TerminalStore` holds the terminals.
  `pane_kinds` and `pane_origins` stay as they are — they are still indexed by
  pane position, which has not changed, so they keep working untouched.
- **1b — metadata.** Fold `kind` and `origin` onto `TerminalEntry` and delete
  the two parallel vectors, rehoming their ~62 consumers.

### What 1a had to get right that the compiler could not check

Removing a pane, and dropping a tab, were both *implicitly* the kill: `Vec`
dropped the `EmbeddedTerminal` and its `Drop` killed the child. Once the store
owns terminals, neither ends a process on its own.

- `close_active_pane` removes the id, then removes the store entry explicitly,
  and samples `output_generation` from the live terminal **before** doing so —
  reading it after would score the removal as zero output and corrupt the
  `seen_output` baseline.
- `close_terminal_tab` had no `.panes` grep hit at all and would have silently
  leaked every shell in the tab. It now asks `orphaned_by_close` which of the
  closing tab's terminals nothing else shows, and removes those.

A test in `native_window` covers the second one directly, because it is the
regression this refactor was most likely to introduce.

### 1b — metadata (done, 2026-09-12)

`pane_kinds` and `pane_origins` are gone. `TerminalEntry` carries `kind` and
`origin`, which is where they always belonged: both describe the process, not
the slot showing it, and both were being kept in lockstep with `panes` by hand
at every insert, remove and merge.

`active_tab_kind` went with them. It existed to clamp a pane index into
`pane_kinds` and fall back to `Terminal`; the clamp is `active_pane_index()` and
the fallback is `TerminalStore::kind`, so the function had nothing left to
decide. Its behaviour is still covered — the test moved in-file, where it can
reach the store, and still asserts that a split tab's badge follows the focused
pane and that an out-of-range `active_pane` clamps to the last.

Where a controller still wants a whole tab's origins in pane order
(`workspace_tab_layout`, `session_pane_indices`,
`remote_file_drop_target_session`), `TerminalStore::origins_for` builds that
slice. The per-frame pump reads a single origin straight from the store
instead, since building a vector every frame for one lookup would be waste.

## Done

- `cargo fmt`, `cargo clippy -D warnings`, 53 test binaries green.
- Verified in the running app: 3 shells at rest, 4 with a tab, 5 split, 4 after
  Close pane, 3 after closing the tab. No leaks, no early kills.
