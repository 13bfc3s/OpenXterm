# Resume the controller extraction

Status: resolved

Phase: 4 · Priority: P1 · Effort: M

Resolved: `src/controllers/` - 12 modules, each with its own test file, under the four rules in `docs/architecture/controllers.md`

## Problem

The controller extraction was done once and stopped. One commit (`74d6c39`,
"Extract bounded workstation controllers") created all of `src/controllers/` —
517 lines across three files — and nothing has been extracted since.

There is no stated rule for what qualifies, and the three existing modules have
three different shapes: `file_transfer.rs` is a generic job registry,
`ssh_launch.rs` is a generation-stamped single-check controller,
`terminal_workspace.rs` is mostly free functions plus a one-field struct. All
three are re-exported through `native_window` (`:3335`, `:6447`, `:6582`), so
consumers were never re-pointed and `native_window` remains the import surface.

The seam is therefore cosmetic from the caller's side: nothing forces new logic
toward controllers and no boundary is enforced by the module system. With one
data point per shape and no documented rule, the next contributor has no basis to
decide where new logic belongs — which is why nothing moved in the commits since.

## What to do

- Write down what qualifies as a controller, in `docs/architecture/` and briefly
  in `CLAUDE.md` so agents follow it too.
- Re-point consumers at the controller modules and drop the `native_window`
  re-exports, so the boundary is real.
- Extract the next two or three subsystems against that rule.

## Done when

- A contributor can decide where new logic goes without asking.
- Tests import controllers directly rather than through `native_window`.

## Depends on

Ticket `09` — extract against a test seam, not into one.

## Comments

- 2026-08-27: Done. `docs/architecture/controllers.md` states four rules,
  derived from what the three existing modules already had in common rather
  than invented: no `egui` in the signatures, no IO, a decision worth naming,
  and a dedicated test file. The practical form is one sentence -- if it cannot
  be called from a plain `#[test]` with no display, no network and no temp
  directory, it is not a controller yet. `CLAUDE.md` carries the short version.

  The doc also says what does *not* qualify, which was the half missing before:
  drawing, process construction (adapters -- see ticket `17`), serializable
  config, and domain modules that already have a home.

  The three re-exports are gone, so the module system enforces the boundary
  instead of decorating it. Tests import `openxterm::controllers::<name>`
  directly. Three more modules extracted: `pane_layout`, `recent_sessions`,
  `command_palette`, each with `tests/<name>.rs`.

  Dropping the re-exports immediately paid for itself twice:

  - `split_direction_for_shortcut` had its mapping hand-written in two match
    arms in the shell, right next to the import of the function that does the
    same thing. Collapsed into one arm routed through the controller.
  - `session_mutation_invalidates_browser` was a one-line equality with no call
    site at all, and the shell's own `matches` closure already expressed it
    more generally. Rule 3 says that is not a controller; deleted with its
    test.

  One inconsistency the rule created and then fixed: the three original test
  files were named `<name>_controller.rs` while nothing said so. Renamed to
  `tests/<name>.rs` so the module/test pairing is a one-line mechanical check,
  and that check is in the doc.
