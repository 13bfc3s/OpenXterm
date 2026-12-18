# effects: what a change hits

A catalog. Find the change, open the cards listed. If this table and a card disagree, fix the card.

## If you are changing…

| Change | Open first | Then |
|---|---|---|
| Terminal escape handling, colours, keys | [term-screen](../objects/terminal/term-screen.md), [embedded-terminal](../objects/terminal/embedded-terminal.md) | [term-render](../objects/terminal/term-render.md) |
| Tabs, panes, splits, broadcast | [terminal-workspace](../objects/terminal/terminal-workspace.md) | [split-and-broadcast](../processes/split-and-broadcast.md), [workspace-state](../objects/shell/workspace-state.md) |
| How a session connects | [connect-ssh-session](../processes/connect-ssh-session.md) | [ssh-command](../objects/sessions/ssh-command.md), [host-keys](../objects/sessions/host-keys.md), [control-master](../objects/sessions/control-master.md) |
| Saved session fields | [session-profile](../objects/sessions/session-profile.md) | [session-store](../objects/sessions/session-store.md), [session-interop](../objects/sessions/session-interop.md) |
| Remote files, transfers | [sftp-transfer](../processes/sftp-transfer.md) | [sftp](../objects/files/sftp.md), [ftp](../objects/files/ftp.md), [transfer-queue](../objects/files/transfer-queue.md) |
| Any UI in `src/native_window/` | [native-workstation-app](../objects/shell/native-workstation-app.md) | [controllers](../objects/shell/controllers.md): move decisions there |
| Settings / preferences | [ui-prefs](../objects/shell/ui-prefs.md) | `src/native_window/app_settings.rs` |
| Update or release | [self-update-run](../processes/self-update-run.md), [release](../processes/release.md) | [packaging](../objects/release/packaging.md) |

## Pointing in from outside

Nothing in the tree names these; they break silently if paths move.

- `~/.local/bin/openxterm --update` re-runs the owner's `cargo install --git` command: [self-update](../objects/release/self-update.md).
- Config files the app reads: `prefs.json`, `workspace.json`, the sessions file: [ui-prefs](../objects/shell/ui-prefs.md), [workspace-state](../objects/shell/workspace-state.md), [session-store](../objects/sessions/session-store.md).
- Source-text tests: `tests/native_window.rs` reads `src/native_window/app_frame.rs` by path.

## Open work

Tickets live in `.scratch/` (status line in each file). Open on 2026-12-17
(Phase 5 of `.scratch/beyond-mvp/spec.md`, highest priority first):

| Ticket | Priority | Cards it hits |
|---|---|---|

Closed 2026-12-17 after re-checking against the code: 21 (selection drift, now `controllers::pane_view::column_at`), 23 (release installs update themselves via `install.sh`), and the split-viewports spec (all seven sub-tickets resolved). Also closed that day: 24 (listing parser), 28 (profile folder and font), 29 (missing network tools named), 30 (MSRV 1.88, checked in CI), 26 (transfer slots and retry), 27 (in-place search), 31 (Test X11 forwarding, per session), 25 (not a bug; live test added), 18 (state grouped by concern, ADR 0004) and 14 (key signing only, by the owner's decision).

Known structural debt: `docs/architecture/module-boundaries.md`, "Known violations".
