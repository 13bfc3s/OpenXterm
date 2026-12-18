# OpenXterm map

A System map of this repo: what the nouns are, how they move, and what a change hits. The code is the source of truth; cards cite `path:line` and never restate behaviour.

## Where to go

| Task | Open |
|---|---|
| Understand a thing (type, module, file) | `objects/<cluster>/_index.md`, then one card |
| Follow a flow (connect, transfer, split, update, release) | [processes/_index.md](processes/_index.md) |
| Plan a change: what moves, what doesn't | [effects/CONTEXT.md](effects/CONTEXT.md) |
| Open problems and tickets | [effects/CONTEXT.md](effects/CONTEXT.md#open-work) |
| How the map works, universes, name collisions | [CONTEXT.md](CONTEXT.md) |

## Clusters

| Cluster | Holds |
|---|---|
| [terminal](objects/terminal/_index.md) | screen model, rendering, PTY, history, tabs/panes/splits |
| [sessions](objects/sessions/_index.md) | saved sessions, ssh argv, ControlMaster, credentials, host keys, tunnels, import/export |
| [files](objects/files/_index.md) | SFTP, FTP, remote connection, file browser, transfers, remote edit |
| [shell](objects/shell/_index.md) | `src/native_window/`, controllers, prefs, workspace file |
| [release](objects/release/_index.md) | self-update, packaging, logging/diagnostics |

## Name collisions

- **Theme**: `UiTheme` = window chrome ([ui-prefs](objects/shell/ui-prefs.md)); `TermTheme` = terminal colours ([term-render](objects/terminal/term-render.md)).
- **Workspace**: `TerminalStore`/`TerminalTab` = live layout; `WorkspaceTab` = saved layout; "SFTP workspace" = a file-transfer tab.
- **Session**: `SessionProfile` = saved; a terminal tab is one run of it.
- **Model vs app**: `NativeWorkstationModel` = non-egui state; `NativeWorkstationApp` = the egui app that owns it, its other state grouped by concern in `state_*.rs` (ADR 0004).

## Maintain

- Cards are generated: edit `_tools/cards.py`, then run `python3 -I map/_tools/cards.py` from the repo root. A stale citation stops the run.
- Then `python3 -I map/_tools/index.py objects/terminal objects/sessions objects/files objects/shell objects/release processes` and `python3 -I map/_tools/links.py`.
