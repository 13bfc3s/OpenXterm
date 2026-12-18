# Gate connections on host-key decisions

Status: resolved

Phase: 1 · Priority: P2 (was P0) · Effort: M · Done 2026-08-22

Resolved: CHANGELOG, "A connection is refused before it starts when a host's key has changed"

## Correction, 2026-08-22

This ticket was filed claiming "a host whose key has changed connects
silently". **That is wrong, and the priority was wrong with it.** Checked while
starting the work:

- Nothing in the repo sets `StrictHostKeyChecking` or `UserKnownHostsFile`
  (`grep -rn 'StrictHostKeyChecking\|UserKnownHostsFile' src/` — no hits), so
  OpenSSH's defaults apply.
- `ssh` is spawned on a real PTY (`src/embedded_terminal.rs:107`,
  `pair.slave.spawn_command`), so its own prompts are shown to the user in the
  terminal pane and are answerable.

With `StrictHostKeyChecking=ask`, OpenSSH refuses a changed host key outright
and prompts before trusting an unknown one. **The security property holds, and
it holds where it should — in ssh.** Nothing connects silently.

## What is actually wrong

OpenXterm's own host-key trust UI is decorative. `HostKeyState::classify` and
the `HostKeyState` variants *are* live — the "Check key" button runs
`ssh-keyscan`, classifies the result, renders it, and offers to trust a
first-contact key (`src/native_window.rs:10362`, `:10387-10420`). What has no
production call site is the decision half: `default_decision`
(`src/host_keys.rs:59`), `apply_decision` (`:68`) and
`HostKeyDecision::allows_connection` (`:110`).

So the app never forms or enforces a trust decision of its own. A user
connecting to a host with a changed key is protected, but what they see is raw
OpenSSH output scrolling in a terminal pane, not the "explicit, auditable"
prompt the parity matrix asks for
(`docs/product/feature-parity-matrix.md`, Host-key verification UX). "Check
key" is a separate, opt-in button whose verdict influences nothing.

That is a real parity and UX gap. It is not a P0 security hole, and it should
not have been ranked first.

## Why this is now needs-info

The fix depends on a product decision that the audit's framing obscured:

1. **Duplicate the check, or surface ssh's?** OpenXterm could run its own
   `ssh-keyscan` before connecting and prompt — which means two host-key
   verifications per connect, with the risk they disagree. Or it could keep one
   verification (ssh's) and instead present ssh's own prompt properly, by
   recognising it in the pane. The second is less code and has one source of
   truth; the first gives a real dialog before any connection is attempted.
2. **If OpenXterm prompts, does it then relax ssh's check?** Prompting and then
   letting ssh prompt again is worse than either alone. Suppressing ssh's check
   to avoid that means taking on the verification ourselves, which is a
   meaningful security responsibility.
3. **Where does an accepted key go?** `~/.ssh/known_hosts`, shared with the
   system ssh, or an OpenXterm-local store. `src/host_keys.rs` already reads the
   user's `known_hosts`, which argues for writing there.

None of these is answerable from the code. Needs a maintainer's call before any
implementation.

## Comments

- 2026-08-18: Filed from the audit as P0 security, "host-key decisions never
  gate a connection".
- 2026-08-22: Premise corrected while beginning Phase 1. OpenSSH's own
  verification is intact; the gap is that OpenXterm's trust UI is decorative.
  Dropped to P2, moved to needs-info, and the questions above raised. Not
  implemented — the original framing would have led to duplicating a security
  check that already works.

## Resolved 2026-08-22: a pre-flight gate, but not the one that was specified

Decision was "pre-flight our own check": scan with `ssh-keyscan`, show
OpenXterm's own dialog, write accepted keys to `~/.ssh/known_hosts`, then
connect with `StrictHostKeyChecking=yes` so ssh enforces what we recorded.

**Most of that shipped. One part of it must not, and this is the important
finding.**

### `StrictHostKeyChecking=yes` would lock users out

`lookup_known_host` returns `None` for hashed (`|1|`) known_hosts entries —
it says so in its own doc comment — and `HashKnownHosts yes` is the **default
on Debian and Ubuntu**. On those systems every host classifies as `Unknown`,
including hosts trusted for years.

Two consequences follow, and they were not visible from the ticket's framing:

- Setting `StrictHostKeyChecking=yes` would make ssh refuse every host our scan
  called `Unknown` — which, for a Debian or Ubuntu user, is all of them. That is
  a total connectivity failure, not a hardening.
- A gate that blocked on `Unknown` would do the same thing one layer earlier.
  `HostKeyState::default_decision` returns `PromptToTrust` for a single unknown
  key, which is right for a *display*, and wrong as a reason to refuse a
  connect.

Nothing on this side can distinguish "never seen" from "seen, stored hashed".
So `Unknown` must pass, and OpenSSH stays the authority for first contact —
which it does correctly, and which it can do against hashed entries because it
can hash-match.

### What the gate does

`host_keys::preconnect_decision` blocks on `Changed` and `Rejected` only. Those
require a *readable* stored entry that disagrees, so they are positive evidence
rather than an absence of it. `native_window::host_key_refusal` consults the
last completed scan and refuses before anything is spawned, on both the terminal
path and the SFTP browser path — gating only the terminal would have left a way
to reach a refused host.

The result is defence in depth with no regression risk: OpenXterm now says, in
its own words and before spawning a process, that a host's key has changed;
OpenSSH continues to enforce everything it enforced before.

`default_decision` and `apply_decision` remain without production call sites.
That is now deliberate rather than an oversight — the first is unsafe as a
connect gate for the reason above, and the second models a trust action the
existing "Check key" panel performs by writing known_hosts directly.

### Still not done

The connect does not *wait* on a fresh scan. A session nobody has scanned yet
connects, with ssh as the backstop, and the recorded verdict gates subsequent
connects. Making Connect block on a scan means an asynchronous connect with a
pending state in `update()`, which is a UI state machine in the largest file in
the repo, unverifiable without a display. Worth doing; worth doing by someone
who can watch it happen.
