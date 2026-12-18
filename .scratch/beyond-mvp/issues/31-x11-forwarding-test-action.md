# X11 forwarding: a "test forwarding" action

Status: resolved

Phase: 5 · Priority: P3 · Effort: M · Triaged from the deferred backlog, 2026-12-17

## Problem

`x11::X11Diagnostic` checks the local side (`DISPLAY`, `XAUTHORITY`). Nothing
checks the remote side: whether the server allows forwarding
(`X11Forwarding yes`), has `xauth`, and sets `DISPLAY` in the session. When a
forwarded app fails to start, the user cannot tell which side is wrong.

## What to do

- A "Test X11 forwarding" action on an SSH session: run
  `ssh -X host 'echo $DISPLAY; command -v xauth'` non-interactively (argv in
  `src/ssh.rs`), and turn the answer into one plain finding.
- Decide (owner) whether this belongs in the session menu or the X11 settings.

## Done when

- The action tells apart "server refuses forwarding", "no xauth on the
  server" and "works".

## Resolution

2026-12-17. Placed per session, not in the X11 settings: the right-click menu
on a saved session ("Test X11 forwarding") and a "Test X11" button in the SSH
Sessions table. The X11 settings page is global, and the test is about one
server. Owner asked for it ("test x11") without choosing a place.

- `SshCommand::x11_probe_argv` (src/ssh.rs): `-X` (or the profile's `-Y`),
  `-T`, `BatchMode=yes`, over the shared connection when there is one, and a
  remote command that prints the server's `DISPLAY` and whether it has
  `xauth` behind fixed markers.
- `controllers::x11_probe::verdict` turns the answer into one finding: works,
  no local display, no xauth, server refuses, needs a login, or could not
  connect. 4 tests in `tests/x11_probe.rs`, 1 argv test in `tests/ssh.rs`.
- Checked against the disposable sshd with `DISPLAY=:99`: as shipped
  `NoXauth`; with xauth installed `ServerRefuses`; with `X11Forwarding yes`
  `Works("localhost:10.0")`. The live test
  `the_x11_probe_reads_the_servers_answer` runs the first case in CI.
