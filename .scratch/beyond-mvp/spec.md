# Beyond MVP: closing the gap to a shippable OpenXterm

Status: ready-for-agent

Audit date: 2026-08-18. Backlog triaged 2026-12-17 (Phase 5). Audited at `145bffe` (main + the agent-tooling setup).

## Why this effort exists

OpenXterm reads as a near-complete product and largely is one. The terminal
screen model handles the hard parts correctly — alternate screen, DECSTBM
scrolling regions, origin mode, IL/DL/ICH/DCH/ECH, tab stops, DEC special
graphics, truecolor including the colon subparameter form, wide-character
continuation cells and bounded combining marks. SSH argv construction is fully
structured and covers `-L`/`-R`/`-D`, `-J`, keepalive, `-X`/`-Y`, agent
forwarding and compression. All five network tools exist. There is one `unsafe`
block, 22 `unwrap`/`expect`, and zero `todo!`/`unimplemented!`/`panic!` across
27,723 lines.

What is missing is not polish. It falls into four groups:

1. **Six capabilities are advertised but do not function.** The code is
   present and the path is broken. None is a stub; each is a wiring or protocol
   defect that no test covers. (Filed as seven. Ticket `01` was corrected on
   2026-08-22: OpenSSH's own host-key verification is intact, so nothing
   connects silently. See that ticket.)
2. **The shell has become the rate limiter.** `src/native_window.rs` is 16,163
   lines — 58.3% of `src/` — with an 82-field struct, a 1,288-line `update()`,
   and ~9,400 lines unreachable by any test because the app struct is private.
   75 of 122 commits in repo history touch that one file.
3. **The architecture docs describe a different program.** ADR 0001 is
   *Accepted* and mandates GTK4/libadwaita with a VTE-backed widget. The real
   stack is `eframe`/`egui` plus the `vte` parser crate and a hand-written
   renderer. No GTK or libadwaita appears in the dependency graph.
4. **There is no working release path.** Zero tags exist. A tag push runs no
   tests, and release notes would ship the whole 53 KB changelog.

## Sequencing

The order matters; the contents of any phase do not.

| Phase | Goal | Tickets |
| --- | --- | --- |
| 1 | Fix what is advertised but broken | `01`–`07`, all closed |
| 2 | Make behaviour provable | `08`–`11`, all closed |
| 3 | Make it shippable, then cut v0.1 | `12`–`15`, all closed; the tag itself is still uncut |
| 4 | Split the shell, against the tests | `16`–`20`, all closed |
| 5 | The deferred backlog, triaged 2026-12-17 | `24`–`31`; P1 first: `24`, `25` |

**Phase 4 must not move ahead of Phase 2.** With ~9,400 lines structurally
unreachable by tests, splitting a 16,000-line file is unverifiable — it moves
untested code and hopes. The three modules already extracted under
`src/controllers/` each got a dedicated test file; that is the pattern that
worked, and it stopped after a single commit (`74d6c39`).

## How this was audited

Six subsystems were surveyed in parallel, each required to cite `file:line` and
to treat inert UI and unreferenced code as unimplemented. Every claimed gap was
then re-checked by a second pass instructed to refute it, which downgraded
eleven claims to partial and overturned one outright. The two findings the plan
turns on most — tickets `01` and `02` — were additionally confirmed by hand.

Everything here comes from reading code, not from running the application. The
effort labels are the least reliable figures in this effort and should be read
as relative, not absolute.

## Deferred backlog

Triaged on 2026-12-17 against `main` at `dd4d5f6`: each item re-checked in the
code. Most had been fixed since the August audit. The ones still open are
tickets `24`–`31` (Phase 5); the rest are recorded here so nobody re-files them.

| Item (as audited) | Disposition |
| --- | --- |
| No reflow on resize; narrowing truncates; no wrapped-line flag | Fixed: `TermScreen::reflow` and the `wrapped` row flag (`src/term_screen.rs`) |
| Primary screen restores wrong rows after a resize in alternate screen | Fixed: `reflow` reflows `saved_primary` too |
| Splits are a flat single-axis list; a split spawns a local shell | Split spawning fixed: new panes are blank and a tab is bound into them. Layout is now an axis or a whole grid. A free-form split tree is not planned; re-file if wanted |
| Profiles lack working directory and font family | Fixed: ticket `28` |
| Scrollback search: no navigation, re-clones every frame | Fixed: ticket `27` |
| UI polls at 20 Hz with no PTY wakeup | Fixed: `embedded_terminal::set_output_waker`; a 1 s safety repaint remains |
| Transfer queue: no concurrency limit, resume, retry | Resume exists (`ConflictPolicy::Resume`). Concurrency limit and retry fixed: ticket `26` |
| No upload progress; directory progress meaningless | Fixed: sampled per process and per file (`TransferSample` in `app_remote_browser.rs`) |
| Listings synchronous on the UI thread, no reuse | Fixed: listing worker thread plus `transfers.directory_load`, and OpenSSH control masters |
| Symlinked remote directories cannot be entered | Fixed: a link opens as a folder (`file_listing.rs`) |
| One malformed listing line fails the directory | Fixed, along with names with repeated spaces: ticket `24` |
| Glob metacharacters not escaped for batch commands | Not a bug: sftp escapes them inside quotes, and every such name is quoted. Ticket `25` added a live test proving it |
| Dragging a folder from the desktop breaks the upload | Fixed: folders upload with `put -r`, with tree progress |
| No tunnel lifecycle independent of a shell | Fixed: `controllers::tunnel_supervisor` |
| Tunnel status cannot verify `-R` | Inherent: a remote bind cannot be seen from here. `-L`/`-D` are probed |
| No configurable bind address | Fixed: `PortForward::bind_host` |
| No multi-hop ProxyJump or per-jump credentials | One jump host per session (`SessionProfile::jump_host`). Multi-hop: re-file if wanted |
| No `ServerAliveCountMax` | Fixed: `src/ssh.rs` sets it |
| No connect timeout | Background checks set `ConnectTimeout=5`. Interactive sessions use the user's `ssh_config`; not filed |
| No PATH preflight for network tools | Fixed: ticket `29` |
| No remote-side X11 diagnostics | Fixed: ticket `31` (`needs-triage`) |
| No xauth check when `XAUTHORITY` is unset | Fixed: `X11Diagnostic` warns about it |
| Updater does not verify what it fetches | Fixed: release updates verify checksum and signature (`src/updater.rs`) |
| No MSRV; floating toolchain | Fixed: ticket `30` (1.88, checked in CI) |
| No code coverage | Not filed: no consumer for the number yet |
| Performance budgets are prose | Fixed: `tests/resource_bounds.rs` and `tools/release-check.sh` |
| `cargo test` nests two `--release` builds | Still true, and CI is sized for it (see `ci.yml`). Not filed |
| Actions pinned by moving tag | Fixed: every `uses:` is a full SHA |
| Tests assert on CI YAML text | Still true (`tests/packaging_tarball.rs`), deliberately: they guard the release pipeline's shape. Not filed |
| `historical-verification.yml` needs exactly 77 targets | Still true; a manual one-off workflow. Not filed |

## Comments

- 2026-08-18: Filed from the audit. Phase 1 begins 2026-08-19. This is the first
  content committed under `.scratch/`, which makes the open question in ADR 0002
  (whether a public repo should commit its tracker) live rather than theoretical.
- 2026-08-22: Phase 1 worked. `02`, `04`, `05`, `06` and `07` are done, each with
  tests. `01` was corrected and deferred — its premise did not survive contact
  with the code, and it is now P2 and `needs-info`. `03` is unstarted and needs
  a decision on how the askpass helper prompts. Two audit claims were wrong and
  are corrected in their tickets: host-key gating (`01`) and agent-authenticated
  SFTP (`02`, which already worked — only stored passwords were broken).
- 2026-08-22: Phase 2 worked. `08`, `09` and `10` are done; `11` delivered the
  `cargo audit` job and dependabot but could not pin actions to digests or add
  build caching, both blocked by this session's proxy refusing the GitHub API
  for repos outside this one. Details on that ticket.

  Phase 2 immediately earned its place: opening the shell test seam (`09`)
  surfaced a live bug in workspace restore — `split_fractions` was never grown
  when panes were merged, and the draw path had been laundering it — and the new
  real-pty harness (`08`) is the first thing in the repo that could have caught
  the Phase 1 input-path defects.
- 2026-08-22 (end of day): **Phases 1 and 2 are fully closed.** All eleven
  tickets, full suite green at 643 tests with fmt, clippy and build clean.

  Ticket `11`'s two blocked items are done. Digests came from unauthenticated
  `git ls-remote`, not the REST API, which is both available and the better
  source since it exposes the tag/commit relationship — `gitleaks-action`'s `v2`
  is an annotated tag whose `refs/tags/v2` is a tag object, not a commit.
  Caching uses `actions/cache`, keeping the release pipeline free of new
  third-party actions.

  Four audit claims did not survive implementation, all corrected in their
  tickets: host-key gating (`01`, twice — first the premise, then the design),
  agent-authenticated SFTP (`02`, already worked), the `?1002`/`?1003` mode
  collapse (`05`, the model was already correct), and `workstation.rs` being
  dead (`19`, it is live).

  The one that matters most for anyone picking up Phase 3 or 4: **hashed
  `known_hosts` entries cannot be read by this codebase, and
  `HashKnownHosts yes` is the Debian and Ubuntu default.** Any future work that
  reasons about whether a host is known has to treat `Unknown` as "no
  information", never as "not trusted". Setting `StrictHostKeyChecking=yes`
  would take connectivity away from most Linux users. See ticket `01`.
- 2026-08-25: **Phase 3 closed.** Tickets `12`–`15`, full suite green at 666
  tests. The release path is now enforced end to end — gates before publish,
  notes extracted by version and refused when missing, both artifacts run
  before upload, dependencies derived rather than written, and provenance
  attested — but **no tag has been cut**, so none of it has executed for real.
  Expect the first `v0.1.0` to find something.

  Two findings from Phase 3 worth carrying forward:

  - **The GUI libraries are all `dlopen`ed.** `readelf -d` shows only libc,
    libgcc_s and libm; libEGL, libGL, libX11, libX11-xcb, libwayland-client,
    libwayland-egl and libxkbcommon are loaded at window-open time. So
    `openxterm --version` succeeds on a machine where the GUI cannot start, and
    no smoke test built on it can ever prove otherwise. The deb's `Depends` is
    derived to cover this; a real GUI smoke test still needs a display.
  - **The shell still flattens `AppError` to `String` in 57 signatures.**
    `logging::flatten` means the diagnostic survives at those boundaries, but
    the conversion itself belongs with the Phase 4 extraction (`16`–`20`).
- 2026-08-25 (manual validation): Phases 1–3 were exercised in a real session on
  `claude/openxterm-agent-setup-tvyz8o`. The askpass window, the modified-key
  encoding, the status-bar notices with their repeat counts, and the diagnostics
  log all behaved as intended. Password-authenticated SFTP listed and
  transferred, which settles the one assumption ticket `02` could not verify
  here: OpenSSH does take the first value of `BatchMode`, so emitting
  `-o BatchMode=no` before `-b` works.

  **It also found a bug I shipped.** Ticket `07` mapped `FailIfExists` onto a
  plain `sftp rename`, on the belief that plain rename fails when the
  destination exists. It is the other way round, and a remote rename was
  silently overwriting. Verified against OpenSSH's source this time rather than
  assumed: `parse_rename_flags` (`sftp.c`) accepts only `-l`, and `sftp_rename`
  (`sftp-client.c`) computes `use_ext = POSIX_RENAME && !force_legacy` — so
  plain `rename` uses posix-rename and clobbers, and `-l` is the form that
  fails. `rename -f`, which the Overwrite path was emitting, is not a valid flag
  at all. Both directions were wrong; both are fixed and pinned by tests.

  Two new tickets from the same session: `21` (selection begins left of the
  pointer — pre-existing, blamed to `b60dff3` on 2026-07-20, and not caused by
  the mouse-motion work) and `22` (the SFTP browser has no side-by-side
  layout, `needs-info` pending a UX-parity decision).
- 2026-08-27: **Phase 4's agent-ready half is closed.** Tickets `16`, `17` and
  `19`; 660 tests, fmt, clippy and build clean. `src/native_window.rs` is
  16,413 → 15,307 lines, and 479 lines of parallel model are gone rather than
  moved.

  What the phase actually bought, in order of how much it matters:

  1. **There is now a stated rule for where logic goes**, in
     `docs/architecture/controllers.md` and short-form in `CLAUDE.md`. The
     extraction stopped after one commit in Phase 0 because nothing said what
     qualified; three modules with three shapes and no rule gave the next
     contributor no basis to decide. The rule is descriptive — derived from what
     those three already had in common — and its practical form is one sentence:
     if it cannot be called from a plain `#[test]` with no display, no network
     and no temp directory, it is not a controller yet.
  2. **The seam is enforced by the module system**, not by convention. The three
     `pub use` re-exports through `native_window` are gone, so tests and
     consumers import `openxterm::controllers::<name>` directly. Removing them
     is what surfaced the two dead controller functions below; a cosmetic seam
     could not have.
  3. **Every argv the program builds is in one file** (`src/launchers.rs`,
     beside `ssh.rs` and `sftp.rs`). `grep 'Command::new("'
     src/native_window.rs` is empty, and the module doc lists the spawns that
     legitimately live elsewhere so the completeness of the set is checkable.

  Findings worth carrying forward:

  - **Two audit claims in ticket `19` did not survive checking.** `terminal_ui.rs`
    does *not* have the split model the deferred backlog wants — it is the same
    flat one-axis-per-tab shape the live code already has, under different
    names. And `TOOLBAR_ACTIONS` was accurate, not fiction; only `TABS` was
    invented. Both corrected in that ticket. Running total across the effort:
    six audit claims overturned by implementation.
  - **Dropping the re-exports found dead controller code.**
    `split_direction_for_shortcut` was duplicated by two hand-written match arms
    in the shell, and `session_mutation_invalidates_browser` had no call site at
    all. Wired the first up, deleted the second. Expect more of this: a function
    that is only reachable from a test looks covered.
  - **Three process spawns were outside the ticket's list** — printing, and the
    updater's `git`/`cargo` invocations, plus `xauth`. None was an injection
    risk (fixed argv, no user input), but leaving them out would have made
    `launchers.rs` a misleading audit surface, which is the failure ticket `17`
    exists to prevent. Worth remembering that an audit list is a starting point,
    not a boundary.
  - **`pane_layout` is where the ticket `18` hazard now lives.** The index
    arithmetic that keeps a tab's four pane-indexed vectors consistent is
    extracted and covered by eighteen tests. That does not remove the hazard —
    the *call sites* still have to apply the rules by hand — but whoever takes
    `18` now has the rules in one tested place instead of scattered through the
    shell.

  **What is left in Phase 4, both for a human:**

  - `18` (separate domain state from view state) is the large one and the reason
    the phase is not finished. It is a design decision about the app's state
    model, and its own warning stands: a partial mechanical attempt is worse
    than none, because the four parallel pane-indexed vectors plus four
    index-holding transient fields must all be remapped at every insert and
    remove site, and an edit that finds some of them compiles and passes every
    test while being silently wrong. `pane_layout` and the shell test seam from
    ticket `09` are the two things that make it tractable now; neither makes it
    mechanical. Worth pairing with `/codebase-design` first.
  - `20` (supersede ADR 0001) needs a maintainer to state *why* the stack
    changed from GTK4/libadwaita/VTE to `eframe`/`egui`, and whether that choice
    is now settled or still provisional. That history is not recoverable from
    the code, so an agent writing it would be inventing it. Everything else in
    the ticket — rewriting `system-overview.md`, correcting
    `module-boundaries.md`, dropping the four provisional preambles — follows
    from the ADR's answer and should not be done ahead of it.
    `docs/architecture/controllers.md` is deliberately narrow so it does not
    collide with whatever `20` decides.
- 2026-09-01: **Phase 4 is closed except ticket `18`.** Ticket `20` is done: see
  that ticket for why the ADR could be written after all — the repository owner
  confirmed there is no history to recover, which turned "state why the stack
  changed" from a question only a human could answer into one nobody can, and an
  ADR that says so honestly is the correct artefact.

  Separately, a real-session report closed out the SFTP work in ticket `22` and
  found the cause of its slowness. Recorded here because the finding generalises:

  **The transport had no concept of a connection.** `SftpConnectionPlan` is an
  argv — a recipe for reconnecting — and `SftpBatchRunner::run_batch` spawns a
  process per call. So every listing paid a full TCP connect, key exchange and
  authentication, and opening a browser paid two. That is the whole gap against
  an interactive shell, where `ls` is one round trip on a connection already
  established. The fix (`src/control_master.rs`) does not touch the
  spawn-per-operation design, which is what makes the module testable through a
  fake runner — it moves the *connection's lifetime* out of the process and into
  an OpenSSH control master.

  Three traps in that, all of which bit before being fixed, and all of which
  would have shipped silently:

  - `%C` is not a connection's identity. It hashes host, port and user, and not
    the identity file or jump host — so two profiles for one destination with
    different keys would have shared an authenticated session.
  - The `ControlPath` budget is 95 bytes, not 108, because OpenSSH binds
    `<path>.<pid>` and renames. Over budget it disables the master and says so
    only on stderr we discard: the symptom is "no faster, no reason given".
  - An `sftp` batch must never become the master. The runner reads its child's
    stdout to EOF and a forked persisting master may hold that pipe.

  The listing path is also async now, which surfaced a second class of bug worth
  remembering: **the shell had several places that read `browser.path()` and
  acted on it.** Once the path can be a placeholder awaiting a reply, each of
  those is a wrong-directory operation — a drop uploading into `/`, a new folder
  created there, a drag hint naming it. They were found by re-reading the diff
  for "what does this do while loading", not by running anything, and none of
  them would have failed a test that existed.

  **Ticket `18` is what is left**, and the SFTP work made the case for it
  stronger rather than weaker: the app struct grew four more fields, and the
  "which of these is safe to read right now" question the async listing
  introduced is exactly the domain-versus-view-state confusion `18` describes.

- 2026-09-06: **The settings and customization overhaul.** Not a Phase 4 ticket -
  requested directly after a review of what was left, on the finding that no
  security or functionality gap was open that a session could close: `18` needs a
  human, and everything else outstanding is either the uncut `v0.1.0` tag or the
  `needs-triage` deferred backlog below.

  Delivered in `docs/development/ui-polish-handoff.md` §12 and
  `docs/design/theme-system.md`: searchable Settings, both scheme pickers as
  filterable galleries of previews, WCAG contrast readouts, an accent override,
  chrome derivation from any terminal scheme, and colour-scheme import/export.

  Four things from it that generalise beyond the feature:

  - **The palette values were data sitting in the draw path.** `visuals_for` held
    every hand-written palette as `Color32` literals inside a 200-line match, so
    the values could not be read without a frame - which is why there was no
    preview in the picker for eight rounds of UI work. Moving them to
    `controllers::theme_palette` was mechanical and behaviour-preserving (all 227
    pre-existing `tests/native_window.rs` tests passed unchanged), and it is what
    made the gallery possible at all. **The pattern to look for: a `match` in the
    shell returning data.** `visuals_for` is now eighteen lines.
  - **Rule 1 is absolute and that is useful.** A controller may not name an
    `egui` type anywhere - `grep -L egui` must list every file - and
    `CollectionScheme` stores `Color32`. The fix was
    `CollectionScheme::rgb_colors`, a nine-line accessor, rather than a second
    copy of the nineteen schemes. The rule pushed the seam to the right place
    instead of blocking the work.
  - **Measuring something is how you find out it is wrong.** The contrast readout
    was built to help users judge schemes they build. It immediately reported
    that `Mostly Bright` is 4.46:1 on the window and 3.79:1 on widgets, missing
    AA - a fact about the bundled set that eight rounds of theme work had not
    surfaced because nothing computed it. Left as published (§9's rule for
    imports), floor asserted at "not `Fail`" rather than AA, and now visible in
    the UI.
  - **`std::ptr::eq` is not an identity test for a `const` slice's entries.** A
    `const` holding a reference is inlined at each use, so the library crate and
    a test crate need not see one promoted static. It cost a confusing failure in
    `every_setting_is_reachable_by_typing_its_label`; compare by value.

  762 tests, all four gates green. The one failing test in this container,
  `deb_packaging_script_creates_installable_package`, fails identically at
  `e106049` with nothing of this change applied: the dependency derivation
  refuses to guess a package for `libEGL.so.1` and no package here provides it.
  An environment gap, not a regression - but worth noting for whoever runs the
  suite next, since it means `cargo test` without `--no-fail-fast` stops before
  most of the suite.
- 2026-09-08: Three open questions from the settings and themes work came back
  answered, and `v0.1.0` is prepared but not tagged - see the note below. The
  answers, so they are not re-surfaced: the
  established-connections metric (**Network clients**) stays off by default, as
  the commercial clients have it; the stock `System default` scheme stays as it is, despite
  being the one scheme whose own contrast readout reports `Widgets: 3.3:1 (large
  text only)` — the readout is egui's palette being measured, not a regression;
  and ticket `18` stays `ready-for-human` rather than being attempted.

  The cut itself needed the changelog folded, not appended to. `## 0.1.0` was
  written by `25349d1` as a staging heading — it split the then-`Unreleased`
  list in two and no tag was ever pushed — so tagging it as it stood would have
  published notes covering a subset of what the tag contains. Everything under
  `## Unreleased` is part of the first release by definition, so it moved into
  `## 0.1.0`: 182 entries, 68 KB of notes, which `tools/release-notes.sh 0.1.0`
  extracts.

  Three claims in the tree said OpenXterm publishes no release artifacts
  (`src/updater.rs` twice, `packaging/README.md` once, plus the changelog entry
  for the updater). The self-updater still does not fetch a release artifact —
  that part is true and unchanged — but the reason it gives was about to stop
  being true, so each now says what the code does rather than what the project
  has not done yet.

  The tag did not go up. `git push origin v0.1.0` is refused with `HTTP 403`
  from `git-receive-pack` while branch pushes and pull-request merges on the
  same credential succeed, and the proxy records no egress denial - so a
  session like this one can prepare and merge a release but cannot cut it. The
  remaining step is two commands in a maintainer's checkout, now written into
  `docs/development/release-process.md` step 3 along with why the obvious
  workaround (`workflow_dispatch`) publishes nothing.
- 2026-09-09: `v0.1.0` was tagged and the release pipeline ran for the first
  time. It found what `release-process.md` said it would, in the last step of
  the last job: `actions/attest` returns "Feature not available for user-owned
  private repositories", which failed `publish-release` and so skipped
  `gh release create`. Everything before it passed - gates on the tag, both
  packaging jobs, both packages built and executed, the deb installed through
  apt - so a fully green build published nothing at all.

  Worth generalising: the failure was a *capability* the pipeline assumed
  rather than a defect in anything it built. Nothing could have caught it
  earlier, because the pull-request trigger skips `publish-release` entirely -
  by design, so a PR does not attempt to publish. A step that is the only
  consumer of a platform feature is a step to make conditional, not fatal:
  a release with checksums and no provenance beats no release. The condition
  reads `github.event.repository.private`, so it is a no-op the day the
  repository is made public, and `attestation_cannot_fail_a_release_on_a_private_repository`
  keeps it from being dropped again.

  The docs claimed provenance unconditionally in two places
  (`docs/development/release-process.md`, `packaging/README.md`, the latter
  offering `gh attestation verify` commands that would have reported nothing
  found). Both now say what a private repository's release actually carries.

  `v0.1.0` published on the second attempt, and the second attempt was needed
  for a reason worth writing down. The retag was pushed twice within twelve
  seconds, which started two runs on one tag, and `release-artifacts.yml` had no
  `concurrency` group of its own - so the only group in play was the one
  `ci.yml` declares, where `github.workflow` resolves to the *calling*
  workflow's name. Both runs' `gates` jobs therefore shared a group with
  `cancel-in-progress: true`, the second evicted the first, `publish-release`
  was skipped for want of its dependency, and a green build published nothing
  for the second time in a day.

  Two things generalise. `github.workflow` inside a called workflow names the
  caller, so a reusable workflow's concurrency group is not its own - it is
  shared across every caller run on that ref, which is not what reading
  `ci.yml` alone suggests. And the fix belongs with the *policy*, not the
  mechanism: a publish must never be interrupted, a superseded branch build
  may be, so the release workflow's group cancels on everything except
  `refs/tags/v`. `a_run_on_a_tag_is_never_cancelled_by_another_run` asserts
  both halves.

  The release itself: `v0.1.0` at `932f0ca`, four assets, 182 entries of notes,
  and the deb installed on Ubuntu 25 and launched - which is the first time
  anything proved the declared GUI backends are sufficient, since `--version`
  does not `dlopen` them and no gate can.
- 2026-09-09 (later): `v0.1.0` is published, and the release path is exercised
  end to end for the first time. Tag `c38a23c`, four assets, 182 entries of
  notes, installed from the deb on Ubuntu 25 and launched - which is also the
  first time anything proved the declared GUI backends are sufficient, since
  `--version` does not `dlopen` them and no gate can.

  The first tag found three defects, none of which a pull request could have
  found, because `publish-release` is tag-only by design:

  - `actions/attest` is unavailable to a user-owned private repository, and the
    step was fatal, so a fully green build published nothing. Now conditional
    on `github.event.repository.private`, which makes it a no-op the day the
    repository goes public.
  - `release-artifacts.yml` had no `concurrency` group, so two runs on one tag
    shared `ci.yml`'s - where `github.workflow` resolves to the *caller* - and
    cancelled each other's gates. Tags now queue; branches still supersede.
  - `apt-get update` consulted the runner's third-party repository lists, and
    Google's Chrome index was internally inconsistent for hours. Both the
    fixtures step and the deb job died on it. The update is now pointed at an
    empty `sources.list.d`. Worth remembering: deleting those lists by name
    does not work - filenames vary by image and `rm -f` matches nothing
    silently, which read as a fix and changed nothing.

  Each has a test that fails without it, checked against the regression rather
  than watched go green. That last one also produced the sharper lesson: the
  first version of its test asserted a line *mentioning* `sources.list.d`
  appeared above the update, which the broken fix satisfied. Assert the
  mechanism, not its neighbourhood.

  The repository no longer names one commercial client except in
  `docs/product/feature-parity-matrix.md`, where it is the comparator column
  and the owner wants it visible. History was rewritten with `git filter-repo`
  (the owner ran it; this session's credential cannot push tags, branch
  deletions, or anything but its own branch), reproducing the pre-rewrite tree
  hash exactly, so no working file changed. Two limits are worth knowing rather
  than assuming away: `refs/pull/N/head` refs are immutable and still resolve
  to pre-rewrite commits, and the repository *description* had to be edited by
  hand because no rewrite touches metadata.

  Draft PR #165 is closed as obsolete, and ticket `23` records why the goal
  survives its mechanism. Also fixed on the way past: the advice shown to a
  standalone install still said no releases existed, which the release made
  false - it rotted under a test that only checked the string was non-empty.
- 2026-09-10: The tracker was lying. Nineteen of twenty-three tickets read
  `ready-for-agent` while their work had shipped - `04`'s drained batch, `10`'s
  tag gates, `12`'s changelog sections, `13`'s executed artifact, all delivered
  months earlier and still advertised as available to pick up. A new agent
  reading the frontier would have redone finished work.

  The cause is worth naming, because it is not carelessness: the five triage
  roles in `docs/agents/triage-labels.md` describe how a ticket *enters* work
  and have no terminal state, so a delivered ticket had nowhere to go and kept
  whatever it was filed under. `Status: resolved` in `issue-tracker.md` belongs
  to the wayfinder structure (`map.md`, a `Type:` line), which these tickets do
  not use. A sixth role is now documented, deliberately outside the upstream
  five so no skill hands a `resolved` ticket to an agent.

  Every status was set from evidence rather than memory, and each carries a
  `Resolved:` line naming it - a changelog entry, a deleted file, a workflow
  job, an assertion. Two survived the audit as *not* done: `14` cannot be
  resolved because attestation is unavailable to a private repository, and `21`
  was re-checked and is genuinely open - `glyph_width(&font, 'm')` is still at
  `src/native_window.rs:8929`. Open now: `14` and `18` for a human, `21` and
  `23` for an agent.
- 2026-12-17: **Phase 4 closed; the deferred backlog triaged into Phase 5.**
  Ticket `18` resolved (ADR 0004, the app's state grouped by concern) and ticket
  `14` closed by the owner with key signing only. Of the ~30 backlog items,
  eighteen were already fixed, five are not worth filing (see the table), and
  eight are tickets `24`–`31`. Two of those are P1 correctness bugs in SFTP,
  both confirmed: names with repeated spaces are mangled by the listing parser
  (`24`), and glob characters in names are not escaped for sftp (`25`). Later the same day: `24` fixed, and `25` turned out not to be a bug (a live test shows sftp escapes them inside quotes) and now has that test.
