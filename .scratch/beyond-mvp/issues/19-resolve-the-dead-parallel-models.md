# Resolve the dead parallel models

Status: resolved

Phase: 4 · Priority: P1 · Effort: S

Resolved: `src/terminal_ui.rs` is deleted; the parallel model is gone

## Problem

479 lines of `src/` are unreachable from the application, kept green by 117 lines
of tests that make them read as covered.

**Genuinely dead:**

- `src/terminal_ui.rs` (275 lines) — a complete parallel terminal model:
  `TerminalWorkspace`, `TerminalTab`, `TerminalPane`, `SplitAxis`, and a
  `TerminalProfile` carrying `working_directory` and `font_family`. Zero
  references from any other file in `src/`. Only consumer is
  `tests/local_terminal.rs` (85 lines). The app uses
  `native_window::TerminalTab` (`:3280`) and `ui_prefs::TerminalProfileConfig`.
- `src/gui.rs` (204 lines) — zero references from any other file in `src/`. Only
  consumer is `tests/gui.rs` (32 lines). It imports live types from
  `workstation.rs`, so it reads as wired when it is not.

**Dead functions in live files:**

- `NativeWorkstationModel::launch_local_terminal` (`src/native_window.rs:2745`)
  — zero call sites.
- `NativeWorkstationModel::connect_session` (`:2692`) — zero call sites. Do not
  confuse with `quick_connect_session` (`:1668`), which is live and called at
  `:14005`.
- `window_stays_open_after_selection` (`:1608`) — returns a hardcoded `true`,
  exercised by one test.

**Not dead — do not delete:** `src/workstation.rs` (259 lines) is live.
`TerminalEmulator::detect().plan_for(...)` is called at `src/native_window.rs:2627`
and `:7079`, `ExternalTerminalPlan::default_local_shell().spawn()` at `:2746`,
and `WorkstationLayout::default_local_terminal().summary()` at `:2910` inside
`section_detail_text`, which generates real UI text. Only its `WorkspaceTab` and
`WorkspacePane` types are unused outside the module.

## Why it matters

An agent grepping for `TerminalWorkspace` or `open_ssh_tab` lands on the
abandoned model and edits code that cannot run. A contributor reading
`src/gui.rs` concludes the app has a zenity launcher.

Note this is not simply dead weight. `terminal_ui.rs` already has the split-axis
model and the working-directory and profile fields that the deferred terminal
backlog wants, and the live `TerminalTab` does not. So the question is adopt or
delete, not just delete.

## What to do

- Decide per module: adopt as the real one, or delete with its tests.
- If `terminal_ui.rs` is adopted, that subsumes the flat-split-list and
  profile-fields items in the deferred backlog. Record that in `spec.md`.
- Delete the three dead functions.
- Trim `WorkspaceTab`/`WorkspacePane` from `workstation.rs`, keeping the rest.
- Separately, `describe_native_window_plan` (`:2752`) prints
  `SECTIONS`/`TOOLBAR_ACTIONS`/`TABS` constants the real UI never consults —
  `TABS` is `["Local Terminal"]` (`:34`) and the app has no such fixed tab, and
  the toolbar is hand-built at `:15204-15252`. Three tests assert against that
  fiction (`tests/native_window.rs:1525-1530`), so CI cannot detect the plan and
  the UI diverging, and they already have. Either delete it or make it read the
  real UI.

## Done when

- No module in `src/` is reachable only from tests.
- Every remaining test asserts something the application actually runs.
- `workstation.rs` still builds and external-terminal launching still works.

## Comments

- 2026-08-27: Done. `src/gui.rs` and `src/terminal_ui.rs` deleted with their
  tests, along with `launch_local_terminal`, `connect_session` and
  `window_stays_open_after_selection`.

  **`terminal_ui.rs`: delete, not adopt -- and the reason this ticket gave for
  adopting does not hold.** The claim was that it already has the split-axis
  model the deferred backlog wants. It does not:

  ```
  terminal_ui::TerminalTab   { panes: Vec<TerminalPane>,     split_axis: Option<SplitAxis> }
  native_window::TerminalTab { panes: Vec<EmbeddedTerminal>, split_direction: PaneSplitDirection }
  ```

  One axis per tab over a flat vector of panes -- the same topology under
  different names (`Horizontal`/`Vertical` vs `Right`/`Down`). So adopting it
  would not have fixed "splitting the other way reorients every pane"; that
  still needs a real split tree, and the backlog item stands untouched.

  Its `TerminalProfile` does carry two fields the live
  `ui_prefs::TerminalProfileConfig` lacks -- `working_directory` and
  `font_family` -- but it is not `serde`-serializable and the live one is wired
  into `prefs.json`, so adopting it would have traded persistence for two
  fields. Those two fields belong on the live config; `spec.md` records that so
  the backlog item does not read as solved.

  `WorkspaceTab`, `WorkspacePane` and `PaneKind` are now private in
  `workstation.rs`, with the accessors nothing called removed. `summary()` is
  the entire surface the application uses (`section_detail_text`), and the test
  asserts on that instead of walking the nested types.

  **`describe_native_window_plan` reads the real UI now.** Of the three
  constants it printed, `SECTIONS` is genuine -- `select_section` validates
  against it and seven UI sites render `detail_text`. `TABS` was
  `["Local Terminal"]` for an app with no fixed tab, so it and its line are
  gone. `TOOLBAR_ACTIONS` was *accurate* but unread, sitting beside a
  hand-built toolbar free to drift from it; it is now `RIBBON`, a table of
  label, hover text and action that the toolbar draws and `toolbar_actions()`
  reads. The test pins the order and checks that every ribbon entry naming a
  section names one the model will accept.
