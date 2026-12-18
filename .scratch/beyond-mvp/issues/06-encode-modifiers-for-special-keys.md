# Encode modifiers for special keys

Status: resolved

Phase: 1 · Priority: P0 · Effort: M

Resolved: CHANGELOG, "Modified arrows, Home/End/Page keys and function keys now send their modifiers"

## Problem

Ctrl+Arrow, Shift+Arrow, Alt+Arrow and modified F-keys all send the *unmodified*
sequence, so applications cannot distinguish them from a bare arrow press.

`src/embedded_terminal.rs:459-513` is the only key encoder in the codebase (call
sites: `src/native_window.rs:2892` in `forward_events`, and `:3273` for a
shortcut-conflict check). `modifiers` is consulted only in the two
`name().len() == 1` branches — `:461-470` for Ctrl+letter and `:472-481` for
Alt+letter. The `match key` table at `:483-511` that handles arrows, Home, End,
PageUp/Down, Delete, Insert and F1–F12 is modifier-free. A repo-wide grep for
`1;5`, `1;2`, `\x1b[Z` or `modifyOtherKeys` in `src/` returns nothing.

What this removes: tmux pane navigation and resize bindings, vim word-motion and
window-move bindings, shell word-wise cursor movement, and shift-tab completion.
The emulator also parses `CBT` (`src/term_screen.rs:1381-1387`) but can never
round-trip its own support, because Shift+Tab is never encoded as `CSI Z`.

Note DECCKM is handled correctly and should not be disturbed —
`src/embedded_terminal.rs:356-361` converts arrows to their SS3 form while
application cursor keys are active.

## What to do

- Extend `key_to_bytes` to emit the xterm parameterised form for modified
  special keys: `CSI 1 ; <mod> <final>` for arrows and Home/End, and
  `CSI <n> ; <mod> ~` for the tilde-terminated keys.
- Use the standard modifier encoding (1 + Shift 1, Alt 2, Ctrl 4).
- Emit `CSI Z` for Shift+Tab.
- Emit the modified F-key forms.
- Keep the SS3 conversion in `write_key` working — it currently rewrites the
  CSI form, so it must not corrupt a parameterised sequence.

## Done when

- Ctrl+Arrow, Shift+Arrow and Alt+Arrow each produce distinct, correct bytes.
- Shift+Tab produces `CSI Z`.
- Unmodified keys are byte-for-byte unchanged, in both DECCKM states.
- Tests cover the modifier table, since these are pure functions and cheap to
  assert.
