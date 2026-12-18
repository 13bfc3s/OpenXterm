# Remember the split orientation and make Split one click

Status: resolved

Effort: S · Blocked by: none (independent of 01)

## Why

The Split menu asks "Split right / Split down" every time (`16527`-`16546`).
Nothing remembers the answer: `TerminalTab::new` hardcodes `Right` (`2939`) and
`ui_prefs` has no field for it.

## What

- Add the last-used orientation to `UiPrefs`, persisted.
- The toolbar Split button becomes a one-click action using it.
- `Maximize pane` and `Close pane` currently live in that same menu and have no
  other toolbar home — re-home them before the menu goes.

## Watch out

`Ctrl+Shift+D` / `Ctrl+Shift+E` are hard-bound to Right/Down (`4499`,
`terminal_workspace.rs:120`) and documented as user-facing contract in
`docs/design/keyboard-shortcuts.md:13`. Decide whether they keep their explicit
meanings (recommended) while the button uses the sticky one.
`controllers/command_palette.rs:103` and the menu bar both hard-code the two
split verbs, and `tests/command_palette.rs` asserts them.
