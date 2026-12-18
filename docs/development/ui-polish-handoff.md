# UI Polish Handoff

Working brief for whoever picks up the post-MVP UI/UX polish. Sections 1–4 are
now **implemented**; what is left is section 5 onward, plus the findings that
were expensive to discover, kept so they do not have to be rediscovered.

**Baseline:** `main` at `bb1ef92` (§1–§4 merged in #187, §8 in #188, §9 in
#189/#190, §10 in #191). 601 tests across 40 binaries, all four gates green
(`fmt`, `clippy -D warnings`, `build --locked`, `test --locked`). §12 was done
at `e106049`, 762 tests across 45 binaries, same four gates.

**Requested order** (from the project owner): buttons, then themes and general
modernization, then the SFTP operations form **last**. Done in that order.

**Rounds two onward** — hands-on feedback from the owner: §8 (gloss, storage
path, warm themes), §9 (themes come from terminal.sexy), §10 (the SFTP items
left open in §4), §11 (workstation-shaped SFTP: pane on connect, follow the
shell, drag to copy), §12 (the settings and customization overhaul), §13 (the
files pane's layout — and the first round actually looked at), §14 (the status
bar reports this machine too).

---

## 1. Shiny buttons with subtle highlights — done

**The obstacle.** egui 0.28 draws a button's fill *inside* `Button::ui`, and
`WidgetVisuals::weak_bg_fill` is a single `Color32`. There is no hook to shade
it. Painting over the response rect afterwards covers the label.

**What was done.** `shiny_button(ui, button, gradients)` suppresses the fill
(`Button::fill(TRANSPARENT)`) and paints the surface into a shape slot reserved
*before* the button is added — `Painter::add(Shape::Noop)` then
`Painter::set(idx, …)`. That puts the gradient under the button's own outline
and label without needing a separate layer, so it works inside windows, menus
and pop-overs, not only inside panels the way `paint_surface` does.

The base color comes from `ui.style().interact(&response).weak_bg_fill` — the
fill egui itself would have used for the response's current state — so idle,
hovered and active stay as distinct as they were. `is_pointer_button_down_on()`
inverts the ramp and drops the highlight, so a held button reads as pushed in.

New helpers in `src/native_window.rs`:

- `rounded_vertical_gradient(rect, rounding, top, bottom) -> Shape` — walks the
  rounded outline and fans it from the center. `paint_vertical_gradient`'s quad
  is fine for a panel, whose corners are square, but behind a rounded button it
  spills past the outline.
- `raised_surface_shapes(rect, rounding, base, dark, strength, pressed)` — the
  base fill, the gradient, and the top hairline, as one `Vec<Shape>`.
- `BUTTON_GRADIENT_STRENGTH` (`0.11`), stronger than the panel's `0.055`.
- `shiny_selectable_button(...)` — raised only when *not* selected.

Two things worth knowing if you touch this:

- **The ramp is exact, not approximated.** The color is linear in `y` and every
  vertex carries its true value at its own height, so barycentric interpolation
  reproduces it across each triangle however coarsely the arcs are stepped.
  `GRADIENT_ARC_STEPS` can go down to 3 without banding.
- **The base fill under the mesh is load-bearing.** A `Shape::mesh` is not
  feathered, so without an anti-aliased rounded-rect underneath it, the
  gradient's curved corners alias against the panel behind them.

Applied to: the toolbar ribbon, the Home tab's two launch actions, and the
session wizard's type chooser. The chooser was converted from `SelectableLabel`
to `Button` — an idle `SelectableLabel` paints no background at all, so there is
no surface to raise, and shading only the idle state would make hover look flat
by comparison.

## 2. More themes — done

`UiTheme` went from 8 variants to 33. Added in this round: **Dracula**,
**Tokyo Night**, **One Dark**, **Solarized Light**, **Gruvbox Light**; then
**Espresso** and **Monokai** (§8); then the whole terminal.sexy collection (§9).
**Catppuccin Mocha** was added here and later dropped (§9).

The set was dark-only apart from egui's stock `Light`, which is why two of the
first six are light. Both light palettes hold `widget_active` to a *tinted* step
rather than the saturated accent: `visuals_from_palette` draws every state's
label in the palette's `text` color, and dark text on a saturated fill is
exactly where a light theme loses contrast. (It was `UiPalette::to_visuals`
until §12 moved the palettes into `controllers::theme_palette`.)

`is_dark()` is now an exhaustive match rather than `!matches!(self, Light)`, so
a new variant fails to compile until someone states which it is.

To add a *hand-written* one, touch: the enum variant, `UiTheme::ALL` (bump the
length), `label()`, `stored_name()`, `group()`, `is_dark()`, and the palette in
`palette_for` (`src/controllers/theme_palette.rs` — it was in `visuals_for` in
the shell until §12). A collection scheme needs less — see §9.
`ui_theme_defaults_to_system_and_round_trips` in `tests/ui_prefs.rs` asserts
`ALL.len() == 33`, which is deliberate — it forces the additions to be complete.
`named_ui_schemes_produce_distinct_chrome_colors` in `tests/native_window.rs`
derives its list from `ALL`, so it covers a new palette automatically and checks
that the palette's own `dark:` flag agrees with `is_dark()`.
`the_dark_palettes_span_warm_and_cool` guards against the set drifting back to
all-blue (see §8).

**The named palettes are ports, and should stay ports.** Every value in Dracula,
Tokyo Night, One Dark, Monokai, Solarized (both) and Gruvbox (both) is its
upstream published value. If one looks wrong, check upstream before "fixing"
it — recoloring a named theme makes it wrong for everyone who knows what it is
supposed to look like. `Espresso` and `OpenXterm Dark` are the exceptions and
say so in their doc comments: they are ours, not ports of anything.

**The terminal.sexy schemes are not hand-written at all** — see §9.

## 3. Gradients on the remaining surfaces — done, except windows

`paint_surface` is now called for the activity rail, the contextual sidebar, and
the collapsed quick-connect strip, as well as the toolbar and status bar.

The tab strip gets the same lit band as the toolbar, so the two read as one
piece of chrome above the terminal. Its height is only known once the tabs have
claimed their rows, so it uses the same reserved-slot trick as the buttons.

Also fixed along the way: a panel's `max_rect` is its *content* rect, inset by
egui's frame margin, so `expand(item_spacing.y)` left a ring of flat fill around
the gradient and put the lit hairline several pixels inside the panel's real top
edge — where it reads as a seam across the panel rather than a lit edge on it.
`PANEL_INNER_MARGIN` / `CENTRAL_PANEL_INNER_MARGIN` mirror egui's own
`Frame::side_top_panel` and `Frame::central_panel` margins.

**Still open: `egui::Window` frames.** Deliberately not attempted. egui draws a
window's background as one rounded rect from a single `Color32`, reserved by
`Frame::begin` *before* the content `Ui` exists, so at the time the content
closure runs there is no correct rect to shade — `ui.max_rect()` inside an
auto-sized window can be the whole screen, and painting a gradient across that
inside the window's layer is worse than no gradient. Two ways forward if someone
wants it:

- Use the *previous* frame's window rect from `ctx.memory(|m| m.area_rect(id))`.
  Correct after the first frame, one frame stale while dragging or resizing.
- A custom `Frame` with `fill: TRANSPARENT` plus manual `Frame::begin`/`end`, so
  the gradient goes into the slot the frame would have used.

## 4. SFTP operations form — done

The old form exposed internals directly: to delete one remote file you typed the
session name, typed the remote path, ticked **Confirmed destructive action**,
clicked **Plan delete**, then clicked **Execute planned operation** — with a file
browser on screen that already knew both the session and the path.

**Now**: right-click a listing row for **Download**, **Edit locally**,
**Rename…**, **Delete…** and **New folder…**; **New folder** is also a toolbar
button and a background right-click. Paths come from the row, never typed. The
same menu is on the contextual sidebar's remote-files list, since browsing from
there while working in a terminal is the common case.

The raw form is demoted to a collapsed **"Advanced: build an operation by hand"**
section rather than deleted. The plan-then-execute split under it is good
design badly surfaced — it is a real audit trail, and the only way to reach a
path that is not in the current listing.

Model additions in `src/native_window.rs`, all pure and unit-tested:

- `SftpPromptAction` (`Delete` / `Rename` / `NewFolder`) — the actions that
  cannot run straight off a click because they need an answer first. Download
  and Edit locally are deliberately absent: they need neither.
- `SftpEntryPrompt` — the question, not the plan. Carries the session, the path
  the menu was opened on, and whether it is a directory.
- `entry_prompt(...)` / `new_folder_prompt(...)` — build one from a row.
- `sftp_prompt_operation(prompt) -> Result<SftpOperationDraft, String>` — turns
  an answered prompt into the operation. Sets `confirmed: true`, because
  answering a dialog that named the exact path *is* the confirmation the plan
  builder asks for.
- `validate_remote_name`, `remote_child_path`, `remote_renamed_path`,
  `remote_base_name`.

Reused rather than rebuilt: `bind_browser_operation_session`,
`apply_browser_selection`, `conflict_free_name`, `PendingDualPaneTransfer`,
`preview_sftp_operation`, `execute_sftp_operation`. The dual-pane Download
button and the row menu now share one `download_remote_entry` method, so both
get the same overwrite/rename/skip prompt and the same real progress
percentage.

Three things worth knowing:

- **`SftpOperationDraft::recursive` means "the path is a directory."** It always
  did — every call site already set it from an `is_dir` check. Upload and
  download recurse into it; delete now uses `rmdir` instead of `rm`.
- **sftp has no recursive remove.** `FileOperationPlan::delete_directory` emits
  `rmdir`, which only works on an *empty* directory. Removing a non-empty one
  means enumerating it first — see §10.
- **A name is one path component.** `validate_remote_name` rejects `/`, `.` and
  `..`, because `RemotePath::new` resolves `..` away — a rename to `..` would
  move the entry somewhere the user never named.

Both items originally left open here are now done — see §10.

---

## 5. Deferred, each needing a decision first

- **Find next** (from the reference tab menu). Terminal search is a *line
  filter* — non-matching lines are hidden — not a match cursor, so there is no
  "next" to advance to. Real support means reworking search into match
  positions with navigation. Not a menu entry.
- **Detach a tab into its own window.** Needs a pane to move into its own
  eframe viewport. eframe 0.28 supports deferred viewports, so it is feasible,
  but it is an ownership change: which struct holds the pane, how input routes,
  how it rejoins.
- **X11 / SSH / Toolbar / Misc settings tabs.** Deliberately absent from the
  six-tab Settings rework: X11 diagnostics is already its own section, SSH
  settings are per-session in the wizard, and toolbar customization and the
  popup terminal do not exist. They would be empty tabs. Add only if the owner
  wants the full workstation shape.

---

## 8. Round two: owner feedback — done

Four items from the first hands-on look.

### "The themes don't match their name"

Reported against Catppuccin Mocha, expected to be coffee-colored and browns,
found to be gray. **The palette is correct** — Catppuccin Mocha is upstream a
blue-purple scheme (`base` is `#1e1e2e`), and "mocha" is the flavour name in
Catppuccin's own latte/frappé/macchiato/mocha series, not a description of the
color. Every value matched upstream; nothing had drifted.

The real problem was underneath the naming: **all four new dark palettes were
blue or purple**, so the picker read as one theme repeated. Gruvbox Dark was the
only warm dark scheme in the whole set. Fixed by adding two:

- **Espresso** — actual coffee browns, ours rather than a port. Its press state
  is a mid-brown, not the caramel accent, which would not hold the cream text.
- **Monokai** — the warm near-black, pairing with the terminal scheme of the
  same name already in `term_render::BUILTIN_THEMES`.

`the_dark_palettes_span_warm_and_cool` now measures red-versus-blue on each
palette's idle widget fill and fails if the set has no meaningfully warm scheme
or no meaningfully cool one. The widget fill rather than the panel fill because
it is the lightest of the greys, so its hue is where temperature actually shows.

**If the owner would rather Catppuccin Mocha itself were brown**, that is a
one-line change to its palette — but it should be renamed at the same time, or it
stops being the theme it claims to be.

### Terminal output on disk had no storage path

Enabling **Settings ▸ Terminal ▸ Save history** gave no field for where the logs
go, and no indication of where they were going: the path was hardcoded to
`<config>/history/<host>.log`.

Added `UiPrefs::output_dir` — one folder governing both kinds of on-disk output
(per-host history logs, and transcripts from **Save terminal text**). Empty keeps
each on its own default, so nothing moves for an existing install:
`UiPrefs::history_dir()` falls back to `<config>/history`, and
`transcript_dir()` to the home directory. The Settings row shows the resolved
path either way, because *not knowing where it went* was the actual complaint.

- `expand_tilde_with(path, home)` expands a leading `~/`. Only the leading form;
  `~user` is a shell convention this does not implement, and guessing at another
  account's home is worse than treating the text literally.
- `output_dir_problem_with(dir, home)` refuses a relative path rather than
  resolving it — it would land wherever the process was started from, which for a
  desktop launcher is neither predictable nor findable, and this is a setting
  whose entire purpose is knowing where the output went.
- Both take `home` as an argument so they are pure and testable; thin wrappers
  read `$HOME`.
- An unusable value is treated as unset, so a half-typed path never silently
  redirects output.
- `history_path_for_host` now takes the directory instead of resolving it.

Security posture is unchanged wherever the folder points: `open_private_append`
creates the file `0600` and its parents `0700`, so history that may contain
echoed secrets does not become world-readable by being moved.

### Tabs and saved-session blocks need gradient and gloss

Both are `egui::Frame` bodies whose fills carry meaning — a session's own or its
group's accent color, the selection highlight, and (for an inactive colored tab)
deliberate translucency so the strip shows through. Running those through
`gradient_stops` the way a button does would flatten both the hue and the alpha.

So this uses a different primitive: **`gloss_shapes` composites a neutral wash
over an existing fill instead of replacing it.** A white wash fading out over the
top half, a black wash fading in over the bottom half, plus the top hairline. No
base color needed, so the color underneath keeps saying whatever it said.

- The two halves meet at the midpoint at zero alpha rather than overlapping
  across the full height, so the middle is left exactly as it was instead of
  picking up a gray veil where the washes cross.
- `gradient_color_at` now interpolates alpha as well, premultiplied. That is what
  makes a translucent stop possible at all; for opaque stops it is the same
  result as before.
- Getting *between* a frame's fill and its label needs `gloss_slot` /
  `paint_gloss`: `Frame::begin` reserves its background slot before building the
  content `Ui` and fills it on `end`, so a slot taken as the first thing inside
  the closure lands between the two. It is the only way there — the frame's rect
  is not known until the closure returns.
- Uncolored inactive tabs and unselected uncolored session rows previously had
  **no fill at all**, so there was nothing to light. They now take the idle widget
  fill, which is what turns them into raised blocks rather than floating text.

`GLOSS_STRENGTH` (`0.085`) is a little higher than `GRADIENT_STRENGTH` because a
wash has to survive being composited over an already-colored fill rather than
replacing it.

---

## 9. Rounds three and four: themes come from terminal.sexy — done

The owner asked to stop shipping Catppuccin and to source schemes from the
[terminal.sexy](https://terminal.sexy) collection instead, using each one's
published name and crediting its author.

**Removed:** `CatppuccinMocha`.

**Added:** the whole collection — all 19 schemes — as **both** terminal color
schemes and UI themes. The credit table is in `docs/design/theme-system.md`, and
the picker shows the author beside the name.

`UiTheme` is now 33 variants, so the picker is grouped: `Stock`, `OpenXterm`,
`Ported`, `terminal.sexy collection`, then any custom schemes.
`UiTheme::group()` is exhaustive and `UiTheme::in_group()` drives the menu, so a
new variant has to be placed rather than landing wherever a fallback arm said.

`Monokai` used to be a hand-written port in both the terminal and the UI, and now
comes from the collection under the same name (credited to Cacodaimon). Same
name on disk in both places, so saved preferences keep resolving — the colors
shift slightly, which is the only user-visible regression in the swap.

### Schemes are stored, not transcribed

`src/collection_schemes.rs` holds each scheme exactly as published — name,
author, background, foreground, sixteen ANSI slots — and *both* consumers derive
from that one table. The terminal side is a direct copy
(`CollectionScheme::term_theme`), since a terminal theme is exactly those
fields. The UI side runs it through `UiPalette::from_terminal_scheme`, which
derives the ten chrome slots. Nothing is hand-picked, so a scheme cannot drift
from what its author published, and adding another is a paste rather than an
exercise in inventing a dozen greys.

Enumerate `term_render::builtin_themes()`, not `BUILTIN_THEMES` — the latter is
only the hand-written few now.

Two derivation decisions worth not re-litigating:

- **The surface ramp is lifted from the background toward the foreground**, in
  fixed steps, rather than read out of the scheme's ANSI greys. Schemes differ
  wildly in how much room they leave between background and "bright black" —
  Gotham's are `#0a0f14` and `#10151b`, six levels apart — so borrowing those
  slots gives some schemes a chrome whose window, panel and widgets are
  indistinguishable. Aiming at the *foreground* rather than plain white is what
  keeps a warm scheme's greys warm; lifting toward white washes the scheme's
  character out of the surfaces that cover most of the window.
  `collection_schemes_are_credited_and_drive_their_own_palettes` asserts the
  ramp actually separates, which is the check that would have caught this.
- **The accent is the bright ANSI slot with the most chroma**, skipping slot 15
  (bright white, a text color). Saturation alone ranks a dark muddy red above
  the vivid gold a scheme is recognised by — it picked `#8C4F4A` over `#BC9D66`
  for Trim Yer Beard, which is the wrong answer.

### Retiring a theme name safely

This is the part that could have quietly cost users their settings.
`UiPrefs::load` falls back to defaults on *any* parse error, and a derived
`Deserialize` rejects an unknown variant — so a prefs file saying
`"ui_theme":"CatppuccinMocha"` would have taken the sidebar width, the locks,
the group colors and everything else down with it.

`UiTheme` now hand-rolls `Deserialize`: it reads the name as a string and calls
`from_stored_name`, which falls back through `RETIRED_THEMES` (Catppuccin Mocha
→ Tokyo Night, the closest survivor) and then to the default. `stored_name` is
hand-written, so `ui_theme_names_on_disk_match_their_variants` checks each arm
against what serde actually serializes rather than trusting the list.

**Retire a theme by adding it to `RETIRED_THEMES`, never by just deleting the
variant.**

### Two assumptions that stopped holding at 19 schemes

- **`is_dark` is no longer restated for a collection theme.** It is read off the
  scheme's own colors (`luma(background) < luma(foreground)`), because two of the
  nineteen — Mostly Bright and Yousai — are light, and a hand-written value that
  disagreed with the palette would have been silent.
- **Imported backgrounds are allowed to collide.** The old
  `named_ui_schemes_produce_distinct_chrome_colors` asserted every named palette
  had a distinct window fill; Kasugano's background is *exactly* egui's stock
  dark window, and Sweet Love and s3r0 modified share one. That is a fact about
  the collection, not a bug, so the distinctness check is now scoped to the
  hand-written palettes and the imported ones are held to the stronger property
  of matching their source.

---

## 10. Round five: the two SFTP items left open — done

### The destructive prompt is modal now

`paint_modal_scrim(ctx, id)` puts a full-screen `Area` behind the dialog that
paints a scrim and senses `click_and_drag`, so a click that misses the dialog is
absorbed rather than landing on whatever was behind it. The dialog is raised
with `Context::move_to_top` on its own layer afterwards, rather than trusting the
two areas' relative z-order — within one `Order` that depends on interaction
history, which is not something to bet a delete confirmation on. Escape cancels.

**It blocks the pointer, not the keyboard.** A global shortcut still fires while
the dialog is up. Worth knowing; the case this exists for is the stray click.

### Recursive remote delete

The delete prompt on a directory now offers **"Also delete everything inside
it"**, off by default — `rmdir` refusing a non-empty directory is a safety net,
and the default keeps it.

`FileOperationPlan::DeleteTree { root, files, directories }` is the one plan that
is a *script* rather than a command: `rm` every file, then `rmdir` every
directory deepest-first with the root last. It is also the one plan that cannot
be built without asking the remote host what is there, so:

- `walk_remote_tree(root, list, cancelled)` (`src/sftp.rs`) enumerates the tree
  depth-first, taking the listing as a closure so it is testable without a
  network.
- `SftpTransferJob::build_delete_tree` runs it on the worker thread, next to the
  existing remote-home resolution — that is already where per-job network calls
  happen, and it keeps the walk off the UI thread.
- `build_sftp_operation` **refuses** a recursive delete outright. It is pure, so
  it cannot expand one; failing loudly beats silently downgrading to an `rmdir`
  that would fail, or to an empty plan that would quietly succeed at nothing.

Four things that are load-bearing rather than incidental:

- **Symlinks are never followed.** A link is recorded as a file and unlinked. A
  link to `/` inside the tree would otherwise enumerate the entire remote
  filesystem, and "delete this folder" would become something else entirely.
  `walking_a_tree_never_follows_a_symlink` is the test that holds this.
- **An oversized tree is refused, not truncated.** Half-deleting leaves a mess
  *and* fails at the final `rmdir`. `MAX_DELETE_TREE_ENTRIES` / `_DEPTH` bound
  it and the error says to delete in pieces.
- **The remote root is refused** outright.
- **Retrying re-walks.** `draft_from_plan` keeps only the root, not the
  enumerated paths — by retry time some are gone and the survivors may differ.

**Not done:** the confirmation cannot say *how many* entries are about to go,
because the count only exists after the walk, and the walk happens on the worker
thread after the user has already confirmed. Showing it would need the worker to
report a count back and the dialog to re-open on it — new event plumbing for a
second confirmation step. The dialog names the exact directory and says the
contents go with it, which is the honest version of what is currently knowable.

---

## 11. Round six: workstation-shaped SFTP — done

The owner asked for the SFTP pane to sit beside the terminal on connect, follow
the shell's directory unless browsed manually, and accept drag-to-copy.

### Where the shell's directory comes from

OSC 7 — `file://HOST/percent-encoded-path`, which most shells emit once per
prompt. `parse_osc7_cwd` (`src/term_screen.rs`) is deliberately narrow, because
the far end writes the string: scheme must be `file` (case-insensitive per
RFC 3986), escapes must be well-formed, and the decoded path must be UTF-8,
absolute and control-character free.

**It bounds the payload itself, and has to.** With `std`, `vte` buffers an OSC
payload into an unbounded `Vec<u8>` — its `is_full()` cap only compiles under
`no_std`. The existing OSC 52 handler's length check turns out to be
load-bearing for the same reason, not merely tidy.

`..` is neither refused nor resolved: it is a legal absolute path, and both
callers already normalize it (`RemotePath` remote-side, `Path` local-side).
Doing it in a third place would only risk the three disagreeing.

### The local-versus-remote trap

The same pane type can be a local shell, an SSH session, or an sftp client, and
a browser that silently jumps to a path on the wrong machine looks exactly like
one that worked. `cwd_follow_target` is asymmetric on purpose:

- A **session** pane runs `ssh`, so its paths are on the far end. The reported
  authority is **ignored** — a remote host's own `hostname` is routinely not the
  name you connected to, so comparing them would refuse the common case. What is
  checked is that the browser on screen is bound to the same session, and
  `go_to` verifies by listing, so a wrong path leaves it where it was.
- A **local** pane may have had `ssh` typed into it by hand, after which it
  reports someone else's paths. Verified by **existence** instead: not a
  directory here, no move. Cheaper and more honest than trusting a hostname the
  shell chose.

Panes are matched on their *own* origin, not the active tab's, so a background
session cannot move a browser bound to the one on screen.

### Following without instrumenting every button

The follower records where it put the browser; anywhere else means the user
moved it. One field instead of a latch threaded through every
`go_up`/`enter`/`go_to`. The recorded path is read back *off the browser*, so a
path it refused to open cannot latch following off. The sidebar shows whether it
is following and offers the way back — a pane that silently stopped tracking is
indistinguishable from one that never did.

`SFTP_FOLLOW_INTERVAL` (400 ms) throttles it. Every follow is a listing and
every listing spawns an `sftp` process; a shell alternating between two
directories would otherwise have this spawning one per frame.

### Connecting without freezing the window

**This is the constraint that shaped the feature.** `live_sftp_browser_plan`
resolves the remote home over the network, and *every* `FileBrowser` listing is
synchronous. Binding a browser automatically on connect would turn a freeze the
user asked for into one they did not.

So the pane is **shown** on connect, not connected — and connects itself at the
first OSC 7 report, when the directory is already known.
`sftp_browser_plan_at` builds the plan around that path and skips the home
lookup, so only the listing costs a round trip: the same one the "Connect remote
files" button always paid.

**Still synchronous, and still on the UI thread.** Every remote listing blocks
the frame. That predates this work, but following makes it happen more often and
unprompted. The fix is to move `FileSystem::list_dir` behind the same
worker-thread-plus-event pattern the transfer queue and host-key checks already
use; it touches `FileBrowser`, the `FileSystem` trait and every call site, which
is why it is not in this change.

### Drag to copy

`file_drop_action` states the rule once: crossing between panes copies, landing
back where you started does not. Both directions route through
`upload_local_entry` / `download_remote_entry` — the same functions the Upload
and Download buttons use — so a drop gets the same overwrite/rename/skip prompt
instead of quietly clobbering. Upload was extracted from its button body to make
that sharing possible.

Each row is painted by a selectable label and sensed by the drag source
registered over the same rect. **The order is load-bearing**, and the rule is
worth knowing before touching any of the draggable rows in this codebase:
egui's `hit_test_on_close` resolves overlapping widgets with `.last()`, so the
*most recently registered* sensing widget wins both the click and the drag. The
label therefore stops receiving clicks, and the drag source becomes the only
response worth reading. Register them the other way round and the clicks go to
the label while the drag never starts.

---

## 12. Round seven: the settings and customization overhaul — done

The owner asked for the settings and customizations to be "more modern and
friendly with additional context and information", and for the themes and color
customizations along with them.

Four new controllers with 57 tests of their own, plus five in the shell and
prefs suites; 762 tests total, all four gates green. `native_window.rs` went
16,723 → 17,415 lines: the palette values and the page definitions left it, and
the gallery, the search box, the contrast readouts and the import/export panel
are new *drawing* code, which is where drawing belongs. Every decision in all of
it is outside that file and tested.

### The pickers are galleries now

Both scheme pickers were combo boxes listing names: thirty-three chrome schemes
in one, thirty-eight terminal schemes in the other. §7 already flagged that "a
filter box may still be wanted"; the real problem was worse than length. A name
is not a preview, so choosing meant selecting a scheme, looking at the window,
and going back — thirty-three times if you were unlucky.

Each scheme is now a **card that previews itself in its own colors**: a chrome
card as a miniature window (panel band, widget pill, accent dot, `Aa` in the
text color), a terminal card as its background carrying all sixteen ANSI slots
and a `user@host:~$` line in its foreground. Above them: a filter box matching
name, author *and* section, and an **All / Dark / Light** filter — which is the
one question a name never answers, and the most common way anyone narrows a set
this size.

Two things about the card that are load-bearing:

- **It is painted, not composed.** Every pixel has to be one of the scheme's own
  colors, and a `Frame` of `Label`s inherits the running theme's text color —
  the one thing a preview must not do.
- **The name is drawn in the *running* theme's color**, not the card's. It is a
  label in this window, and a scheme whose foreground happens to match the
  gallery background must still be selectable by name.

`controllers::theme_gallery` decides the contents, the filter and the summary
line. The summary matters more than it looks: a gallery that silently shows
nothing is indistinguishable from one that failed, so the empty case names the
filter and says how to clear it.

### The palettes left the shell

`UiPalette` and every hand-written palette lived in `visuals_for`, as
`Color32` literals inside a 200-line match. That is data, and the gallery needed
it without a frame, so it moved to `controllers::theme_palette` as
`ChromePalette` — ten `[u8; 3]` triples plus a `dark` flag, field names matching
`CustomUiThemeConfig` so deriving a scheme and saving it is a field-for-field
copy.

What is left in the shell is the part that is genuinely about egui:
`visuals_from_palette` (ten triples onto egui's style slots) and
`palette_from_visuals` (the reverse, needed only for the three stock choices,
which have no palette because they *are* the toolkit's). `visuals_for` is now
eighteen lines.

Two consequences worth knowing:

- **Adding a hand-written scheme no longer touches drawing code.** It is a
  `ChromePalette` literal in the controller plus the `UiTheme` bookkeeping in
  `ui_prefs`.
- **`CollectionScheme::rgb_colors` exists because rule 1 is absolute.** A
  controller may not name an `egui` type anywhere, and `CollectionScheme` stores
  `Color32`. The accessor is how the derivation reads published values without
  a second copy of them.

The move is behaviour-preserving by construction: all 227 pre-existing
`tests/native_window.rs` tests passed unchanged, including
`named_ui_schemes_produce_distinct_chrome_colors`,
`the_dark_palettes_span_warm_and_cool` and the Nord value assertions.

### Contrast is measured now, and it found something

Every gallery and both editors show a WCAG readout: text against window, panels
and widgets for a chrome scheme; text-on-background plus the ANSI slots under
3:1 for a terminal scheme. Below AA it is amber, and the hover says what the
grade means in plain words.

**It immediately found that `Mostly Bright` is 4.46:1 on the window and 3.79:1
on widgets** — misses AA by a hair. Deliberately *not* fixed: it is an imported
scheme and §9's rule is that imports stay faithful to what their author
published. `no_built_in_palette_is_illegible` holds the floor at "not `Fail`"
rather than at AA for exactly that reason, and the readout is how a user finds
out. `Solarized Light` (3.78:1 on widgets) is the same case.

Note the two luminance functions are **not** interchangeable and now say so:
`perceived_luma` is Rec. 601 on gamma-encoded values and is right for
light-or-dark and for picking label text; `relative_luminance` is WCAG's
linearized one, and a contrast ratio is only defined against that. Using luma
for a ratio reports mid-tone pairs as far more contrasty than they are.

### Three ways to customize short of building a scheme

- **`UiPrefs::ui_accent`** replaces the selected scheme's highlight and nothing
  else. Applied by `with_accent_override` *after* the visuals are built, so it
  reaches the three stock themes too. The pressed-widget fill moves with it —
  an accent that changed the selection and the links but not the button you just
  pressed reads as a bug rather than a setting. The applied-theme cache key
  gained the accent, or the override would not take effect until the theme
  changed.
- **Derive a chrome scheme from any terminal scheme.** The derivation that
  builds the nineteen imports' chrome was only ever reachable *by* those
  nineteen. It works on anything, so it is offered on the selected terminal
  scheme (and on the scheme currently on screen) as a starting point loaded into
  the editor rather than saved — named after its source and made unique, so a
  second derivation does not silently replace the first.
- **Import and export**, which `docs/design/theme-system.md` has listed as a
  later theme feature since the MVP scope was written. Three formats in
  (terminal.sexy JSON, Windows Terminal JSON, Xresources), terminal.sexy JSON
  out, so the two are inverses — checked against all nineteen bundled schemes.

  A text area rather than a file dialog, and not for want of trying: there is no
  file picker in this application at all. It is also the right shape — a scheme
  is almost always pasted from a web page or a dotfile, and one buffer serving
  both directions means the box that just showed you a scheme is the box you
  paste the next one into.

  The trap here is names. A custom scheme is resolved *by name* in both pickers
  and in terminal profiles, so an import called `Solarized Dark` would make the
  built-in unreachable. `unique_name` is checked against the built-ins as well as
  the customs, and renames rather than overwriting.

### Settings can be searched

Six pages fixed "the clipboard controls are midway down a twelve-row Terminal
list" — the complaint that produced the page split in the first place. They did
not fix having to guess *which* page, which is the same failure one level up.

`controllers::settings_catalog` is now the whole structure of the Settings
window as data: the pages (moved out of the shell — only the glyph is a drawing
decision), a sentence of context for each of the eighteen groups, and thirty-one
settings with their descriptions, the words people actually use for them, and
the gesture that does the same thing. So `right-click` finds Mouse paste,
`ctrl+shift+b` finds the sidebar toggle, `prefs.json` finds the file locations,
and `osc52` finds the remote-clipboard policy. Clicking a result switches page
and outlines the group, labelled "◀ from search" so the highlight reads as an
answer rather than as a selection the user made.

Ranking is by *where* the term hit, because that predicts intent: someone typing
`bell` wants the setting called Bell, not the three whose descriptions mention
it. Every term must hit, so a second word narrows (`paste mouse` is one setting,
not seven), and ties fall back to the tab row's order then the label so the list
cannot shuffle between two keystrokes that scored the same.

Two tests hold the tables together rather than trusting care: every setting's
group must exist in `GROUPS` for the same page, and every group must have at
least one setting under it. A third — `every_setting_is_reachable_by_typing_its_label`
— exists because a setting the search cannot find is worse than one with no
keywords, given that the box promises it is there.

**One gotcha found writing that test:** `std::ptr::eq` is not an identity test
for entries of a `const` slice. A `const` holding a reference is inlined at each
use, so the library crate and the test crate need not see one promoted static.
Compare by value.

### What §12 has not had looked at

Everything, in the sense §7 means — no session on this work has run with a
display either. Specifically worth checking:

- **The card size** (`THEME_CARD_SIZE`, 166×84). Whether four fit across the
  Settings pop-over at the default scale, whether `Pretty and Pastel` and
  `terminal.sexy collection` fit their lines, and whether the whole gallery
  needs its 250px scroll height changed.
- **The terminal card's sixteen swatches** at 8px. Whether two rows of eight
  read as a palette or as noise, and whether `Gotham` (a near-black background,
  §7's stress case) shows its slots at all.
- **The chrome card's miniature.** Whether the panel band / widget pill / accent
  dot / `Aa` arrangement reads as a window, and whether `High Contrast`
  (black on black with a white outline) previews as anything.
- **The contrast readout's width.** Three readings plus separators on one
  `horizontal_wrapped` line; it may want a grid at narrow widths.
- **The search results block.** Whether six results plus the tab row plus the
  page fits without scrolling, and whether the clickable `ui.vertical` rows
  actually feel clickable — they are `interact`ed as a whole, which is not a
  pattern used elsewhere in this codebase.
- **The "◀ from search" outline.** Whether a 1.5px accent stroke on a
  `Frame::group` is visible enough to guide the eye, and whether it should clear
  itself after a moment rather than on the next page change.
- **The import/export panel.** Whether the collapsed triangle is discoverable,
  and whether a six-row code editor is enough for a sixteen-color JSON scheme
  without scrolling.
- **`Start from '<scheme>'`** on both editors. The button names the *selected*
  scheme, so its width changes with the selection — check the row does not
  reflow awkwardly between `Dawn` and `Trim Yer Beard`.

---

## 13. Round eight: the files pane's layout — done, and looked at

The owner asked, of the SFTP pane inside an SSH session: "Make the window fill
the pane minus some room at the bottom for the slider, and below the slider,
put any buttons for that pane."

### How to actually look at this application

**Do this first, before any UI change.** Every round up to this one was written
blind, and §7 exists because of it. It turns out an agent container can run the
real GUI and screenshot it, and the whole recipe is short:

```sh
# 1. The GUI libraries are dlopened, so the toolchain does not bring them.
sudo apt-get install -y --no-install-recommends \
  libegl1 libgl1 libx11-6 libx11-xcb1 libwayland-client0 libwayland-egl1 \
  libxkbcommon0 libxkbcommon-x11-0 libgl1-mesa-dri libglx-mesa0
sudo apt-get install -y --no-install-recommends imagemagick x11-utils xdotool

# 2. A display, and software rendering: there is no GPU.
Xvfb :99 -screen 0 1400x900x24 &
DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1 ./target/debug/openxterm &

# 3. Find the window, drive it, look at it.
DISPLAY=:99 xwininfo -root -children | grep OpenXterm
DISPLAY=:99 xdotool mousemove 497 34 click 1
DISPLAY=:99 import -window 0x200003 shot.png
```

Four things learned doing it:

- **`libxkbcommon-x11-0` was needed and was not in the package list** — now
  fixed. Without it the process *panics on launch* —
  `xkbcommon_dl::x11::xkbcommon_x11_handle`, "Library libxkbcommon-x11.so could
  not be loaded." It was missing from `DLOPENED_SONAMES` in
  `packaging/deb/build.sh` and from the library install steps in `ci.yml` and
  `release-artifacts.yml`, so a `.deb` on a machine with `libxkbcommon0` and
  not this one crashed at startup. All three had to change together, because
  the derivation resolves each soname through `dpkg` and fails rather than
  guess. Worth noting how it was found: **this is the first time anything has
  executed the deb's declared dependency set rather than deriving it.** If you
  add a `dlopen`ed library, run the binary against that set.
- **A real SSH target is one command.** `openssh-server`, `sshd -p 2222`, a
  key in `authorized_keys`, and `localhost:2222` is a genuine remote for the
  session/SFTP paths. This is what finally exercised OSC 7 following and the
  remote listing against a real server rather than synthetic bytes.
- **`xdotool windowactivate` fails under bare Xvfb** (no window manager, so no
  `_NET_ACTIVE_WINDOW`). `mousemove`+`click` works; `type` needs the pointer to
  have focused the window first.
- **Seed sessions through the store, not the wizard.** A `SessionProfile` in
  `sessions.json` is far more reliable than clicking a wizard blind. `kind` is
  `snake_case` on disk (`"ssh"`, not `"Ssh"`) — and the status bar says so
  precisely when you get it wrong, which is the notices system earning its
  keep.

### The layout

The pane put its heading, its listing and its "Open full SFTP workspace" button
in one column inside the sidebar's `ScrollArea::both()`. §11's own
`show_sftp_workspace` comment already said why that is wrong — a listing that
fills the height it is given needs a bounded region — and the sidebar had all
three consequences: the listing was only as tall as its rows, so a short
directory left dead space and a long one pushed the button below every file;
the single horizontal bar belonged to the whole mode, so reading a long filename
sideways dragged the heading, the path and the Follow checkbox with it; and the
header scrolled away vertically.

`files_pane_layout` now gives both files panes a header in ordinary flow, a
footer panel holding the pane's actions, and a listing between them that fills
what is left and owns its own `ScrollArea::both()`.

**Only the footer is a panel, and this is the part that cost the time.** A
`TopBottomPanel` is *not* sized to its content on the frame it first appears.
`show_inside_dyn` starts from `interact_size.y` (18pt) plus frame margins, calls
`set_clip_rect(panel_rect)` so anything taller is hidden rather than
overflowing, and only *then* does `PanelState { rect }.store(...)` record the
real content height for the next frame to read. So it self-corrects after one
frame — and a panel holding this header would draw clipped to a single row on
first show, and again every time the conditional `Follow` button changed the
header's height. Ordinary flow cannot be clipped and is never a frame stale.
Use a panel for a region whose content height is *constant*; use flow for one
that varies.

### A listing bug that only a real host would show

Every remote directory was listing two extra rows, both named after the
directory's own parent — one re-entered the directory, the other acted as a
stray Up. `list_batch` runs `ls -la <path>`, and **given an argument OpenSSH's
sftp qualifies every name it prints**: `/root/.aws`, not `.aws`. So the
parser's `.`/`..` filter never matched, and `remote_child` concatenated the
qualified name onto the directory, giving every entry a doubled prefix
(`/root/root/.aws`).

The doubling was latent rather than live: every UI consumer recomputes its path
as `browser.path().join(&entry.name)` from the display name, and
`remote_entry_to_dir_entry` drops `RemoteEntry::path` entirely. A trap for the
next consumer, not a misaimed delete.

**Why it survived:** `listing_skips_dot_and_dot_dot_entries` was already testing
the filter — with the bare form, which is the one shape production never
produces. Every listing test in the suite fed bare names. The new test uses
output captured from OpenSSH 9.6 against a real host. **If you write a parser
for another command's output, capture the real output first.**

### What §12 looks like on a real display

Checked while the harness was up, since §12 listed all of this as unseen:

- **The theme gallery works.** Cards read as miniature windows — panel band,
  widget pill, accent dot, `Aa` in the text color — and are legible at 166×84.
  **Three fit across, not four**; §12 guessed four. Sections, filter box,
  tone filter and the "33 schemes" line all land.
- **`High Contrast` previews fine** (black card, yellow accent, white `Aa`),
  which §12 specifically doubted.
- **The contrast readout is doing its job, and it found something.** The stock
  `System default` scheme reports `Window: 5.1:1 (AA) | Panels: 5.1:1 (AA) |
  Widgets: 3.3:1 (large text only)` — egui's own dark palette is below AA on
  widget fills. Worth deciding whether the *default* scheme should be one that
  fails its own readout.
- **Fixed one defect of §12's own making:** the Resize locks group printed its
  explanation twice, once as the new catalog blurb and once as the inline
  `ui.weak` that predated it. Check for that pattern if you add a group blurb
  to a group that already explained itself.

### The `..` row

The owner also asked for a `..` row at the top of the pane, navigating up as
`cd ..` does. The workspace's remote pane already had one — `PARENT_DIR_ROW`,
since the dual-pane rework — and the other three listings did not, so this was
the four-listings split for the third time. It is `file_listing_parent_row` now
and all four draw it.

It is an **affordance, not a listing entry**, and the distinction is worth
keeping: a synthetic `..` in `FileBrowser::entries` would reach every consumer
of a listing, and `walk_remote_tree` would take a recursive delete up into the
parent directory. The row is never selected and has no context menu, so it
cannot be downloaded, renamed, deleted or dragged.

Note for the sidebar panes: their header and listing are separate closures
passed to one call, so they cannot borrow the same variable mutably. The row
records its click in its own flag, reconciled afterwards into the same
up-navigation the Up button uses. **Watch for the silent version of this** — a
flag written inside a closure and never read does *not* warn, because the
closure's mutable capture counts as a use. One of these was dead for a while
during this change and the compiler said nothing.

Still unseen: the terminal scheme gallery's sixteen 8px swatches, the search
results block under load, the "◀ from search" outline, and the import/export
panel. The recipe above is how to look.

---

## 14. Round nine: the status bar reports this machine too — done

The owner asked why a local terminal showed no CPU/RAM/disk, and the answer was
three gates stacked, none of them a stated decision:

1. `show_host_stats_bar` returned on `active_terminal_session()`, which maps
   `TabOrigin::Local { .. } => None`.
2. Even had it drawn, there was nothing to draw: `HostStatsPoller::start` took
   an `&SshCommand` and `stats_command` built `ssh <options> user@host
   '<script>'`. No local collector existed anywhere — no `sysinfo`, no `/proc`
   read outside `host_stats.rs`.
3. A third gate applies to remote sessions and still does: password auth is
   not pollable, because the stats connection is `BatchMode=yes` and cannot
   answer a prompt.

**The work was almost all already done, which is the interesting part.**
`STATS_SCRIPT` reads `/proc` and shells out to `hostname`, `who`, `ss` and
`df` — none of which care where they run — and `parse_stats` is pure and
doesn't know where its bytes came from. What was missing was a command that
runs the script *without* an ssh hop. So `local_stats_command` is `sh -c` on
the same `const` script, `HostStatsPoller` grew a second constructor over one
shared thread loop, and the local path is the remote one minus the network,
the authentication and the timeout — the cheaper of the two.

Three things worth carrying:

- **The poller's restart key is a `StatsTarget`, not a session name.** It used
  to compare `poller.session() != session`, and adding a local target to a
  string-keyed comparison is how you get a saved session named `This machine`
  silently reusing the local poller. The typed target makes that unrepresentable
  rather than unlikely.
- **The decision went in `host_stats.rs`, not a controller.** `stats_plan`
  (which pane gets which target, and whether it is pollable) is testable
  without a frame, so CLAUDE.md's rule points at `controllers/` — but
  `controllers.md` excludes "domain models with their own module", and
  `host_stats` is one, with its own test file. A one-function controller module
  would have been ceremony; the logic belongs beside the type it returns.
- **`launchers.rs`'s audit list did not mention `host_stats` at all**, even
  before this change — its ssh spawn arguably passed as "an argv built by the
  SSH adapter", but the doc claims to name every spawn living elsewhere. Adding
  a *non-ssh* spawn made that gap load-bearing, so both are named now. If you
  add a spawn anywhere, that list is the thing to update; it is the file's whole
  reason for existing (ticket 17).

Verified on a real display, both directions: a local pane reports
`This machine | host vm | cpu 44% | ram 755.7 MiB / 15.7 GiB (5%) | net up
22.0 KiB/s | net down 10.3 KiB/s | proc 82 | uptime 14m | users 0 | disk
21.6 GiB / 252.0 GiB (9%)`; a remote pane is unchanged; and switching panes
restarts the poller onto the other target.

One caveat found while looking: `users` is `who | wc -l`, which counts utmp
entries. A machine used only through a graphical session can report `0` while
someone is plainly sitting at it. Accurate to what it measures, potentially
surprising as a label.

---

## 6. Cross-cutting gotchas

Each of these cost real time to find.

**Overlapping widgets: the last one registered wins.** egui's
`hit_test_on_close` picks the hit with `.last()` among the sensing widgets under
the pointer, per layer. That is what makes "paint with one widget, sense with
another over the same rect" work at all, and it is why the sensing widget has to
come second. The tab strip, the session rows and the file rows all rely on it.

**Any new Phosphor icon must be registered.** Add it to `UI_ICON_GLYPHS` in
`src/terminal_fonts.rs`. The bundled symbol font covers Powerline
`U+E0A0`–`U+E0BF`, `U+E23E` and `U+E256`, which collide with twelve Phosphor
icons — an unregistered icon can silently render as a Powerline separator. This
is what made the Fullscreen button draw a padlock. A test enforces coverage for
the sets it knows about; new icons are only protected once listed.
`DOWNLOAD_SIMPLE`, `PENCIL_SIMPLE` and `FOLDER_PLUS` were added for §4.

**egui reports `clicked()` and `double_clicked()` on different frames.** A
click handler that acts immediately will fire on the first press of every
double-click. `if double_clicked() … else if clicked()` looks like a guard and
is not one. See `session_row_click` and `RENAME_CLICK_GRACE` for the deferral
pattern, and note the file-browser rows deliberately *don't* need it because
selecting is idempotent.

**Gradients cannot be a style setting.** egui has no gradient support in widget
styling; they are painted as meshes. See §1.

**Color arithmetic must interpolate, not offset.** `channel + delta` underflows
on pure black and overflows on pure white, silently inverting a gradient.
`gradient_stops` and `lerp_channel` interpolate toward white/black instead.

**`UiTheme` variant order does not actually affect on-disk prefs** — serde
writes a unit variant as its *name*, so reordering is safe for persistence. The
order does drive the picker's display order via `ALL`, and appending stays the
convention. Do not rename a variant: that *is* the on-disk representation.

**GitHub Actions run on a PR again** — `ci.yml` and `security.yml` both trigger
on `pull_request`, and PR #212 got check runs from both. This section used to say
Actions were disabled and nothing ran; that stopped being true at some point
between then and 2026-09-07, so do not skip a local run on the strength of it,
and do not skip CI either. Run all four gates locally anyway, because two of
them fail in a container without the GUI libraries and you want to know which:

```
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked --no-fail-fast
```

**`--no-fail-fast` is not optional in an agent container.**
`deb_packaging_script_creates_installable_package` derives the Debian package's
`Depends` from the libraries the binary loads, and refuses to guess when `dpkg`
cannot name one — which it cannot for `libEGL.so.1` unless the library is
installed. Without the flag, that one failure stops `cargo test` before most of
the suite has run, so a green-looking local run can be 63 tests rather than 762.
CI's own `Linux deb` job is the check that actually exercises that path.

**Prefs and sessions are backwards-compatible by test.** Any new `UiPrefs` or
`SessionProfile` field needs `#[serde(default)]` (or
`#[serde(default = "...")]` for a non-`false` default) plus a test that a legacy
`{}` parses. `tests/ui_prefs.rs` and `tests/session_profile.rs` have the
pattern.

**Recents carry a key allowlist.** Adding a field to `TabOrigin` or
`RecentSession` fails `a_recents_entry_carries_only_allowlisted_keys` until it
is listed — deliberately, so someone confirms it is not a host or credential
before it reaches `prefs.json`.

---

## 7. Nothing has been visually verified

**Superseded in part by §13, which has the recipe for running and screenshotting
the real application in an agent container.** Use it; the items below were left
unseen only because nobody had worked out that it was possible. §13 records what
has since been checked.

Every session up to §13 ran headless, so nothing below had been seen rendering.
Tests cover logic, geometry and glyph *resolution* — not appearance.
The owner's round-one feedback confirmed the buttons landed and produced §8;
everything else here is still unconfirmed and may need tuning rather than fixing.

New in round two:

- **The gloss wash.** `GLOSS_STRENGTH` (`0.085`) has never been seen. Check it
  over the three cases that differ: an uncolored tab (idle widget fill), a
  colored tab at alpha 90 (the wash must not muddy the tint or kill the
  translucency), and the selected tab on `selection.bg_fill`.
- **The mid-line where the two washes meet.** They meet at zero alpha, so there
  should be no visible seam across the middle of a tab or session row. If one
  shows, the halves want a softer falloff than linear.
- **Uncolored tabs and session rows now have a fill** where they previously had
  none. That is a bigger visual change than the gloss itself — check a long
  session list still reads as a list rather than as a wall of blocks.
- **Espresso and Monokai.** Espresso is invented, so its ramp is unverified;
  check the caramel accent against the cream text, and that `widget_active`
  (mid-brown) is distinguishable from `widget_hover`.
- **The four derived collection schemes** (§9). The derivation is tested for
  separation and for matching its source, but never *looked at*. Gotham is the
  stress case — a near-black background, so its whole ramp lives in the bottom
  few percent of the range. Check its panels are actually distinguishable on a
  real display rather than only in the luma assertions.
- **33 themes in a grouped combo box.** Grouping is in; whether four headings
  plus a Custom section still scrolls sanely is not something a test can answer.
  A filter box may still be wanted.
- **The two light collection schemes** (Mostly Bright, Yousai) are the first
  imported light palettes to go through the derivation — its inset, ramp
  direction and accent were all reasoned about for dark schemes first.
- **The Storage folder row.** Whether the resolved-path readout fits the
  Settings grid without forcing it wider, and whether the validation message
  appearing under the field shifts the rows below it as you type.

Carried over from round one, still unverified:

- **Button gradients.** `BUTTON_GRADIENT_STRENGTH` (`0.11`) — confirmed good by
  the owner in dark themes; the light ones (where `gradient_stops` halves it) and
  the pressed-state ramp inversion are still unseen.
- **The two light palettes.** Solarized Light and Gruvbox Light use canonical
  values, but the `widget_active` tints are invented, and `selection.bg_fill` is
  `accent.linear_multiply(0.45)` — check selected text is still readable in both.
- **The tab strip band.** Whether it reads as continuous with the toolbar or as
  a second, competing band. The activity rail and sidebar gradients are tall and
  very shallow; check they do not look like a vertical seam at the panel joins.
- **The panel margin fix.** The lit hairline now sits on each panel's true top
  edge. Confirm that reads as a highlight and not as a seam — this is the one
  change most likely to need `GRADIENT_STRENGTH` tuning.
- **The SFTP row menu.** Whether the menu is the right length, whether
  `Delete…` wants a separator of its own, and whether the prompt dialog lands
  somewhere sensible relative to the row.
- **The modal scrim** (§10). Whether the dim reads as "blocked" without losing
  the context behind it, at both `96` (dark) and `64` (light) alpha, and whether
  `move_to_top` really does keep the dialog above it in every case.
- **A real recursive delete against a real host** (§10). The walk, the batch it
  produces and the limits are all tested against a fake lister; no actual tree
  has been removed over sftp. Worth doing on something disposable first.
- **Everything in §11 against a real host.** No OSC 7 sequence from an actual
  shell has reached this code — the parser is tested against synthetic bytes.
  Worth checking on a distribution whose shell emits it by default, and on one
  that does not (the pane should just sit still, not misbehave).
- **The frame hitch when the pane follows.** Each follow is a synchronous
  listing. How bad it feels over a real WAN link is the thing that decides
  whether the async refactor in §11 is urgent or merely wanted.
- **Drag and drop feel.** Whether the 2px drop outline reads, whether dragging
  by a grid cell rather than a whole row is awkward, and whether the drag
  threshold fights single-click selection in a dense listing.
- **`New folder`** appears in three places (toolbar, row menu, background
  menu). That may be one too many.

Carried over from before this work, still unverified:

- the six-tab Settings layout: group spacing, tab-row wrapping at narrow
  widths, whether the Terminal page is too long now that profiles live on it
- the file browser listing: column widths with the Modified column, and whether
  double-click-to-open feels right after single-click-to-open
- the session-rename fix: single-click a saved session, then double-click it
  (should open, not rename); click a selected row and pause (should rename)
- the scrollbar drag and its hover-revealed arrows
- the session wizard end to end
- `Help > Check for updates`: needs a real upstream-tracking branch, and the
  `exec` restart has never run
- `Print terminal text`: the spawn-and-pipe path has never reached a real
  spooler
