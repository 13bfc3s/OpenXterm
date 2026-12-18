# The SFTP browser has no side-by-side layout

Status: resolved

Priority: P2 · Effort: M · Found by manual validation, 2026-08-25

Resolved: CHANGELOG, "The two panes sit side by side instead of stacked"

## Problem

The remote file browser does not present local and remote side by side, so
moving files means working out which pane is which. Drag and drop between them
works, and listings are correct; the difficulty is purely that the panes are not
laid out left/right the way a file manager or a commercial workstation presents them.

Reported from a real session while validating Phases 1–3.

## Context

The pieces exist. `src/native_window.rs` carries both a `file_browser` (remote)
and a `local_browser`, and there is already a `PendingDualPaneTransfer` type
plus drag-and-drop between them — so this is a layout question, not a missing
capability.

`docs/product/mvp-scope.md` asks for an "integrated SFTP browser" and a
"contextual sidebar" holding the active SSH file browser;
`docs/product/workstation-ux-parity.md` is the spec that would settle what the
layout should actually be. Neither says explicitly that the two browsers sit
side by side.

## Why this is needs-info

Two questions a maintainer should answer before anyone moves panels around:

1. **Where does the pair live?** The remote browser currently appears as a
   contextual sidebar mode beside the terminal. A true dual pane wants
   considerably more width than a sidebar — so does it become its own tab, a
   wider pop-over, or a sidebar that expands when both browsers are open?
2. **Is the local pane always present, or opt-in?** Always-on costs width in a
   product whose stated priority is a dominant terminal canvas. Opt-in keeps the
   terminal-first hierarchy but leaves the default no better than today.

The answer is a UX-parity decision against `workstation-ux-parity.md`, and that
specification's product-owner review gates apply.

## Comments

- 2026-09-01: Done. The two questions this ticket was waiting on were answered by
  the repository owner in a real-session report, so no UX-parity adjudication was
  needed:

  1. **Where does the pair live?** Its own operating-system window. "SFTP should
     be in its own window, not bound inside of the main window." That removes the
     width objection entirely — the terminal keeps the whole main window, and the
     browser gets as much room as the user gives it.
  2. **Is the local pane always present?** Yes, and it must populate immediately:
     "show local computer files and show a loading icon for the remote side." A
     local listing is a `read_dir` and costs nothing, so there is no reason to
     make it wait for the network.

  Implemented as an *immediate* egui viewport rather than a deferred one. A
  deferred viewport's callback is `Fn + Send + Sync + 'static` and so cannot
  borrow the application state the browser reads and mutates; an immediate one is
  `FnOnce` called within the frame, so there is no second copy of the browser
  state to keep in step. Where a backend cannot provide a second native window,
  egui embeds it instead of failing, which is the same pop-over this used to be.

  The contextual remote-files sidebar beside a terminal is untouched — it is a
  different thing and still useful. Both listings now draw folder icons rather
  than a `[dir]` prefix, and the sidebar carries the `EntryKind` instead of a
  bool so a symlink reads as one too.
