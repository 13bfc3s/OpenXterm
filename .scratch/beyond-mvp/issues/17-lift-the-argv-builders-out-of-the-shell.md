# Lift the argv builders out of the shell

Status: resolved

Phase: 4 · Priority: P1 · Effort: M

Resolved: `src/launchers.rs`, `src/ssh.rs` and `src/sftp.rs`; CLAUDE.md now makes "never build an argv in the shell" a repo rule

## Problem

Security-relevant process construction lives in the UI module, interleaved with
gradient painting. `src/native_window.rs` holds `network_tool_argv` (`:1091`),
`serial_console_argv` (`:1119`), `telnet_argv` (`:1209`), `rlogin_argv` (`:1284`),
`raw_socket_argv` (`:1306`), `vnc_viewer_argv` (`:1353`), `rdp_client_argv`
(`:1368`), plus `validate_insecure_host` (`:1241`) and
`validate_remote_desktop_target` (`:1325`).

`docs/architecture/module-boundaries.md` assigns argv construction to the SSH
Adapter and the launchers to Optional Integrations. The MVP requires "safe
structured process invocation instead of shell-string command construction"
(`docs/product/mvp-scope.md`, Secure Storage and Security Behavior) — a property
that is much harder to audit as a set when the functions are scattered through a
16,000-line file.

The code itself looks sound; this is about auditability and boundary, not a known
defect.

## What to do

- Move the argv builders and their host/target validators into their own module
  or modules, alongside `src/ssh.rs` which already does this correctly.
- Keep the injectable tool-discovery pattern (`available_serial_tools`,
  `tools_on_path`) so the tests stay hermetic.

## Done when

- Every argv builder lives outside the UI module.
- A reviewer can read all process construction in one place.

## Depends on

Ticket `09`.

## Comments

- 2026-08-27: Done. `src/launchers.rs` holds every argv the app builds outside
  the SSH and SFTP adapters: network diagnostics, serial consoles, telnet,
  rlogin, raw socket, VNC, RDP, the editor, the transcript printer, a saved
  local command, and the local shell -- with `validate_insecure_host`,
  `parse_insecure_port`, `validate_remote_desktop_target` and the injectable
  `tools_on_path` discovery. The module doc states the two properties the set
  holds to, so the next addition has something to conform to.

  Three things the audit had missed, all found by grepping for what was left
  rather than by working the ticket's list:

  - **Printing spawned `lpr`/`lp` straight from the shell**, choosing the tool
    and writing its own error message inline. Now `print_transcript_argv`, with
    a test that pins the tool choice and that the transcript never becomes an
    argument (it goes to stdin).
  - **`xauth list`, `git pull --ff-only` and `cargo build --release --locked`**
    were built from literals in the shell. Their argv is fixed and takes no
    user input, so they were never an injection risk -- but leaving them out
    would have made `launchers.rs` a *misleading* audit surface, which is the
    exact failure this ticket describes. Their flags are the safety property
    (`--ff-only` refuses a diverged checkout, `--locked` refuses to change the
    lockfile), so they are named, documented and pinned by a test.
  - `local_shell_argv` was a method on `NativeWorkstationModel` that ignored
    `&self`.

  `grep 'Command::new("' src/native_window.rs` is now empty. The module doc
  lists the three spawns that legitimately live elsewhere -- the two protocol
  adapters, `ExternalTerminalPlan`, and the updater's `exec` of the rebuilt
  binary -- so the completeness of the set is checkable rather than assumed.
