# Network tools say when a program is missing

Status: resolved

Phase: 5 · Priority: P3 · Effort: S · Triaged from the deferred backlog, 2026-12-17

## Problem

The audit found no check that `ping`, `tracepath`, `whois` and `nc` are on
PATH, and that a missing binary reported the wrong failure. Not re-verified on
2026-12-17: no PATH lookup was found in `src/launchers.rs`, but the spawn-error
message was not traced. Check first.

## What to do

- Trace what the user sees when each tool is absent.
- If it is wrong, report "`whois` is not installed" (with the package name
  where known) before or instead of the spawn error.

## Done when

- Each network tool, with its program missing, names the missing program.

## Resolution

2026-12-17. Confirmed first: `run_network_tool` opened the tool in a terminal
tab, so a missing program failed the pty spawn. `open_terminal_tab` then tried
the external-terminal fallback and reported *that* error, naming neither the
program nor the package. `launchers::missing_network_tool` now checks PATH
before spawning and says "`whois` is not installed. Install the `whois`
package…", with the Debian package for each of `ping`, `tracepath`, `whois`,
`nc` and `getent`. `raw_socket_available` uses the same `program_on_path`.
Test: `a_missing_network_tool_names_the_program_and_package` in
`tests/launchers.rs`.
