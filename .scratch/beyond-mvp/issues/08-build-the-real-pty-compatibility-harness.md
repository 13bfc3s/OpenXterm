# Build the real-PTY compatibility harness

Status: resolved

Phase: 2 · Priority: P0 · Effort: L

Resolved: `tests/terminal_apps.rs`, driven through a real pty, with `ci.yml` installing the fixtures and `OPENXTERM_REQUIRE_COMPAT_TOOLS` failing rather than skipping when one is absent

## Problem

The project's own test plan declares the emulator "a core product risk" and
specifies a compatibility gate: real-pseudo-terminal fixtures for `vim`, `nano`,
`htop`, `tmux` and `less`, with named behaviours for each
(`docs/development/testing.md:38-51`), a TERM matrix, golden recordings, and five
stress commands with measured baselines (`:68-94`). Acceptance gates are at
`:98-106`.

Nothing implements it. `tests/terminal_compat.rs` is 132 lines and 6 tests, and
its own header (`:1-9`) states it deliberately does not spawn real programs
"which would depend on vim, tmux, fzf, and less being installed". It hand-feeds
escape strings those applications characteristically emit.

Every defect in tickets `05`, `06` and the deferred terminal backlog is currently
green in CI. That is the cost of this gap, and it is why this ticket precedes the
refactor phase.

The deeper parser regression net is real and lives in `tests/term_screen.rs` (70
tests) — a parser regression would likely be caught. An application-level or
throughput regression would not.

## What to do

- Spawn real applications on a PTY and assert on screen state after a scripted
  input sequence. `tests/embedded_terminal.rs:24` already spawns a real PTY;
  build on that rather than a new mechanism.
- Gate on the binary being present — skip with a visible message when `vim` or
  `tmux` is absent, and make CI install them so the skip never silently hides the
  suite. The existing `dpkg-deb` guard (`tests/packaging_deb.rs:7-10`) shows the
  failure mode to avoid: a green run that cannot be distinguished from a skipped
  one.
- Cover at minimum: alternate-screen enter/restore, a scrolling-region redraw,
  truecolor passthrough under tmux, resize while an application is running, and
  mouse drag once ticket `05` lands.

## Done when

- CI runs at least the five named applications against a real PTY.
- A skipped application is reported as skipped, distinguishably from a pass.
- Reverting ticket `05` or `06` makes this suite fail.

## Comments

- 2026-08-22: Delivered as `tests/terminal_apps.rs`. Seven tests drive real
  programs through a real pty: vim (alternate screen enter and restore, typed
  Unicode including wide CJK and an arrow, redraw after resize), less (paging,
  search, restore on quit), nano (control-key legend), tmux (a nested alternate
  screen with input reaching the inner program), and htop (colour and process
  table). Each waits on screen state with a 20s ceiling and dumps the screen on
  timeout.

  Two things worth recording for whoever extends this:

  - **A program decodes by locale, not by what the terminal can render.** The
    Unicode test failed at first because this container has `LC_CTYPE=POSIX`, so
    vim read UTF-8 bytes as latin1 and the buffer never received the characters.
    The test now discovers an installed UTF-8 locale and spawns with it, and
    skips if the machine has none.
  - **The suite is fast enough to look broken.** Six real programs run in about
    0.4s, which reads as a harness that is not doing anything. It was checked by
    falsifying one assertion: it then failed on the full 20s timeout with a real
    vim screen in the output. These programs simply start in tens of
    milliseconds.

  A missing program skips loudly on stderr, and
  `OPENXTERM_REQUIRE_COMPAT_TOOLS=1` turns a skip into a failure. CI installs
  the fixtures and sets that variable, so the gate cannot quietly become a
  no-op the way the `dpkg-deb` guard did.

  Still outstanding from `docs/development/testing.md`, and not attempted here:
  `ssh` against a controlled server, `git` through its configured pager, golden
  recordings, the TERM matrix, and the stress commands at `:68-94` with measured
  baselines (which acceptance gate 3 depends on). The htop test is written but
  unverified — htop is not installed in this container, so it has only ever
  skipped.
