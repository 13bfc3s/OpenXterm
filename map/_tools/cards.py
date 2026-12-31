#!/usr/bin/env python3
"""Write the map's object and process cards from CARDS below, resolving every citation.

    python3 -I map/_tools/cards.py            # from the repo root

A citation is (path, needle): the card shows `path:line` for the first source line
containing needle. A needle that no longer matches stops the run with its card's name:
fix the card, do not hand-edit the generated .md. Standard library only.
"""
import subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MAP = ROOT / "map"

def cite(path, needle):
    lines = (ROOT / path).read_text().split("\n")
    for n, line in enumerate(lines, 1):
        if needle in line:
            return f"`{path}:{n}`"
    raise SystemExit(f"citation not found: {path} :: {needle!r}")

def commit():
    return subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"],
                          capture_output=True, text=True).stdout.strip() or "unknown"

O = "object"
# name, cluster, entity, summary, why, shape[(text, path, needle)], connected{}, hits, nothits, surfaces[(who, role)], universe
CARDS = [
# ---------------- terminal
dict(kind=O, name="term-screen", cluster="terminal", entity="src/term_screen.rs",
 summary="The terminal screen model: a grid of styled cells plus scrollback, driven by the `vte` parser. Code name `TermScreen`.",
 why="It is hand-written, not a library emulator, so escape-sequence compatibility is only proven by driving real programs through a real pty (`tests/terminal_apps.rs`), never by asserting on sequences we chose.",
 shape=[("`TermScreen`", "src/term_screen.rs", "pub struct TermScreen"),
        ("`Cell` / `CellStyle`", "src/term_screen.rs", "pub struct Cell {"),
        ("scrollback cap `clamp_scrollback`", "src/term_screen.rs", "pub fn clamp_scrollback")],
 conn={"owned-by": "[embedded-terminal](embedded-terminal.md)", "joins": "[term-render](term-render.md) reads its cells",
       "looks-like-but-is-not": "[terminal-workspace](terminal-workspace.md): that owns *which* terminals exist, not what they show"},
 hits="`term_render` cell layout and inversion (`invert_cursor_cell`, `invert_selected_cells`); `tests/term_screen.rs`, `tests/terminal_apps.rs`, `tests/terminal_compat.rs`; selection in `controllers::terminal_selection`; the pane parts `src/native_window/pane_*.rs`.",
 nothits="Tabs, panes, splits or the workspace file: those hold terminal ids, never screens.",
 surfaces=[("`src/embedded_terminal.rs`", "writes (pty output)"), ("`src/native_window/app_terminal_pane.rs`", "reads (draws)")]),
dict(kind=O, name="term-render", cluster="terminal", entity="src/term_render.rs",
 summary="Turns styled cells into egui text layouts; owns terminal colour schemes (`TermTheme`).",
 why="Colour resolution (indexed, truecolor, bold-as-bright) is pure and tested apart from egui painting, so a scheme change is checkable without a display.",
 shape=[("`TermTheme`", "src/term_render.rs", "pub struct TermTheme"), ("`builtin_themes`", "src/term_render.rs", "pub fn builtin_themes"),
        ("`line_layout`", "src/term_render.rs", "pub fn line_layout")],
 conn={"joins": "[term-screen](term-screen.md) (input), [ui-prefs](../shell/ui-prefs.md) (chosen scheme)",
       "looks-like-but-is-not": "`UiTheme` in [ui-prefs](../shell/ui-prefs.md): that is the window chrome theme"},
 hits="Every terminal pane's colours; scheme import/export in `controllers::scheme_io`; `tests/term_render.rs`, `tests/theme_contrast.rs`.",
 nothits="Window chrome colours: those come from `src/native_window/visuals.rs` (Legacy look) and `src/controllers/look.rs` (modern look).",
 surfaces=[("`src/native_window/app_terminal_pane.rs`", "reads"), ("settings > appearance", "user picks a scheme")]),
dict(kind=O, name="embedded-terminal", cluster="terminal", entity="src/embedded_terminal.rs",
 summary="One child process on a PTY feeding one `TermScreen`; also maps egui keys to bytes.",
 why="Output wakes the UI through `set_output_waker` instead of polling, so idle tabs cost nothing per frame.",
 shape=[("`EmbeddedTerminal`", "src/embedded_terminal.rs", "pub struct EmbeddedTerminal"), ("`spawn`", "src/embedded_terminal.rs", "pub fn spawn("),
        ("`key_to_bytes`", "src/embedded_terminal.rs", "pub fn key_to_bytes"), ("output waker", "src/embedded_terminal.rs", "pub fn set_output_waker"),
        ("systemd group per terminal", "src/tab_group.rs", "pub fn launch_argv")],
 conn={"owns": "[term-screen](term-screen.md)", "owned-by": "[terminal-workspace](terminal-workspace.md) (by `TerminalId`)",
       "joins": "[ssh-command](../sessions/ssh-command.md) supplies the argv it runs",
       "looks-like-but-is-not": "`ExternalTerminalPlan` in `src/workstation.rs`: launching a separate terminal app"},
 hits="Key encoding (`tests/embedded_terminal.rs`), OSC 52 authorization, `src/native_window/terminal_input.rs`, mouse reporting (`src/native_window/pane_mouse.rs`, `controllers::mouse_report`).",
 nothits="The argv: built in adapters (`src/ssh.rs`, `src/launchers.rs`), never here.",
 surfaces=[("`src/native_window/app_terminal_tabs.rs`", "creates"), ("`src/native_window/app_terminal_pane.rs`", "reads/writes")]),
dict(kind=O, name="terminal-history", cluster="terminal", entity="src/terminal_history.rs",
 summary="Optional on-disk terminal history, one file per remote host, with retention rules.",
 why="Off by default and per host, because a transcript can hold secrets typed at a prompt.",
 shape=[("`HistoryRetention`", "src/terminal_history.rs", "pub enum HistoryRetention"), ("`history_path_for_host`", "src/terminal_history.rs", "pub fn history_path_for_host")],
 conn={"joins": "[session-profile](../sessions/session-profile.md) (host), [ui-prefs](../shell/ui-prefs.md) (enabled)",
       "looks-like-but-is-not": "`controllers::session_log`: the user-started session log"},
 hits="`tests/terminal_history.rs`; files under the history dir.",
 nothits="Scrollback in memory: that is [term-screen](term-screen.md).",
 surfaces=[("`src/native_window/app_terminal_tabs.rs`", "configures per tab")]),
dict(kind=O, name="terminal-workspace", cluster="terminal", entity="src/native_window/panes_model.rs",
 summary="The live tabs/panes/splits layout: `TerminalStore` owns terminals by id, `TerminalTab` holds `Pane`s that name them.",
 why="Panes name terminals rather than own them, so a terminal can move between tabs and panes without being restarted; the remapping rules live in controllers so they are testable.",
 shape=[("`TerminalStore`", "src/native_window/panes_model.rs", "struct TerminalStore"), ("`Pane`", "src/native_window/panes_model.rs", "struct Pane {"),
        ("`TerminalTab`", "src/native_window/panes_model.rs", "struct TerminalTab {"),
        ("pane rules", "src/controllers/pane_layout.rs", "pub fn"), ("split rules", "src/controllers/split_layout.rs", "pub fn")],
 conn={"owns": "[embedded-terminal](embedded-terminal.md) (by id)", "owned-by": "[native-workstation-app](../shell/native-workstation-app.md)",
       "joins": "[workspace-state](../shell/workspace-state.md) persists it",
       "looks-like-but-is-not": "`WorkspaceTab` in `src/workspace_state.rs`: the saved form, not the live one"},
 hits="`src/native_window/app_panes.rs`, broadcast targets, workspace snapshot/restore, `tests/pane_layout.rs`, `tests/split_layout.rs`, `tests/terminal_store.rs`.",
 nothits="The screen contents ([term-screen](term-screen.md)).",
 surfaces=[("`src/native_window/app_panes.rs`", "writes"), ("`src/native_window/app_terminal_view.rs`", "reads")]),
# ---------------- sessions
dict(kind=O, name="session-profile", cluster="sessions", entity="src/sessions.rs",
 summary="A saved session: host, user, auth method, kind, forwards, X11, tags. Code name `SessionProfile`.",
 why="Secrets are held as a `CredentialRef`, never a value, so the session file can be exported and shared.",
 shape=[("`SessionProfile`", "src/sessions.rs", "pub struct SessionProfile"), ("`SessionKind`", "src/sessions.rs", "pub enum SessionKind"),
        ("`CredentialRef`", "src/sessions.rs", "pub struct CredentialRef"), ("editor form", "src/native_window/session_form.rs", "pub struct SessionForm")],
 conn={"owned-by": "[session-store](session-store.md)", "joins": "[credentials](credentials.md), [tunnels](tunnels.md), [host-keys](host-keys.md)",
       "looks-like-but-is-not": "a terminal tab: one profile can open many tabs"},
 hits="session file format, MobaXterm import/export, ssh_config import, the wizard, `tests/sessions.rs`, `tests/session_profile.rs`.",
 nothits="The keyring: only the reference string changes.",
 surfaces=[("`src/native_window/app_session_wizard.rs`", "writes"), ("`src/native_window/app_sessions_sidebar.rs`", "reads")]),
dict(kind=O, name="session-store", cluster="sessions", entity="src/session_store.rs",
 summary="Loads and atomically saves the session profiles file.",
 why="Writes go through `secure_storage` (owner-only, atomic replace) so a crash never leaves a half-written file.",
 shape=[("`SessionStore`", "src/session_store.rs", "pub struct SessionStore"), ("`default_sessions_path`", "src/session_store.rs", "pub fn default_sessions_path")],
 conn={"owns": "[session-profile](session-profile.md)", "joins": "`src/secure_storage.rs`"},
 hits="`tests/session_store.rs`; anything reading the sessions file on disk.",
 nothits="`prefs.json` or `workspace.json` ([ui-prefs](../shell/ui-prefs.md), [workspace-state](../shell/workspace-state.md)).",
 surfaces=[("[native-workstation-model](../shell/native-workstation-model.md)", "holds it")]),
dict(kind=O, name="ssh-command", cluster="sessions", entity="src/ssh.rs",
 summary="Builds the structured `ssh` argv for a session (`SshCommand`, `SshLaunchPlan`).",
 why="Process construction lives in adapters so every spawn is auditable as a set; argv is structured, hosts are allowlisted, never shell strings.",
 shape=[("`SshCommand`", "src/ssh.rs", "pub struct SshCommand"), ("`SshLaunchPlan`", "src/ssh.rs", "pub struct SshLaunchPlan"),
        ("X11 probe", "src/ssh.rs", "pub fn x11_probe_argv"),
        ("other spawns", "src/launchers.rs", "pub enum NetworkTool")],
 conn={"joins": "[control-master](control-master.md), [session-profile](session-profile.md)",
       "looks-like-but-is-not": "`src/launchers.rs`: non-ssh programs (network tools, serial, VNC, RDP)"},
 hits="`tests/ssh.rs`, `tests/launchers.rs`, `tests/live_ssh.rs`; security review of argv.",
 nothits="`src/native_window/`: `grep -rn 'Command::new(\"' src/native_window/` must stay empty.",
 surfaces=[("`src/native_window/app_session_launch.rs`", "calls"),
           ("`src/native_window/app_events.rs` (`test_session_x11`)", "calls; verdict in `controllers::x11_probe`")]),
dict(kind=O, name="control-master", cluster="sessions", entity="src/control_master.rs",
 summary="OpenSSH connection sharing: one authenticated master per destination, reused by terminals, SFTP and stats.",
 why="One login per host instead of one per pane; the ControlPath has a byte budget (sockets are <108 bytes), so the path is built and checked here.",
 shape=[("`control_path`", "src/control_master.rs", "pub fn control_path"), ("`destination_discriminator`", "src/control_master.rs", "pub fn destination_discriminator"),
        ("shutdown/sweep", "src/native_window/masters.rs", "fn stop_control_masters")],
 conn={"joins": "[ssh-command](ssh-command.md), [sftp](../files/sftp.md)"},
 hits="`tests/control_master.rs`; quitting (masters stopped); `XDG_RUNTIME_DIR` length.",
 nothits="FTP sessions: they never use a master.",
 surfaces=[("`src/native_window/app_remote_browser.rs`", "`ensure_control_master`")]),
dict(kind=O, name="credentials", cluster="sessions", entity="src/credentials.rs",
 summary="Secrets in the desktop keyring behind a `CredentialStore` trait; `askpass` is the prompt window ssh calls.",
 why="A trait with an in-memory store keeps tests away from the user's real keyring.",
 shape=[("`CredentialStore`", "src/credentials.rs", "pub trait CredentialStore"), ("`KeyringCredentialStore`", "src/credentials.rs", "pub struct KeyringCredentialStore"),
        ("askpass prompt", "src/askpass.rs", "pub fn prompt_for_secret")],
 conn={"joins": "[session-profile](session-profile.md) via `CredentialRef`"},
 hits="`tests/credentials.rs`, `docs/security/secure-storage.md`.",
 nothits="The session file: it holds only references.",
 surfaces=[("`src/native_window/app_events.rs`", "`store_credential` / `delete_credential`")]),
dict(kind=O, name="host-keys", cluster="sessions", entity="src/host_keys.rs",
 summary="known_hosts parsing and the trust decision before a connection proceeds.",
 why="Connections are gated on the decision (ticket 01), so a changed key stops the launch rather than warning after.",
 shape=[("`HostKeyState`", "src/host_keys.rs", "pub enum HostKeyState"), ("`HostKeyDecision`", "src/host_keys.rs", "pub enum HostKeyDecision"),
        ("pending checks", "src/controllers/ssh_launch.rs", "pub fn begin")],
 conn={"joins": "[ssh-command](ssh-command.md), [session-profile](session-profile.md)"},
 hits="`tests/host_keys.rs`, `src/native_window/app_events.rs` (`check_session_host_key`).",
 nothits="FTPS certificates: `src/ftp.rs` `certificate_fingerprint`.",
 surfaces=[("`src/native_window/app_events.rs`", "drives")]),
dict(kind=O, name="tunnels", cluster="sessions", entity="src/tunnels.rs",
 summary="Port forwards (`PortForward`) and the supervisor that runs and restarts them.",
 why="Supervision rules (restart, backoff) are a controller so they are tested without spawning.",
 shape=[("`PortForward`", "src/tunnels.rs", "pub struct PortForward"), ("supervisor", "src/controllers/tunnel_supervisor.rs", "pub fn start"),
        ("process", "src/native_window/tunnel_process.rs", "struct TunnelProcess")],
 conn={"owned-by": "[session-profile](session-profile.md)", "joins": "[ssh-command](ssh-command.md)"},
 hits="`tests/tunnels.rs`, `tests/tunnel_supervisor.rs`, `tests/port_forwards.rs`, `src/native_window/app_tunnels.rs`.",
 nothits="Terminal tabs.",
 surfaces=[("`src/native_window/app_tools.rs`", "port forwarding window")]),
dict(kind=O, name="session-interop", cluster="sessions", entity="src/mobaxterm_import.rs",
 summary="Session import from MobaXterm and `~/.ssh/config`, and export back to MobaXterm format.",
 why="Import skips what it can't map and says so (`SkippedSession`) instead of guessing.",
 shape=[("import", "src/mobaxterm_import.rs", "pub fn parse_mobaxterm_sessions"), ("export", "src/mobaxterm_export.rs", "pub fn export_mobaxterm_sessions"),
        ("ssh_config", "src/ssh_config.rs", "pub fn parse_ssh_config")],
 conn={"joins": "[session-profile](session-profile.md)"},
 hits="`tests/mobaxterm_import.rs`, `tests/mobaxterm_export.rs`, `tests/ssh_config.rs`.",
 nothits="The live session store format.",
 surfaces=[("sessions sidebar menu", "user")]),
# ---------------- files
dict(kind=O, name="sftp", cluster="files", entity="src/sftp.rs",
 summary="SFTP via the OpenSSH `sftp` binary in batch mode: plans, listing, remote path algebra.",
 why="Reusing OpenSSH keeps auth and ControlMaster identical to the terminal; listings are asynchronous by construction.",
 shape=[("`SftpConnectionPlan`", "src/sftp.rs", "pub struct SftpConnectionPlan"), ("batch runner", "src/sftp.rs", "pub struct OpenSshSftpBatchRunner"),
        ("`RemotePath`", "src/sftp.rs", "pub struct RemotePath"), ("shell-side plans", "src/native_window/remote_ops.rs", "struct SftpBrowserPlan")],
 conn={"joins": "[control-master](../sessions/control-master.md), [remote-connection](remote-connection.md)",
       "looks-like-but-is-not": "[ftp](ftp.md): a native Rust client, not a subprocess"},
 hits="`tests/sftp.rs`, `tests/live_ssh.rs`, the remote files pane and SFTP workspace.",
 nothits="Local file listing (`src/file_browser.rs` local `FileSystem`).",
 surfaces=[("`src/native_window/app_remote_browser.rs`", "drives")]),
dict(kind=O, name="ftp", cluster="files", entity="src/ftp.rs",
 summary="FTP and FTPS for the remote files pane, with certificate checks.",
 why="A native client so FTPS certificate problems can be shown and decided per host.",
 shape=[("`FtpPlan`", "src/ftp.rs", "pub struct FtpPlan"), ("`FtpSession`", "src/ftp.rs", "pub struct FtpSession"),
        ("`certificate_fault`", "src/ftp.rs", "pub fn certificate_fault")],
 conn={"joins": "[remote-connection](remote-connection.md)"},
 hits="`tests/ftp.rs`, `tests/live_ftp.rs`, FTP password/certificate prompts in `app_remote_browser.rs`.",
 nothits="SSH sessions.", surfaces=[("`src/native_window/app_remote_browser.rs`", "drives")]),
dict(kind=O, name="remote-connection", cluster="files", entity="src/remote_files.rs",
 summary="The remote files pane's connection, whichever protocol the session uses (`RemoteConnection`).",
 why="One enum so the pane's code is protocol-blind.",
 shape=[("`RemoteConnection`", "src/remote_files.rs", "pub enum RemoteConnection"), ("`Tick`", "src/remote_files.rs", "pub enum Tick")],
 conn={"owns": "[sftp](sftp.md) or [ftp](ftp.md)", "joins": "[file-browser](file-browser.md)"},
 hits="both protocols' pane behaviour.", nothits="Transfers already queued ([transfer-queue](transfer-queue.md)).",
 surfaces=[("`src/native_window/app_sidebars.rs`", "remote files sidebar")]),
dict(kind=O, name="file-browser", cluster="files", entity="src/file_browser.rs",
 summary="A navigable directory over a `FileSystem` (local or remote listing).",
 why="A deferred remote `FileBrowser` has no filesystem, so a blocking remote listing is unavailable, not just discouraged.",
 shape=[("`FileSystem`", "src/file_browser.rs", "pub trait FileSystem"), ("`DirEntryInfo`", "src/file_browser.rs", "pub struct DirEntryInfo")],
 conn={"joins": "[remote-connection](remote-connection.md)"},
 hits="`tests/file_browser.rs`, `src/native_window/app_file_browser.rs`, listing controllers.",
 nothits="Transfers.", surfaces=[("`src/native_window/app_sftp_workspace.rs`", "reads")]),
dict(kind=O, name="transfer-queue", cluster="files", entity="src/transfer_queue.rs",
 summary="Queued uploads/downloads with progress, conflicts and failures.",
 why="Destructive operations need confirmation; the queue holds conflict state until the user decides.",
 shape=[("`TransferQueue`", "src/transfer_queue.rs", "pub struct TransferQueue"), ("`TransferConflict`", "src/transfer_queue.rs", "pub enum TransferConflict"),
        ("rules", "src/controllers/remote_transfer.rs", "pub fn")],
 conn={"joins": "[sftp](sftp.md), [ftp](ftp.md)"},
 hits="`tests/transfer_queue.rs`, `tests/remote_transfer.rs`, transfer panel in `app_sftp_workspace.rs`, events in `app_events.rs`.",
 nothits="Listings.", surfaces=[("`src/native_window/app_events.rs`", "`process_transfer_events`")]),
dict(kind=O, name="remote-edit", cluster="files", entity="src/native_window/app_remote_edit.rs",
 summary="Open a remote file in a local editor, watch saves, upload back, resolve conflicts.",
 why="Staged under a private temp dir and swept on start, so edits never leak into shared /tmp.",
 shape=[("app methods", "src/native_window/app_remote_edit.rs", "fn watch_edit_saves"), ("`RemoteEdit`", "src/native_window/remote_ops.rs", "struct RemoteEdit"),
        ("rules", "src/controllers/remote_edit.rs", "pub fn")],
 conn={"joins": "[transfer-queue](transfer-queue.md), [sftp](sftp.md)"},
 hits="`tests/remote_edit.rs`, staging sweep (`controllers::staging_sweep`).", nothits="Local files.",
 surfaces=[("open-edits strip", "user")]),
# ---------------- shell
dict(kind=O, name="native-workstation-app", cluster="shell", entity="src/native_window/app_state.rs",
 summary="The egui app: core state plus 16 per-concern groups (`state_<concern>.rs`); methods split by area into `src/native_window/app_<area>.rs`.",
 why="egui is immediate-mode, so every frame calls into this struct; decisions are kept out of it (controllers) so it stays a drawing shell.",
 shape=[("struct", "src/native_window/app_state.rs", "pub(super) struct NativeWorkstationApp"), ("frame loop", "src/native_window/app_frame.rs", "impl eframe::App"),
        ("module list", "src/native_window/mod.rs", "mod app_state;"), ("index-holding state", "src/native_window/state_terminal.rs", "fn tab_removed"), ("layout rule", "docs/architecture/module-boundaries.md", "One file, one job")],
 conn={"owns": "[terminal-workspace](../terminal/terminal-workspace.md), [native-workstation-model](native-workstation-model.md)",
       "joins": "every [controller](controllers.md)",
       "looks-like-but-is-not": "[native-workstation-model](native-workstation-model.md): the non-egui part"},
 hits="Whatever area file you touch; a new field goes in the group for its concern (ADR 0004); `tests/native_window.rs` for public helpers.",
 nothits="Adapters and domain modules: they never import the shell.",
 surfaces=[("`src/main.rs`", "starts it via `run_native_workstation`")]),
dict(kind=O, name="native-workstation-model", cluster="shell", entity="src/native_window/model.rs",
 summary="The workstation's non-egui state: section, status, session store, transfer queue.",
 why="Testable without a display; `tests/native_window.rs` drives it directly.",
 shape=[("struct", "src/native_window/model.rs", "pub struct NativeWorkstationModel")],
 conn={"owned-by": "[native-workstation-app](native-workstation-app.md)", "owns": "[session-store](../sessions/session-store.md)"},
 hits="`tests/native_window.rs`.", nothits="Pane layout.", surfaces=[("app", "field `model`")]),
dict(kind=O, name="controllers", cluster="shell", entity="src/controllers/mod.rs",
 summary="Decision modules, one file each, callable from a plain `#[test]`: no egui, no IO, one `tests/<name>.rs` each.",
 why="The shell was the repo's rate limiter; pulling decisions out is what makes them reviewable and fast to test.",
 shape=[("module list", "src/controllers/mod.rs", "pub mod"), ("the four rules", "docs/architecture/controllers.md", "four rules")],
 conn={"owned-by": "nothing: the shell imports `openxterm::controllers::<name>` directly, never `pub use`"},
 hits="The matching `tests/<name>.rs`.", nothits="egui drawing.", surfaces=[("`src/native_window/`", "calls")]),
dict(kind=O, name="ui-prefs", cluster="shell", entity="src/ui_prefs.rs",
 summary="Persisted UI preferences (`prefs.json`): theme, scale, bell, reduce motion, OSC 52 policy, fonts.",
 why="Every field has a default and clamp so an old or hand-edited file still loads.",
 shape=[("`UiTheme`", "src/ui_prefs.rs", "pub enum UiTheme"), ("`Osc52Policy`", "src/ui_prefs.rs", "pub enum Osc52Policy"),
        ("settings catalog", "src/controllers/settings_catalog.rs", "pub fn"),
        ("which look the window wears `look()`", "src/ui_prefs.rs", "pub const fn look("),
        ("the modern look's drawing `skin(ctx)`", "src/native_window/skin.rs", "pub(super) fn skin(")],
 conn={"joins": "[term-render](../terminal/term-render.md) (scheme), `src/native_window/visuals.rs`",
       "looks-like-but-is-not": "[workspace-state](workspace-state.md): layout, not preferences"},
 hits="`tests/ui_prefs.rs`, `src/native_window/app_settings.rs`.", nothits="Sessions.",
 surfaces=[("settings window", "user writes")]),
dict(kind=O, name="workspace-state", cluster="shell", entity="src/workspace_state.rs",
 summary="Persisted workspace layout (`workspace.json`): tabs, splits, panes, origins.",
 why="Autosave never replaces a saved layout with an empty one while the restore offer is still open (`may_overwrite`), so declining to restore yet cannot wipe the saved tabs.",
 shape=[("`WorkspaceTab`", "src/workspace_state.rs", "pub enum WorkspaceTab"), ("autosave", "src/controllers/workspace_autosave.rs", "pub fn may_overwrite"),
        ("migration", "src/controllers/workspace_migration.rs", "pub fn")],
 conn={"joins": "[terminal-workspace](../terminal/terminal-workspace.md)"},
 hits="`tests/workspace_state.rs`, `tests/workspace_migration.rs`, `src/native_window/app_workspace_restore.rs`.",
 nothits="Running terminals.", surfaces=[("`app_persist.rs`", "writes")]),
# ---------------- release
dict(kind=O, name="self-update", cluster="release", entity="src/updater.rs",
 summary="Updating from the source the binary was built from: detect install kind, check, reinstall, restart.",
 why="An install from `cargo install --git` updates by re-running that command; others use the release installer.",
 shape=[("`InstallKind`", "src/updater.rs", "pub enum InstallKind"), ("`detect`", "src/self_update.rs", "pub fn detect"),
        ("flow", "src/controllers/update_flow.rs", "pub fn"), ("window state", "src/native_window/update_state.rs", "struct UpdateState")],
 conn={"joins": "[packaging](packaging.md)"},
 hits="`tests/updater.rs`, `tests/update_flow.rs`, `tests/release_install.rs`, `--check-update` / `--update` in `src/main.rs`.",
 nothits="The release pipeline itself.", surfaces=[("`src/native_window/app_update.rs`", "update window")]),
dict(kind=O, name="packaging", cluster="release", entity="packaging/README.md",
 summary="Release artifacts (deb, rpm, tarball, AppImage, flatpak), install script, signing, and the scripts that build and check them.",
 why="Artifacts are verified by running them (`tools/install-smoke.sh`) and signed by the owner's key, not CI's.",
 shape=[("install script", "packaging/install.sh", "#!"), ("release check", "tools/release-check.sh", "#!"),
        ("signing", "tools/sign-release.sh", "#!"), ("release CI", ".github/workflows/release-artifacts.yml", "name:")],
 conn={"joins": "[self-update](self-update.md)"},
 hits="`tests/packaging_*.rs`, `tests/install_script.rs`, `tests/sign_release.rs`, `docs/development/release-process.md`.",
 nothits="App code.", surfaces=[("owner", "signs tags and artifacts")]),
dict(kind=O, name="logging-diagnostics", cluster="release", entity="src/logging.rs",
 summary="The diagnostics log and the error model (`AppError`, `Redacted`).",
 why="`Redacted` keeps secrets out of logs by type, not by discipline.",
 shape=[("`Log`", "src/logging.rs", "pub struct Log"), ("`AppError`", "src/diagnostics.rs", "pub struct AppError"),
        ("`Redacted`", "src/diagnostics.rs", "pub struct Redacted")],
 conn={"joins": "everything that reports errors"},
 hits="`tests/logging.rs`, `tests/diagnostics.rs`.", nothits="Terminal history.",
 surfaces=[("settings > logging", "user")]),
]

P = "process"
PROCS = [
 dict(name="connect-ssh-session", consumes=["../objects/sessions/session-profile.md", "../objects/sessions/host-keys.md", "../objects/sessions/ssh-command.md"],
  produces=["../objects/terminal/embedded-terminal.md"],
  summary="A saved session becomes a running terminal tab.",
  iom="Input is a `SessionProfile`. The host key is checked, the ssh argv built, a PTY spawned. Output is a tab whose pane names the new terminal.",
  why="Host-key gating before spawn: a changed key must stop the launch, not warn after login.",
  steps=[("Open the session", "src/native_window/app_session_launch.rs", "fn open_session_terminal_in"),
         ("Check the host key", "src/native_window/app_events.rs", "fn check_session_host_key"),
         ("Build the argv", "src/ssh.rs", "pub struct SshLaunchPlan"),
         ("Spawn on a PTY", "src/embedded_terminal.rs", "pub fn spawn(")],
  hits="Every SSH tab; `tests/live_ssh.rs`.", nothits="SFTP listing (separate flow, shares the master)."),
 dict(name="sftp-transfer", consumes=["../objects/files/sftp.md", "../objects/files/transfer-queue.md"], produces=["../objects/files/transfer-queue.md"],
  summary="A drag, upload or download becomes a queued, progress-reported transfer.",
  iom="Input is a user action on a listing. An operation is planned and queued, then run in the background. Output is progress events and a finished or failed transfer.",
  why="Planning is separate from execution so conflicts are decided before anything is overwritten.",
  steps=[("Plan the operation", "src/native_window/remote_ops.rs", "fn build_sftp_operation"),
         ("Execute with totals", "src/native_window/app_remote_browser.rs", "fn execute_sftp_operation_with_total"),
         ("Process events", "src/native_window/app_events.rs", "fn process_transfer_events")],
  hits="Transfer panel, dual pane, drag-out.", nothits="Remote edit uploads (own flow in `app_remote_edit.rs`)."),
 dict(name="split-and-broadcast", consumes=["../objects/terminal/terminal-workspace.md"], produces=["../objects/terminal/terminal-workspace.md"],
  summary="A tab splits into panes; typed or pasted input can go to every pane.",
  iom="Input is a split or broadcast toggle. Panes are added and remapped by controller rules. Output is the new layout and, with broadcast on, input copied to each target.",
  why="Remapping four pane-indexed vectors together is the known hazard (ticket 18); the rules are in `controllers::pane_layout`.",
  steps=[("Open/add split", "src/native_window/app_panes.rs", "fn add_split_pane"),
         ("Broadcast targets", "src/controllers/broadcast_targets.rs", "pub fn"),
         ("Deliver paste", "src/native_window/app_paste.rs", "fn broadcast_paste_text")],
  hits="Pane focus, workspace snapshot.", nothits="Terminal screens."),
 dict(name="self-update-run", consumes=["../objects/release/self-update.md"], produces=[],
  summary="The app checks for a newer build and reinstalls and restarts into it.",
  iom="Input is the install kind and current version. A check runs at launch, the user confirms, the installer runs. Output is a restart into the new binary.",
  why="The installed binary is replaced under a running process, so the restart `exec`s the new path.",
  steps=[("Launch check", "src/native_window/app_update.rs", "fn poll_launch_update_check"),
         ("Detect install", "src/self_update.rs", "pub fn detect"),
         ("Reinstall", "src/self_update.rs", "pub fn reinstall"),
         ("Restart", "src/native_window/app_update.rs", "fn restart_into_new_build")],
  hits="Ticket 23 (non-checkout installs).", nothits="Release signing."),
 dict(name="release", consumes=["../objects/release/packaging.md"], produces=[],
  summary="A version bump becomes signed, published artifacts.",
  iom="Input is a merged version-bump PR. The owner pushes a signed tag, CI builds artifacts, the owner signs them. Output is a GitHub release.",
  why="Signing uses the owner's GPG key, so it cannot be automated in CI.",
  steps=[("Rehearse", "tools/rehearse-release.sh", "#!"), ("CI builds on tag", ".github/workflows/release-artifacts.yml", "on:"),
         ("Sign", "tools/sign-release.sh", "#!")],
  hits="CHANGELOG sections (`tools/release-notes.sh`).", nothits="App code."),
]

def write_object(c, rev):
    shape = "\n".join(f"- {t}: {cite(p, n)}" for t, p, n in c["shape"])
    conn = "\n".join(f"- **{k}:** {v}" for k, v in c["conn"].items())
    surf = "\n".join(f"| {w} | {r} |" for w, r in c["surfaces"])
    return f"""---
type: object
cluster: {c['cluster']}
universe: {c.get('universe', 'live')}
status: verified
verified: 2026-12-17 @ {rev}
entity: {c['entity']}
description: "{c['summary'].split('. ')[0].rstrip('.').replace('"', "'")}"
---

# {c['name']}

{c['summary']}

## Why this shape

{c['why']}

## Shape

{shape}

## Connected to

{conn}

## If you change this

- **Hits:** {c['hits']}
- **Does not hit:** {c['nothits']}

## Surfaces

| Surface | Role |
|---|---|
{surf}

## See

- Source: `{c['entity']}`
"""

def write_process(p, rev):
    steps = "\n".join(f"{i}. {t}: {cite(path, n)}" for i, (t, path, n) in enumerate(p["steps"], 1))
    links = ", ".join(f"[{Path(x).stem}]({x})" for x in dict.fromkeys(p["consumes"] + p["produces"]))
    return f"""---
type: process
status: verified
verified: 2026-12-17 @ {rev}
description: "{p['summary'].rstrip('.')}"
consumes: [{', '.join(p['consumes'])}]
produces: [{', '.join(p['produces'])}]
---

# {p['name']}

{p['summary']}

## Input → Movement → Output

{p['iom']}

## Why this shape

{p['why']}

## Steps

{steps}

## If you change this

- **Hits:** {p['hits']}
- **Does not hit:** {p['nothits']}

## See

- Objects: {links}
"""

if __name__ == "__main__":
    rev = commit()
    for c in CARDS:
        d = MAP / "objects" / c["cluster"]; d.mkdir(parents=True, exist_ok=True)
        (d / f"{c['name']}.md").write_text(write_object(c, rev))
    d = MAP / "processes"; d.mkdir(exist_ok=True)
    for p in PROCS:
        (d / f"{p['name']}.md").write_text(write_process(p, rev))
    print(f"{len(CARDS)} objects, {len(PROCS)} processes @ {rev}")
