# Make the app shell reachable from tests

Status: resolved

Phase: 2 · Priority: P0 · Effort: L

Resolved: `tests/native_window.rs`, 239 tests exercising the shell without a display

## Problem

`struct NativeWorkstationApp` (`src/native_window.rs:6709`) is not `pub`, so no
integration test can construct it. `impl eframe::App` is at `:14864` with
`update` at `:14875`. That puts roughly 9,400 lines — 34% of the codebase — out
of reach of any test, and it is exactly the part that mutates PTY children,
spawns processes, and drains background threads: `open_session_terminal`,
`process_transfer_events`, the host-key scan thread, the updater threads.

The coverage that exists is inverted relative to the risk. There are 597 tests
and they pass, but 256 of them sit in `tests/native_window.rs` exercising pure
helpers — `tab_label_text`, `contrast_text_color`, `relative_time_label`. The
test count reads as strong shell coverage while the shell's stateful behaviour is
untested, which is worse than an obvious gap because it defeats the signal.

There is also a related shape problem: ~140 internal helpers were made `pub` so
those tests could reach them, so the module's public API is defined by test
access rather than design. `#[cfg(test)]` appears exactly once in all of `src/`
(`src/sftp.rs:932`).

## What to do

- Make the app struct constructible in a test. An in-crate `#[cfg(test)] mod
  tests` with `pub(crate)` visibility is enough and avoids widening the public
  API further.
- Cover the state transitions that have no net today: tab and pane lifecycle,
  workspace restore, transfer event handling, the host-key flow.
- Fix the invariant that restore currently corrupts: `restore_workspace`
  (`:7188-7191`) appends `panes`, `pane_kinds` and `pane_origins` but never
  `split_fractions`, so a restored 3-pane tab carries `split_fractions ==
  vec![1.0]` against a declared invariant at `:3286`. It is invisible only
  because `show_terminal` silently rebuilds the vector when lengths disagree
  (`:8503-8505`). A test that asserts the invariant should fail before this is
  fixed.

## Done when

- A test constructs the app and drives at least one full state transition.
- The restore invariant is asserted rather than laundered by the draw path.
- New shell logic has somewhere to be tested, which is the precondition for
  Phase 4.

## Comments

- 2026-08-22: Seam opened and the invariant bug fixed.

  `NativeWorkstationApp::default()` turns out to need no window and no egui
  context — it builds two channels and reads prefs — so an in-crate
  `#[cfg(test)] mod tests` can construct the real app and drive it. There is now
  a test that does exactly that: builds the app, adopts a tab backed by a real
  pty, and closes it again. That is the seam; the remaining transitions
  (workspace restore end to end, transfer event handling, the host-key flow,
  credential store and delete, broadcast, palette dispatch) still have no
  coverage and are the follow-on work.

  The restore corruption is fixed. The pane merge in `restore_workspace`
  appended `panes`, `pane_kinds` and `pane_origins` and left `split_fractions`
  behind, so a restored three-pane tab carried one fraction against three panes.
  It is now an extracted `merge_restored_panes` that rebuilds the fractions with
  the existing `equal_split_fractions`, which is also what makes it testable
  without driving the whole restore path.

  Checked rather than assumed: with the fix reverted, the new invariant test
  fails with `left: 1, right: 3`. It really does catch the original bug. Worth
  noting *why* it could not have been written before — the draw path rebuilds
  `split_fractions` whenever the lengths disagree
  (`src/native_window.rs`, `show_terminal`), so the corrupt state was laundered
  on its way to the screen and was invisible from any assertion about what the
  user saw.

  Not addressed: the ~140 helpers made `pub` on this module so integration tests
  could reach them. That is a public-surface reshaping and belongs with the
  Phase 4 extraction, not here.
