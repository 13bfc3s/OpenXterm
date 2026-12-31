# Module Boundaries

This states the boundaries the code is meant to hold to, **and** the places it
does not. Both halves are load-bearing: agents and contributors consult this file
to decide where new code belongs, so a boundary doc that describes separation
that does not exist actively misroutes work.

For the rule about what belongs in `src/controllers/` specifically, read
[controllers.md](controllers.md). For the stack, [ADR 0003](adr/0003-eframe-egui-application-stack.md).

## The boundaries

### UI Shell — `src/native_window/`

Owns layout, navigation, dialogs, themes, keyboard shortcuts and accessibility.
Anything taking `&mut egui::Ui` belongs here and only here.

One file, one job. `mod.rs` holds the imports and the module list only. Each
`app_<area>.rs` holds the `impl NativeWorkstationApp` methods for one area
(`app_settings.rs`, `app_terminal_pane.rs`, ...); the struct itself and its
`Default` live in `app_state.rs`, its field groups in `state_<concern>.rs`
(`state_palette.rs`, `state_sftp.rs`, ...; ADR 0004), the per-frame loop in
`app_frame.rs`. The
other files hold the shell's free types and helpers by topic (`tabs.rs`,
`visuals.rs`, `remote_ops.rs`, ...). Items are `pub(super)`: visible across the
shell, invisible outside it. Add a method to the `app_` file of its area, or
start a new `app_<area>.rs` when no area fits; do not grow `mod.rs`.

It must not construct process invocations and must not store secrets.

### Controllers — `src/controllers/`

Own the decisions the shell would otherwise make inline. No `egui` type in any
signature, no IO, one `tests/<name>.rs` per module. `native_window` must not
`pub use` from here — consumers import `openxterm::controllers::<name>` directly,
so the module system enforces the seam rather than decorating it.

### Terminal Core — `term_screen`, `term_render`, `embedded_terminal`, `terminal_history`, `terminal_fonts`

Owns PTY lifecycle, the screen model, scrollback, search, copy/paste policy and
terminal compatibility. The screen model is hand-written, so compatibility is
proven by driving real programs through a real pty (`tests/terminal_apps.rs`),
not by asserting on escape strings we chose ourselves.

### Session Manager — `sessions`, `session_store`, `ssh_config`, `workspace_state`

Owns saved session metadata, folders, tags, favourites, search, import/export of
non-secret config, and launch requests. Secrets are held as references, never
values.

### Process Construction (adapters) — `ssh`, `sftp`, `launchers`, `control_master`, `tab_group`

Owns every argv the program builds and every validator that decides what may
reach one. Grouped by *what it spawns* so the whole set can be audited together —
that grouping is a security property and it outranks tidiness.

The rule is structured argv, never a shell string, and hosts validated by
allowlist rather than escaped. `grep 'Command::new("' -r src/native_window/` must
stay empty.

`tab_group` starts a terminal's program through this binary, in a systemd group
of its own, so that a program killed for its memory takes no other tab with it.
It adds to an argv and never changes what the argv runs.

### File Transfer — `file_browser`, `transfer_queue`, plus `sftp`'s path algebra

Owns SFTP browsing, transfers, progress and conflict handling. Destructive
operations require confirmation. Remote listings are asynchronous by
construction: a deferred `FileBrowser` has no filesystem, so a blocking listing
is not merely discouraged, it is unavailable.

### Storage — `secure_storage`, `session_store`, `ui_prefs`

Owns structured non-secret state and its file format. Writes are atomic and
owner-only. Secrets must not be stored here.

### Secret Storage — `credentials`, `askpass`

Owns the platform keyring integration and the askpass helper. Provides handles to
secrets rather than values wherever it can, and wraps anything secret-bearing in
`Redacted` before it can reach a log or an error.

### Diagnostics — `diagnostics`, `logging`, `notices`

Owns the error model (user-safe message separate from technical diagnostic), the
log file, and the on-screen notice list.

### Optional Integrations — `x11`, `tunnels`, `host_stats`, `updater`, `diagnostics` plans

Network tools, remote-desktop helpers and GUI-forwarding helpers. These must not
be able to destabilise the terminal or SSH core.

## Known violations

Recorded rather than implied. Each is real today.

| Violation | Where | Status |
| --- | --- | --- |
| The UI shell is ~29,000 lines (68 files by area; the largest method, `show_remote_files_sidebar`, is ~715 lines) and still holds business logic inside `&mut egui::Ui` methods — the terminal pane's selection model and link detection are interleaved with `ui.painter()` calls. Mouse reporting's decisions moved to `controllers::mouse_report`. | `src/native_window/` | Being drained into `src/controllers/`. The rule is in `controllers.md`; the largest remaining piece is the app struct itself. |
| `NativeWorkstationApp` mixed view state, domain state, IO handles and thread channels in 147 loose fields, and the index-holding transient state was remapped by hand at three sites. | `src/native_window/` | Resolved by [ADR 0004](adr/0004-app-state-grouped-by-concern.md): 9 core fields plus 16 groups, one `state_*.rs` file each, and the index remapping lives on `TerminalView` beside the fields it remaps, with tests. Methods that touch one group are still `NativeWorkstationApp` methods; moving them onto their group is open. |
| The shell flattens `AppError` to `String` at many boundaries. `logging::flatten` keeps the diagnostic alive, but the type is lost. | `src/native_window/` | Open. |
| The theme system, the session form model and SFTP path presentation live in the shell rather than with their domains. | `src/native_window/` | Open. |

## Boundaries that are actually held

Worth naming, because "known violations" alone would read as though nothing
works:

- No `Command::new` with a literal program name outside the adapters.
- No `egui` type anywhere under `src/controllers/`.
- No controller imports the shell; no shell module re-exports a controller.
- No secret reaches the session store, the log, or an argv.
