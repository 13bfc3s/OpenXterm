# Split viewports: panes that show tabs, and broadcast built on them

Status: resolved

Written 2026-09-11 against `604b4f0` (main). Supersedes nothing; the split
behaviour described here replaces what `split_terminal_tab` does today.

## What the user asked for

Verbatim, so the intent is not lost in paraphrase:

> Currently, when you click split, the user is greeted with a prompt to split
> horizontal or vertical. Clicking split should create a new tab for the split
> and it should be oriented the way the user chose last time. An orientation
> button should appear on the split tab that looks like `[ | ]` (for vertical)
> or `[—]` (for horizontal) or `[-|-]` (for grid). Clicking that button will
> allow the user to cycle through the orientation of the split. There should
> also be (+) and (-) buttons to allow the user to add additional panes. A user
> should be able to keep adding up to 24 panes. At the bottom of each pane in a
> split, you should be able to select/change which tab to view in that pane. If
> you are in grid orientation and there are fewer panes than 4 leave the missing
> panes blank. The tab for a pane is missing an X to remove that tab from pane
> view. When split is active, a new button should appear next to the split
> button. One for add another pane, and another for new split tab. These
> behaviors should work similarly for broadcast, with the addition of being able
> to exclude panes from broadcast.

## The one decision everything else follows from

Today a pane **owns** a terminal: `TerminalTab.panes: Vec<EmbeddedTerminal>`
(`native_window.rs:2909`) holds the process by value, and
`impl Drop for EmbeddedTerminal` kills the child (`embedded_terminal.rs:445`).
Splitting spawns a shell (`native_window.rs:8062`); closing a pane kills one.

"Select which tab to view in that pane" makes a pane a **viewport**. That raises
the question of what happens when one terminal is visible in two panes at once —
and the answer cannot be "both", because a pty has exactly one size and
`render_terminal_pane` renegotiates it every frame from the pane's own rect
(`native_window.rs:8863`). Two differently-sized viewports would fight over
`TIOCSWINSZ` on every frame.

**Decision: move semantics.** A terminal is bound to at most one viewport. The
tab strip and the split tabs *partition* the set of open terminals:

> A terminal is either a tab of its own in the strip, **or** bound to one pane
> of one split tab. Never both, never neither.

Binding a terminal to a pane takes it out of the strip. The pane's `X` puts it
back. That is what "remove that tab from pane view" already implies, and it is
why the picker has something to list.

This was considered and rejected: rendering the terminal at its tab's size and
re-wrapping it to the pane's width. It reads fine for ordinary scrollback but
scrambles anything on the alternate screen — vim, tmux, htop, less paint at
absolute coordinates in a fixed grid, and those are what an SSH client is for.
`term_screen.rs:440` already exposes `alternate_screen_active()`, so a wrap-when-
primary / clip-when-alternate hybrid remains available later as an additive
feature if simultaneous viewing is ever wanted. It is not needed for anything
requested here.

**What move semantics buys.** These blockers exist only under sharing and are
gone outright: keystrokes delivered twice by the broadcast fan-out
(`8283`, `8729`, `14163`, `6768`); two independent scroll offsets and two bell
"seen" generations for one terminal (`9021`, `8914`); `TermSelection {tab, pane}`
rendering in one viewport but not the other (`2577`); `sync_osc52_authorization`
writing several answers for one terminal (`16081`); activity dots double-counting
`output_generation` (`16403`); `broadcast_summary` reporting a fiction (`16655`).
None of them needs solving.

## What must still change

Move semantics does not save us from these. Each is a real blocker found in the
code, not a guess.

1. **Terminals must outlive panes.** `close_active_pane` does
   `tab.panes.remove(active)` (`8113`) and the `Drop` impl kills the child. A
   viewport's `X` must unbind without dropping. Terminals therefore move to an
   app-owned store and panes hold a handle.
2. **Handles must be stable.** `move_terminal_tab` (`8144`) and
   `close_terminal_tab` (`8167`) renumber tabs today, and four sites already
   remap pane-indexed state. A `usize` index into `terminal_tabs` would add every
   pane reference to that burden; a stable `TerminalId` removes the class.
3. **Blank cells must be representable.** `render_terminal_pane` requires
   `&mut EmbeddedTerminal` and `tab_label()` indexes `panes[active_pane_index()]`
   unconditionally (`2957`) — it panics on an empty pane list. "Fewer than 4 panes
   in grid leaves the rest blank" needs `Option<TerminalId>` and a draw path for
   `None`.
4. **The geometry model is one-dimensional.** `split_fractions: Vec<f32>`
   (`2914`), `pane_size_for_split` (`2963`) and `pane_divider` (`2980`) all divide
   a single axis. Grid needs two.
5. **24 panes is unreachable today.** `MIN_PANE_FRACTION = 0.1` and
   `can_split_panes` (`pane_layout.rs:151`) cap a tab at 10 and
   `split_terminal_tab` raises a user-visible error past it (`8055`). Pane count
   can no longer be bounded by a minimum fraction.
6. **`PaneSplitDirection` has two variants** (`terminal_workspace.rs:27`) and is
   mirrored in the persisted `WorkspaceSplitDirection` (`workspace_state.rs:28`).
   Grid is a third, and saved workspaces need a migration.
7. **Per-pane metadata actually describes the terminal.** `pane_kinds` (`2928`)
   and `pane_origins` (`2931`) are read for the tab badge, accent colour, OSC 7
   cwd routing, SFTP drop targeting and restore. They belong on the terminal.
8. **Broadcast exclusion is on the wrong object.** `broadcast_excluded` lives on
   `EmbeddedTerminal` (`embedded_terminal.rs:30`). The feature asks to exclude
   *panes*.
9. **There is no split-tab kind.** `TabView` (`6203`) and
   `terminal_tabs: Vec<TerminalTab>` have nowhere to put a tab that owns no
   terminal.
10. **No last-used orientation exists.** `TerminalTab::new` hardcodes
    `Right` (`2939`); nothing in `ui_prefs` remembers a choice.
11. **`show_broadcast_tiles` is a second renderer** (`8719`-`8827`) selected at
    `17616`. It ignores `maximized`, `split_fractions`, dividers, search and the
    focus check that the split path enforces. It should be deleted, not extended.

## Target model

```
TerminalId(u64)                       — stable, never reused

TerminalStore                          — app-owned
  terminals: BTreeMap<TerminalId, TerminalEntry>
TerminalEntry { terminal, kind, origin, custom_title, profile, seen_output }
                                       — everything that describes the process

TabEntry (the tab strip)
  ::Terminal(TerminalId)               — a terminal shown full-bleed
  ::Split(SplitTab)                    — a layout of viewports, owns no terminal

SplitTab {
  orientation: Columns | Rows | Grid,
  panes: Vec<Pane>,                    — 1..=24
  focused: usize,
  fractions: SplitFractions,           — 1-D for Columns/Rows, 2-D for Grid
  broadcast: bool,
}
Pane { bound: Option<TerminalId>, broadcast_excluded: bool }
```

Invariant, checkable in a plain test: every `TerminalId` in the store appears
either as exactly one `TabEntry::Terminal` or in exactly one `Pane.bound`, and
never in both.

## Behaviour

**Split** (toolbar) creates a new `TabEntry::Split` in the last-used orientation
and selects it. No prompt. The orientation is remembered in `UiPrefs`.

**Orientation button** on the split tab shows `[ | ]` / `[—]` / `[-|-]` and
cycles Columns → Rows → Grid → Columns. Pane bindings survive the cycle; only
the geometry changes.

**(+) / (−)** add and remove a pane, 1..=24. `(−)` removes the last pane; if it
was bound, that terminal returns to the strip — it is never killed.

**Pane footer** carries the terminal picker: a menu listing every terminal
currently in the strip (unbound), plus "Blank". Choosing one binds it and takes
it out of the strip.

**Pane tab (top) gains an `X`** that unbinds, returning the terminal to the
strip and leaving the pane blank.

**Grid** fills row-major into `ceil(sqrt(n))` columns, blanks trailing cells, so
three panes in grid is a 2×2 with the last cell blank, as asked.

**Two new toolbar buttons** appear while a split tab is active: *add pane* and
*new split tab*.

**Broadcast** becomes a property of a split tab rather than a global mode.
Turning it on in a split tab sends typed input to every bound, non-excluded
pane of that tab. Each pane footer gets an exclude toggle. The global tiling
path (`show_broadcast_tiles`) is deleted: a broadcast is now "make a split tab,
bind the sessions you want, turn broadcast on", which is the same thing with
controls.

## Non-goals

- Simultaneous viewing of one terminal in two panes (see the rejected option).
- Nested splits. Orientation is per split tab, one level.
- Per-pane search. Search stays a property of the focused viewport.

## Sequencing

Each increment is independently shippable and independently reviewable. The
first is invisible to the user and is the one that carries the risk.

| # | Ticket | Visible? |
|---|--------|----------|
| 01 | Terminal store: ownership out of panes, stable ids, detach ≠ kill | no |
| 02 | Sticky orientation; Split becomes one click | yes |
| 03 | Split tab as a tab kind; viewports; picker; per-pane X | yes |
| 04 | Orientation cycling, grid geometry, blank cells, 24 panes | yes |
| 05 | (+) / (−) and the two toolbar buttons | yes |
| 06 | Broadcast on split tabs, per-pane exclude; delete the tiled path | yes |
| 07 | Persist and restore split tabs | yes |

Ticket 01 is the load-bearing one: the map found roughly a hundred call sites
that resolve "the pane" as `tab.panes[tab.active_pane_index()]`. It should land
on its own, with the existing behaviour unchanged and the full suite green,
before anything user-visible is built on it.

## Controllers this creates

Per `docs/architecture/controllers.md`, each needs a matching `tests/<stem>.rs`:

- `controllers/terminal_store.rs` — id allocation, bind/unbind, the
  partition invariant, what happens to a binding when a terminal exits.
- `controllers/split_layout.rs` — orientation cycling, pane add/remove bounds
  (1..=24), grid dimensions and which cells are blank, 1-D and 2-D fraction
  maths. Replaces the parts of `pane_layout.rs` that assume one axis.
- `controllers/broadcast_targets.rs` — which panes receive input, given
  bindings and exclusions; resolves the existing inconsistency where
  `send_snippet` (`6768`) ignores `broadcast_excluded` and the other three
  fan-out sites honour it.
