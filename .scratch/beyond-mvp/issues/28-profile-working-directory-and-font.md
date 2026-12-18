# Terminal profiles: working directory and font family

Status: resolved

Phase: 5 · Priority: P2 · Effort: S · Triaged from the deferred backlog, 2026-12-17

## Problem

The MVP scope gives profiles a working directory, and every other appearance
setting has a per-profile override, but `ui_prefs::TerminalProfileConfig`
holds only `name`, `shell`, `theme` and `font_size`. A profile cannot start in
a project folder or use a different font.

## What to do

- Add `working_directory: Option<String>` and `font_family: Option<String>`,
  serde-defaulted so existing preference files load.
- Spawn local shells in the directory (`~` expanded; a missing folder falls
  back to home with a notice). Apply the font through the same path as the
  global font.
- Fields in Settings > Terminal profiles; tests for loading old files and for
  the fallback.

## Done when

- A profile with a working directory opens its shell there, and one with a font
  family draws in it.

## Resolution

2026-12-17. `TerminalProfileConfig` gains `font_family` and `working_directory`
(serde-defaulted; old files load, tested).

- **Folder:** `start_directory` expands `~`. A local shell from the profile
  starts there. A folder that does not exist gives a warning, and the shell
  starts where it would have without one.
- **Font:** each family a profile names is registered as its own egui family
  (`terminal_fonts::with_profile_fonts`): that font, then the monospace chain.
  A pane draws in it only once it is registered, since egui panics on an
  unknown family, and an uninstalled font falls back to the terminal font. The
  fonts rebuild when the global family or the set of profile families changes.
- **Settings:** Settings > Terminal profiles lists and edits both.

Tests: three in `tests/ui_prefs.rs` and one in `tests/terminal_fonts.rs`. Not
exercised in a running window: the pane font path was checked by reading it, not
by eye.
