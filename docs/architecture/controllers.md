# Controllers

`src/controllers/` holds the application's decision logic: the code that works
out *what* should happen, extracted out of the UI shell that works out *how to
draw it*.

The shell (`src/native_window/`) is an immediate-mode `egui` module. Logic
written inside a `&mut egui::Ui` method cannot be called without a frame, so it
cannot be tested, reasoned about in isolation, or reused. A controller is the
place that logic goes instead.

## What qualifies

A module belongs in `src/controllers/` when all four hold.

1. **It decides, it does not draw.** No `egui`/`eframe` type appears anywhere in
   its signatures or its body. This is the load-bearing rule and the easiest to
   check: `grep -L egui src/controllers/*.rs` must list every file.
2. **It owns no IO.** No process spawning, no filesystem, no network, no
   threads, no channels, no clock, no environment reads. A controller is handed
   the results of IO and decides what they mean. Anything that *performs* IO is
   an adapter, not a controller — see "What does not qualify" below.
3. **The decision is not obvious from the call site.** Index arithmetic that
   must stay consistent across four parallel vectors qualifies. A one-line
   `min`/`max` at its only call site does not; leave it where it reads best.
4. **It is reachable from a dedicated test file.** `src/controllers/<name>.rs`
   is tested by `tests/<name>.rs` — same stem, no suffix — importing
   `openxterm::controllers::<name>` directly. A controller with no test file of
   its own is not finished. The pairing is deliberately mechanical so it can be
   checked without reading anything:

   ```sh
   for f in src/controllers/*.rs; do
     b=$(basename "$f" .rs); [ "$b" = mod ] && continue
     [ -f "tests/$b.rs" ] || echo "no test file: $b"
   done
   ```

Rules 1 and 2 together give the practical test: **if you cannot call it from a
plain `#[test]` with no display, no network and no temp directory, it is not a
controller yet.**

State is allowed. A controller may be a struct that remembers things across
frames (`FileTransferController`, `HostKeyCheckController`) or a set of free
functions when the decision needs no memory (`pane_layout`,
`terminal_workspace`). Both shapes are correct; pick by whether there is
anything to remember. Do not add a struct to a module of free functions just to
make it look like the others.

## What does not qualify

- **Anything drawing.** `menu_bar_ui`, `render_terminal_pane`,
  `responsive_toolbar` — these take `&mut egui::Ui` and stay in the shell. The
  data they draw is what moves: `build_menu_bar` is a controller,
  `menu_bar_ui` is not.
- **Process construction.** Argv builders and their validators are adapters, not
  controllers, and live in their own top-level modules — `src/ssh.rs`,
  `src/sftp.rs`, `src/launchers.rs`. They are grouped by *what they spawn* so
  that every spawn in the program can be audited as a set, which is a security
  property and outranks the controller split. See
  `docs/architecture/security-boundaries.md`.
- **Serializable configuration.** Types that round-trip through `prefs.json` or
  the session store belong with their format (`src/ui_prefs.rs`,
  `src/sessions.rs`, `src/workspace_state.rs`). A controller may take them as
  input.
- **Domain models with their own module.** `term_screen`, `transfer_queue`,
  `host_keys`, `file_browser` and friends are already separated and already
  tested. Do not move them under `controllers/`.

## Boundary rules

- **No re-exports through the shell.** `native_window` must not `pub use`
  anything from `controllers`. Consumers — tests included — import
  `openxterm::controllers::<name>::Thing` directly. A re-export makes the seam
  cosmetic: the module system stops enforcing it, and nothing pushes new logic
  toward the controller.
- **Controllers do not import the shell.** `use crate::native_window::...`
  inside `src/controllers/` is a circular dependency and a sign the logic was
  cut in the wrong place. Move the type it needs down, or leave the logic in the
  shell until it can be cut cleanly.
- **Controllers may import each other**, and may import the domain modules and
  the config modules. That is the intended direction: shell → controllers →
  domain.

## Current modules

| Module | Shape | Decides |
| --- | --- | --- |
| `command_palette` | free functions | palette entries, fuzzy score/filter, menu-bar contents |
| `directory_load` | stateful struct | which remote listing is current, and what the pane draws while it is in flight |
| `file_transfer` | stateful struct | transfer job registry, browser provenance and drop targeting |
| `look` | free functions + data | which of the two looks is on, the palette each built-in scheme has in the modern one, and the surfaces worked out from it |
| `oklch` | free functions | a color's lightness, strength and hue, and making it readable without changing its hue |
| `pane_layout` | free functions | pane/tab index remapping, split fractions, and the view cycle across inserts, removes and moves |
| `recent_sessions` | free functions | the recents list, its labels and relative times |
| `scheme_io` | free functions | parsing and writing terminal color schemes as text, and renaming an import that collides |
| `settings_catalog` | free functions + data | the Settings pages, the sentence introducing each group, and which setting a typed query is asking for |
| `settings_layout` | free functions | when the Settings window drops its page names, where a row's control goes, and how many scheme cards fit across |
| `ssh_launch` | stateful struct | generation-stamped host-key check arbitration |
| `terminal_workspace` | free functions + struct | workspace save/restore layout decisions |
| `theme_gallery` | free functions | which schemes a picker offers, how the filter narrows them, and what the result line says |
| `theme_palette` | free functions + data | the chrome palette of every built-in scheme, the derivation that expands a terminal scheme into one, and WCAG contrast grading |

`theme_palette` is worth knowing about before touching anything colored: it
holds the palette *values*, so `native_window` no longer does. The shell's
`visuals_from_palette` is the whole of what is left there - the mapping from ten
sRGB triples onto egui's style slots - and `chrome_palette_for` is the reverse
for the three stock themes that have no palette of their own. The schemes
themselves are in `src/color_schemes.rs`, window and terminal in one table;
adding one is a row there plus the `UiTheme` bookkeeping in `ui_prefs`, and
nothing in the shell changes.

`pane_layout` is the one to read first if you are about to change the tab strip
or the split panes. It holds the arithmetic that keeps a tab's pane-indexed
vectors and the shell's transient index fields consistent through every insert,
remove and move — the hazard that makes editing that code risky, because a
partial fix compiles and draws.

## Adding one

1. Check the four rules above. If rule 1 or 2 fails, the logic needs untangling
   from its IO or its draw calls first — that is the work, not the move.
2. Create `src/controllers/<name>.rs` and add it to `src/controllers/mod.rs`.
3. Move the code. Do not leave a `pub use` behind in `native_window`; fix the
   call sites.
4. Create `tests/<name>.rs` importing the module directly.
5. Add a row to the table above.

## Why the boundary is worth enforcing

`src/native_window.rs` has been the repo's rate limiter: 75 of the first 122
commits touched that one file, and roughly 9,400 of its lines were unreachable
by any test until the shell test seam was opened. Every controller extraction
moves logic from "changed by whoever is in the file that week" to "changed
against a test". The seam only does that if the module system enforces it, which
is why the no-re-exports rule is not cosmetic.
