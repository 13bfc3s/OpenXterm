# Supersede ADR 0001 with the real stack

Status: resolved

Phase: 4 · Priority: P1 · Effort: S

Resolved: ADR 0001 reads `Status: Superseded by ADR 0003`, and `0003-eframe-egui-application-stack.md` exists

## Problem

The only accepted ADR describes a program this repo does not build.

`docs/architecture/adr/0001-application-stack.md` is `Status: Accepted` and
specifies Rust with **GTK4/libadwaita** and a **VTE-backed terminal widget**. The
actual stack is `eframe`/`egui` 0.28 with the `vte` 0.13 parser crate — Alacritty's
VT parser, not GNOME's widget — `portable-pty`, and a hand-written screen model
and renderer. There is no GTK or libadwaita anywhere in the dependency graph; the
only adwaita-adjacent crate in `Cargo.lock` is `sctk-adwaita`, which is winit's
Wayland client-side decorations and unrelated.

ADR 0001 itself says that if GTK4/libadwaita or VTE fails its success criteria, a
new ADR should revise the decision. No such ADR exists.

Two more docs are inconsistent with both the ADR and the code:

- `docs/architecture/system-overview.md` still says "No final stack is chosen
  yet" and lists the three candidate stacks as a future spike.
- `docs/architecture/module-boundaries.md` describes eight cleanly separated
  modules. In reality the UI shell also owns SSH argv construction, the
  VNC/RDP/serial/telnet/rlogin launchers, SFTP path algebra, the session form
  model and the whole theme system.

Also stale: `testing.md`, `release-process.md`, `benchmarking.md` and
`performance-budgets.md` each open by declaring themselves provisional pending
stack selection.

This matters more than a documentation tidy-up. `CLAUDE.md` points agents at
these docs, and `module-boundaries.md` is the file an agent consults to decide
where new code belongs — so a boundary doc that does not describe the system
actively misroutes work.

## Why this is marked for a human

Writing the ADR means stating *why* the stack changed, and that history is not
recoverable from the code. It also needs a decision on whether the eframe/egui
choice is now settled or still provisional, which is a maintainer's call.

## What to do

- Add `docs/architecture/adr/0003-*.md` recording the real stack and superseding
  0001; mark 0001 `Superseded by ADR 0003` rather than editing its decision.
- Rewrite `system-overview.md` to describe what exists.
- Correct `module-boundaries.md` to the real boundaries, or state the intended
  ones and mark the known violations — either is honest, silence is not.
- Drop the provisional preambles from the four development and performance docs.

Numbering and headings follow `0001-application-stack.md`, per
`docs/agents/domain.md`. ADRs go in `docs/architecture/adr/`, never `docs/adr/`.

## Comments

- 2026-09-01: Done. The blocker on this ticket was that writing the ADR meant
  stating *why* the stack changed, and deciding whether eframe/egui is settled —
  both maintainer calls. The repository owner has since said, in as many words,
  that they wrote none of this code and do not know either answer.

  So the ADR is written on that basis and says so. `docs/architecture/adr/0003-eframe-egui-application-stack.md`
  records the stack from code evidence and states plainly that the deciding
  reasoning is **not recoverable**, with three independent facts behind that: no
  maintainer memory; the repository is shallow and the oldest reachable commit
  (`4e461ae`, 2026-07-16) postdates ADR 0001 (2026-07-01), so the window in which
  the stack changed is grafted away; and the spike plan's own instruction to
  record findings in ADR 0001 was never followed. Inventing a plausible rationale
  would have been worse than an admitted gap, because nobody afterwards could
  tell one from the other.

  **The settled-vs-provisional call is made here, not deferred**, and the
  reasoning is in the ADR so it can be argued with: "provisional" only means
  something if reversal is a live option, and it is not. The abstraction ADR 0001
  kept so a terminal backend could be swapped no longer exists — the screen model
  *is* the product. Four concrete revisit conditions are recorded instead of a
  standing invitation to reconsider, and accessibility is named as the honest
  weak point.

  **One correction to this ticket's premise.** It reads as though ADR 0001 is
  wrong; over half of it is not. Decisions 4 and 5 — process-backed OpenSSH for
  SSH and SFTP behind a narrow abstraction — were built exactly as written, and
  the abstraction is what the tests substitute against today. What ADR 0003
  supersedes is decisions 2, 3 and 6, and it records that 7 (packaging) diverged
  and is still genuinely open. ADR 0001 is marked superseded with its decision
  text left intact.

  Also worth recording: what was built is the option ADR 0001 evaluated and
  deferred as "Rust parser/renderer components — Research later after VTE
  baseline". Not an oversight, and the compatibility risk it flagged there was
  answered by ticket `08`'s real-pty harness.

  Docs: `system-overview.md` rewritten to describe what exists;
  `module-boundaries.md` now states the intended boundaries *and* a table of the
  four known violations, plus the boundaries that are actually held — silence
  about either half would misroute work; the provisional preambles are gone from
  `testing.md`, `benchmarking.md` and `performance-budgets.md`
  (`release-process.md` had already lost its in Phase 3); and the spike plan is
  kept with a note that it was never executed, because deleting it would destroy
  the evidence the ADR cites.
