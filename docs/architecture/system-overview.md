# System Overview

OpenXterm is a single Rust binary: a Linux-native terminal and remote-access
workstation. This describes what it is, not what it should be — the stack is
recorded in [ADR 0003](adr/0003-eframe-egui-application-stack.md).

## Shape

One process. One window, plus a second operating-system window for the SFTP
browser and a small one for password prompts. Terminals run in-process on a pty;
everything remote is an OpenSSH subprocess.

```
                    eframe/egui shell  (src/native_window/)
                              │
        ┌─────────────────────┼──────────────────────┐
        │                     │                      │
   controllers/          domain modules          adapters
   (decisions)          (state and rules)     (process construction)
        │                     │                      │
   command_palette       term_screen            ssh.rs
   directory_load        term_render            sftp.rs
   file_transfer         transfer_queue         launchers.rs
   pane_layout           host_keys              control_master.rs
   recent_sessions       file_browser                │
   ssh_launch            sessions              ┌─────┴─────┐
   terminal_workspace    ui_prefs           OpenSSH    everything
                         workspace_state    ssh/sftp   else spawned
```

The dependency direction is one-way: shell → controllers → domain. Adapters are
called from the shell and from controllers; nothing calls back into the shell.

## The parts

**UI shell** (`src/native_window/`) owns every `egui` call: layout, tabs,
panes, dialogs, themes, keyboard handling. It is the largest file in the
repository and is deliberately being drained — see
[controllers.md](controllers.md) for the rule about what may live here.

**Controllers** (`src/controllers/`) hold decisions the shell used to make
inline: which pane an index refers to after a split, what the command palette
contains, whether a listing that just arrived is still wanted. No `egui`, no IO,
one test file each.

**Terminal core.** `vte` (Alacritty's parser, not GNOME VTE) turns bytes into
actions; `term_screen.rs` is the screen model — grid, scrollback, alternate
screen, scrolling regions, mouse modes, OSC; `term_render.rs` lays cells out for
egui; `embedded_terminal.rs` wraps `portable-pty` and pumps output on a
background thread. `tests/terminal_apps.rs` drives real programs (`vim`, `nano`,
`less`, `tmux`) through a real pty against this model.

**Remote access.** There is no SSH library. `ssh.rs` and `sftp.rs` build argv for
OpenSSH and run it as a subprocess, which is how the program inherits the user's
`~/.ssh/config`, keys, agent, `known_hosts`, algorithms and distro security
updates. `control_master.rs` multiplexes those connections so the many short
`sftp` invocations share one authenticated transport. `launchers.rs` holds every
other program the app spawns — network tools, serial consoles, VNC/RDP viewers,
the editor, the transcript printer — grouped so the whole set can be audited at
once.

**File transfer.** `file_browser.rs` is one browser type in two modes: *direct*
(the local pane, which lists inline) and *deferred* (the remote pane, fed by a
worker thread because each listing is a process). `sftp.rs` owns the remote path
algebra and the batch protocol; `transfer_queue.rs` holds the queue.

**Storage and secrets.** Non-secret state is JSON under the XDG config
directory, written atomically at owner-only permissions (`secure_storage.rs`,
`session_store.rs`, `ui_prefs.rs`, `workspace_state.rs`). It is not SQLite.
Secrets are references into the platform keyring; the store holds a
`CredentialRef`, never a password.

**Diagnostics.** `diagnostics.rs` carries the error model — a user-safe message
and a separate technical diagnostic — and `logging.rs` writes to
`openxterm.log` in the state directory. Secrets are wrapped in `Redacted` before
they can reach either.

## Where things run

| Work | Thread |
| --- | --- |
| Every `egui` frame and all drawing | UI thread |
| PTY output | one reader thread per pane |
| Remote directory listings | one worker per request, cancellable |
| File transfers | one worker per transfer, cancellable |
| Host-key checks, host stats, update checks | one worker each |

Anything that spawns a process runs off the UI thread. This was not always true:
remote listings were inline until the browser rework, and the freeze that caused
is why the rule is written down here.

## What this is not

- Not GTK. See ADR 0003 — `sctk-adwaita` in the lock file is winit's Wayland
  decorations, unrelated to libadwaita.
- Not a terminal widget. The screen model is ours, and so is the compatibility
  burden that comes with it.
- Not statically linked to a GUI. `libEGL`, `libGL`, X11, Wayland and
  `libxkbcommon` are `dlopen`ed, so `openxterm --version` succeeds on a machine
  where the window cannot open.
