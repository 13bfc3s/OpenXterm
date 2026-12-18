# Broadcast becomes a split-tab mode with per-pane exclusion

Status: resolved

Effort: M · Blocked by: 03

## Why

`broadcast_excluded` lives on `EmbeddedTerminal` (`embedded_terminal.rs:30`) —
the feature asks to exclude *panes*. And `show_broadcast_tiles` (`8719`-`8827`)
is a second renderer chosen at `17616` that ignores `maximized`,
`split_fractions`, dividers, search, and the egui focus check the split path
enforces — so the toolbar search box leaks keystrokes into every session while
it is up.

## What

- Broadcast becomes a property of a split tab, not a global mode.
- Per-pane exclude toggle in the pane footer.
- Delete `show_broadcast_tiles` and the dispatch at `17616`. "Broadcast to
  everything" becomes "make a split tab, bind the sessions, turn it on".
- One fan-out rule, in `controllers/broadcast_targets.rs` + its test. This
  resolves a live inconsistency: `send_snippet` (`6768`) ignores
  `broadcast_excluded` while the other three fan-out sites honour it.

## Watch out

`broadcast_summary` (`16655`) counts `sum(tab.panes.len())`, and the Targets menu
labels panes positionally as `"{title} · pane {n}"` (`16694`). Both need to
speak in bound panes.
