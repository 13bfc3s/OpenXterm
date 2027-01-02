# Changelog

All notable changes to OpenXterm will be documented in this file.

Entries accumulate under `## Unreleased`. Before tagging a release, move them
under a `## <version>` heading — `tools/release-notes.sh` extracts that section
for the GitHub release, and refuses to publish if the section is missing.

## Unreleased

## 0.8.0

### Security

- Passwords are wiped from memory after use. Before, copies of one you typed or
  pasted stayed in OpenXterm's memory until something else was written there.
- An FTP password that is in the keyring is no longer held once Remote files
  shows another session.
- Closing the Secure Credentials window forgets what was typed in it.
- What persistent shells save on disk is encrypted, with a key in the desktop's
  keyring. Without a keyring nothing is saved. Files an older version left are
  encrypted at the first start. A shell an older version started, and that is
  still running, saves unencrypted until you close it; OpenXterm tells you.
- Leaving a persistent shell with `exit` deletes what was saved of it.

### Persistent local shells

- New installations have them on: local shells keep running after you quit, and
  are back the next time. If you have OpenXterm already, your setting stays.
- A second window no longer takes the shells of the first, nor saves its empty
  layout over it.
- A running shell that no saved tab shows gets a tab at the next start. Before,
  it ran on unseen.
- Quitting without restoring the previous tabs keeps them for the next time.

### Windows and macOS

- OpenXterm can be built on Windows and macOS, and its tests run there for every
  change. It is not ready to use there: there is no installer, and parts are
  missing (`docs/architecture/adr/0005-windows-and-macos.md` lists them).
  Nothing changes on Linux.

### Newer libraries

- The libraries OpenXterm is built from are up to date: the one that draws the
  window (egui 0.38), the one that reads terminal output (vte 0.15), character
  widths (unicode-width 0.2.3), FTP (suppaftp 13.1) and saved files (serde).
  The window and the terminal are meant to look and work as before.
- Names and labels in the window are a little narrower: letters now have the
  exact spacing of the font, which was rounded to whole pixels.
- The terminal uses the character widths of a newer Unicode version. 1,487 rare
  characters change; ☰ and the I Ching hexagrams are now two columns wide.
  Current systems agree. On a server with an older one, such as Ubuntu 24.04,
  a line with those characters can look shifted.
- In a text field, a middle click pastes the text you last selected, as it
  already did in the terminal. Text selected in a field can be pasted the same
  way elsewhere; passwords are left out.
- Building from source needs Rust 1.95 or newer (1.88 before).

### Fixed

- Ctrl+V reaches the program in the terminal when the clipboard holds an image,
  so a program that takes pasted images can read it. Nothing happened before.
- The row of tabs keeps its height when you go to Home and back.
- A `Ü` inside a hidden terminal message (an APC, PM or SOS string) no longer
  ends the message early and prints the rest of it.
- Emoji, and symbols such as ⎇, no longer pull the rest of a terminal line to
  the left.
- `openxterm --version | head -1` no longer ends with an error now and then.

## 0.7.3

### Color schemes

- All color schemes are new, for the window and for the terminal. There were 33
  and 22, and many looked alike. Now there are twenty, and no two do: **Dark**,
  **Light**, **High Contrast** in dark and light, and eight families in dark and
  light: **Graphite** (grey), **Slate** (blue-grey), **Ink** (teal), **Moss**
  (green), **Brass** (yellow), **Ember** (orange), **Rose** (pink) and **Plum**
  (violet).
- Every scheme is there for the window and for the terminal under the same name,
  on the same background, so the two can match.
- Every color of a terminal scheme can be read on its background.
- If you used a scheme that is gone, you get the nearest new one: Nord and One
  Dark become Slate Dark, Dracula becomes Plum Dark, Gruvbox becomes Brass, for
  example. Typing an old name in the scheme list finds its successor. Schemes
  you made yourself stay as they are, and an old one can be brought back with
  Settings > Terminal > Import or export a color scheme.
- In the modern look, a scheme's accent keeps its own color. It used to be
  blended with white until it could be read as text.
- In the modern look, the window has the background of its scheme, and text
  fields in light schemes are light.

### Fixed

- Bold text in a light terminal scheme is darker than ordinary text, not paler.

### Changed

- **Check for updates** no longer prints the command it runs to look for an
  update, only what it found. Installing an update still shows its commands.

## 0.7.1

### Fixed

- A persistent local shell no longer hands OpenXterm's settings folder
  (`OPENXTERM_CONFIG_DIR`) to the programs run in it. Another copy of OpenXterm
  started there, a test build for example, used your real settings even when it
  was given a folder of its own. Shells that are already running keep the
  variable until you close them, or run `unset OPENXTERM_CONFIG_DIR` in them.
- The D-Bus library is updated for a security problem published on 2026-12-31
  (RUSTSEC-2026-0752): another program could make some D-Bus services stop
  answering. OpenXterm has one such service, for screen readers.

## 0.7.0

### A new look

- The window is redrawn: calmer colors with fewer lines and no gradients, tabs
  and buttons with soft corners, icons in the lists, a clearer font (Geist),
  and one style for menus, windows and Settings. Everything is where it was,
  and terminals keep the same number of rows and columns.
- Every window color scheme works with it, your own included.
- **Legacy look**, under Settings > Appearance, brings back the look of version
  0.6 exactly. "Gradients and highlights" now belongs to it.
- The command palette is its search field and its list, without a title bar.
- A session's color now marks its icon in the sidebar and tints its tab, and
  its name stays readable on any color.
- Drawing the new look takes less processor time than the old one did.
- Screen readers now get a name for the Broadcast checkbox and for the buttons
  that add and remove a pane.

## 0.6.0

### Safer D-Bus and file libraries

- The libraries that talk to your keyring and to the desktop's file picker are
  updated for published security problems: another program on your desktop could
  cut OpenXterm off from D-Bus or make it use up memory. That includes the
  older copy that screen reader support used.
- Saved passwords are kept as they were, and older versions can still read
  them.

### A newer window toolkit

- The library that draws the window is five versions newer (egui 0.33). The
  window is meant to look and work as it did before.
- **Fixed: accented letters typed in a terminal could be lost.** In the default
  XWayland window with an input method running, `´` and then `e` typed nothing.
  It now types `é`.
- Terminal text is drawn at its exact size at every zoom. At a few sizes a
  column is one pixel wider or narrower than before, so a different number fits:
  at 14 pt, zooming to 125% or 150% now shows slightly fewer columns.
- Screen readers are told the window's name and what each text field is for.
  Settings is still not read; see the
  [known limitations](docs/user/limitations.md).

## 0.5.0

### A simpler Settings window

- The pages are listed down the left, with the search box above them. The open
  page fills the rest of the window.
- Every setting is one row: its name, one plain sentence, and its control on the
  right. On/off settings are switches.
- The color scheme galleries and the forms for schemes, profiles and snippets
  stay closed until you open them.
- Search results take the page's place while you type, and opening one takes you
  to that setting's own row, not only its group. **Persistent local shells** and
  **Reduce motion** can now be found by searching.
- The window works at narrow widths: the page list keeps only its icons, and
  controls move under their words.
- Escape on an open dropdown closes the dropdown. It used to close the whole
  window.
- Settings stays above the main window and cannot be minimized, so it is not
  lost behind the terminal. With **Use native Wayland** on, it opens inside the
  main window, because Wayland has no way to keep one window above another for
  an application like this one.

### A hidden window no longer slows the terminal

On a Wayland desktop, Settings or any other tool window that was behind another
window or minimized held the terminal to 1 frame a second. With native Wayland
on, the terminal froze. The main window no longer waits for the others to be
shown.

### The bell flashes the border, not the whole terminal

- **Settings › Terminal › Bell** has a new choice, **Border**: the terminal
  that rang lights its border and fades it out, and the text is left alone. It
  is the default. "Visual flash" is now called **Whole terminal**.
- A bell setting you have already saved is kept. Earlier versions saved it
  along with any other change, so you may have to choose Border once.

## 0.4.1

### A runaway program no longer closes every tab

Each terminal now runs in a systemd group of its own. Before, OpenXterm and
everything in its tabs shared one, and when Linux killed a program that had
used up the memory, systemd closed the window and every other tab with it.

- Only the program that was killed ends. The shell in its tab, the other tabs
  and OpenXterm go on. With a systemd older than 253, or when it is
  `systemd-oomd` that steps in, the whole tab ends, but no other.
- Persistent local shells have a group of their own too.
- Without systemd, terminals open as they did before.
- This is not a memory limit: one program can still fill the memory and slow
  the computer down until Linux stops it.

## 0.4.0

### Persistent local shells

Enable **Persistent local shells** in Settings before opening new shells.
OpenXterm now keeps local shells running in its own Rust background processes.
No external multiplexer is required.

- Reopen a local-only workspace automatically after quitting or a GUI crash,
  including split layouts. For mixed workspaces, choose **Recover previous
  sessions** on Home. SSH and SFTP connections still require reconnection.
- After a reboot, start a fresh shell in the last saved directory with recent
  output above the prompt. Running processes and variables do not survive a reboot.
- Close individual terminals to end persistent sessions. Quitting leaves them
  running. Checkpoints are saved every five seconds and on disconnect.

**Privacy:** This feature is off by default. Checkpoints can contain sensitive
terminal output and are stored unencrypted in the private recovery directory.

### Known issue

The dependency audit reports [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html)
in two existing zbus dependencies. A malformed message can interrupt D-Bus
communication. This release does not address that advisory.

## 0.3.3

- **Right-click a saved session to connect in a split, or rename it.** "Connect in split" opens the session in a new pane beside the terminal you are in, and focuses it. In a split, it adds a pane. "Rename" opens the inline name editor, as F2 does. Right-clicking a tab now has a Split submenu (Vertical, Horizontal, Grid) that reshapes that tab, even when it is not the selected one.

- **The live FTP test retries when a port is taken at the last moment.** The script finds free ports, then the container binds them. Something else could take one in between, and the job failed with "address already in use", as the v0.3.2 release PR's first run did. Ports are now chosen below the range the kernel gives to outgoing connections. If one is still taken, the script picks new ports and tries again, up to five times.

## 0.3.2

- **Releases ship an `.rpm` and an AppImage.** Fedora and openSUSE users install the `.rpm` with dnf or zypper, which pulls in every library it needs. On any other distribution with glibc 2.39 or newer, the AppImage runs as a single file with nothing to install. Both are built from the same binary as the tarball and `.deb`, listed in the signed `SHA256SUMS`, and installed and launched on a clean Fedora 44 before each release is published. Running from an AppImage, Help › Check for updates says to download the next AppImage instead of offering `install.sh`. There is no Flatpak: its sandbox would block the host `ssh`, the shells and the RDP and VNC viewers OpenXterm runs.

## 0.3.1

- **CI installs its test fixtures on newer GitHub runner images.** To dodge broken third-party package lists, the fixture step read none of `sources.list.d`. Newer images keep Ubuntu's own sources there, so installs failed against a stale index. The step now reads Ubuntu's file and still skips the third-party ones.
- **OpenXterm is public, at github.com/13bfc3s/OpenXterm.** The repository starts from a single commit of the 0.3.0 code plus the fixes below. Security reports go through GitHub's private vulnerability reporting (Security › Report a vulnerability). Releases are published here, so the in-app updater and `install.sh` can find them without logging in.

- **The live FTP tests reconnect after checking for leftovers.** Each test first lists its working folder in case an earlier run left one behind. Usually there is none, and over FTPS that failed listing sometimes left the connection unreadable, so the test's next step failed with "received corrupt message". The test now opens a fresh connection after a failed listing. The app was not affected, because it opens a new connection for every operation.
- **The README says OpenXterm is independent.** A Trademarks section states it is not affiliated with Mobatek or other vendors, and that product names identify compatible formats or compare features. Changelog entries and code comments that described features by comparison to MobaXterm now describe what they do instead. Session import and export keep naming the format they read and write.

- **A right-click or middle-click focuses the pane, even when a program in it reads the mouse.** In a split, pasting with a right-click into a pane running Claude Code, vim or htop left the keyboard on the pane you came from. Those programs take right and middle clicks themselves, and focus followed only a left click or a paste OpenXterm delivered. A press of any mouse button inside a pane now focuses it. `OPENXTERM_DEBUG_FOCUS=1` prints focus changes to stderr, for diagnosing the next report like this one.

- **The live FTP test picks a passive port block that is free from end to end.** It checked only the first of its ten ports, so a port taken further up the block failed the job with "address already in use". That is how the first v0.3.0 release build failed. The script now holds all ten ports at once to prove the block is free. This matters more now that CI runs on three runners on one machine.

## 0.3.0

- **Split is one dropdown: Vertical, Horizontal or Grid.** Each pick splits the terminal you're in, with local shells in the new panes. On a split tab it reshapes the tab without dropping a pane. The + and − beside Split add and remove panes in that shape. This replaces the separate ▾ menu and the layout-cycle button. Ctrl+Shift+D and Ctrl+Shift+E still split in one keystroke.
- **Split panes wear full-width tabs.** Each pane's tab now spans the whole top of the pane, with its X at the right-hand end. Clicking the bar focuses that pane.
- **The sidebar rail is a row of vertical tabs.** Sessions, Tools and Snippets are now edge-to-edge vertical tabs, each with an icon and a rotated label. The selected tab takes the sidebar's colour and joins the pane it opened. Before, they were small buttons floating in a separate strip.
- **The UI scale slider no longer jumps while you drag it.** Dragging moves only the number. When you let go, the new scale applies and "Apply this scale?" asks whether to keep it, with a 15-second countdown. No, the countdown running out, or closing Settings puts the old scale back. That way a scale that pushes the question off screen undoes itself. Before, the window rescaled during the drag, because the check for a held mouse button looked only at the main window, not the Settings window.
- **Splitting gives you working terminals in one step.** The Split button, Ctrl+Shift+D and Ctrl+Shift+E now split the terminal you're in: it moves into the first pane, and the new pane starts a local shell with focus. In a split tab they add a pane, or a row or column in a grid. The ▾ beside Split, the Terminal menu and the palette offer layouts: 2 side by side, 2 stacked, 3 side by side, 2×2 grid, 2×3 grid. Four local panes used to take about eleven clicks and now take one. "Empty layout" still opens blank panes to fill with sessions.
- **Fewer mouse-only steps.** Enter in a one-line field of the session form now saves it; Ctrl+Enter still works from any field, and Enter still adds a line in the port-forward list. The command palette and the View menu can open the Sessions, Tools and Snippets views, not only Remote files. Opening Settings or another section no longer replaces the status line with "Ready - Settings", which stayed after the window closed.
- **Test X11 forwarding (ticket 31).** Right-click a saved session, or use the Test X11 button in SSH Sessions, to check that the server forwards X11. The result names the problem and its fix: X11Forwarding is off on the server, the server has no xauth, this desktop has no display, or a login is needed first.
- **Scrollback search highlights matches in place and steps between them (ticket 27).** The terminal stays on screen with every match highlighted and the current one scrolled into view. The search bar shows "3 of 12". Enter or F3 goes to the previous match, and Shift+Enter or Shift+F3 to the next. Matches are no longer recomputed every frame.
- **Transfers run a few at a time and retry a dropped connection (ticket 26).** Dropping fifty files used to start fifty `sftp` processes and SSH sessions at once. Each session now runs three uploads or downloads at a time (Settings > General, 1–8), and the rest show as queued. A transfer that loses its connection is retried twice, only when it overwrites or resumes its destination. Permission and missing-file errors are never retried.
- **Building from source needs Rust 1.88 or newer, and CI checks it (ticket 30).** `Cargo.toml` declares `rust-version = "1.88"`, the floor set by the dependencies. A new CI job builds every target with exactly that version, so an older compiler gets a clear message and a change that raises the floor is caught.
- **Network tools say which program is missing (ticket 29).** Running Whois, Ping, Trace route or Port check without its program installed reported an unrelated external-terminal error. It now names the program and the package that provides it.
- **Terminal profiles can set a working folder and a font family (ticket 28).** A local shell from the profile starts in its folder (`~` expands; a missing folder warns and falls back). Its tabs draw in its font, falling back to the terminal font for missing glyphs or when the font is not installed. Both are under Settings > Terminal profiles.
- **A live test proves glob characters in filenames are literal (ticket 25).** Deleting `a[1].txt` leaves `a1.txt` alone, and `star*.txt` matches only itself. The audit's concern was unfounded, because sftp escapes them inside quotes, but nothing tested it before.
- **Files whose names hold repeated spaces open, download and delete correctly (ticket 24).** The SFTP listing collapsed `two  spaces.txt` to `two spaces.txt`, so every action named a file that does not exist. Leading and trailing spaces were lost the same way. One unreadable line in a listing no longer fails the whole folder: it is skipped and logged.
- **The beyond-MVP backlog is triaged (Phase 5).** About 30 items from the August audit were re-checked against the code. Eighteen were already fixed, five are not worth filing, and eight are tickets 24–31. The two P1s are confirmed SFTP bugs: filenames with repeated spaces are mangled by the listing parser, and glob characters in filenames are not escaped for sftp.
- **Ticket 14 closed: releases are verified by the release key.** Workflow provenance stays off while the repository is private, by decision; the attestation step turns on by itself if it goes public.
- **Download instructions check the release signature (ticket 14).** The deb steps in the quick start checked only the `.sha256`, which proves nothing about origin. They now verify `SHA256SUMS.asc` against the release key. `packaging/README.md` no longer says origin cannot be verified while the repository is private: the GPG signature verifies it, and only the Sigstore provenance waits on the repository going public.
- **The app's state is grouped by concern (ticket 18, ADR 0004).** `NativeWorkstationApp` drops from 147 fields to 9 core fields plus 16 groups, each a struct in its own `native_window/state_<concern>.rs`, such as `palette`, `sftp`, `sessions_view`, `transfers`, `cwd` or `tunnels`. Worker channels sit beside the state they feed. Tab- and pane-index state is remapped only by `TerminalView::{tab_moved, tab_removed, pane_removed}`, with tests. No behaviour changes.
- **Settings > Terminal is one method per group.** `settings_terminal` drops from 386 lines to four `settings_group` calls. Its groups are `settings_terminal_text_colors`, `settings_terminal_profiles` and `settings_terminal_behavior`, each returning whether a preference changed. No behaviour changes.
- **The SFTP workspace's remote listing is its own function.** `show_file_browser` drops from 412 to 255 lines. The rows, their menus and the background menu are `remote_file_listing` in `native_window/file_listing.rs`, which reads nothing from the app and returns `FileListingActions`. No behaviour changes.
- **The tab strip leaves the central panel.** `show_central_panel` drops from 789 to about 170 lines. The tab strip, new-tab launcher, overflow list and tab menus are `draw_tab_strip` in `native_window/app_tab_strip.rs`, which returns its clicks as one `TabStripActions`. No behaviour changes.
- **The sessions sidebar and SSH sessions window are broken into parts.** `show_sessions_sidebar` drops from 550 to 298 lines: its nested row renderer is `show_members` in `native_window/session_rows.rs`. `show_ssh_sessions` drops from 505 lines to five calls, one per section: saved sessions, host key checks, import/export, known hosts, editor. No behaviour changes.
- **The toolbar draws and applies separately.** `app_toolbar.rs` holds `draw_toolbar`, which records clicks into one `ToolbarActions`, and `apply_toolbar`, which acts on them. `app_frame.rs` is now 534 lines. No behaviour changes.
- **The per-frame `update` is broken into parts.** `app_frame.rs` drops from 2,176 to 1,079 lines. The central panel is `show_central_panel` (`app_central.rs`) and the status bar is `show_status_bar` (`app_status_bar.rs`). Palette commands and shortcut dispatch are `run_palette_command` and `apply_shortcut` (`app_shortcuts.rs`). The OSC 52 ordering test now checks the frame draws the central panel between closing and reopening authorization. No behaviour changes.
- **`show_terminal` is broken into parts.** It drops from 814 to about 520 lines. The frame's keyboard, paste and broadcast input is now `take_terminal_input`. A split pane's tab (number, title, menu, unbind, "muted") is `native_window/pane_tab.rs`, which returns `PaneTabRequest`s instead of setting six variables. No behaviour changes.
- **The remote files sidebar is broken into parts.** `show_remote_files_sidebar` drops from 988 to 714 lines. The header and toolbar move to `native_window/remote_files_header.rs` and the transfer rows to `transfer_rows.rs`. Everything the controls ask for is now applied by `apply_remote_sidebar`, from one `RemoteSidebarActions` value. No behaviour changes.
- **The terminal pane's renderer is broken into parts.** `render_terminal_pane` drops from 1,101 to 665 lines. Mouse reporting moves to `native_window/pane_mouse.rs`, with its decisions in a new `controllers::mouse_report` (9 tests). The overlay scrollbar moves to `pane_scrollbar.rs`, and the context menu, word/line selection and alternate scroll to `pane_menu.rs`. The bell, search results and bar/underline cursors move to `pane_paint.rs`. Cursor and selection inversion are now `term_render::invert_cursor_cell` / `invert_selected_cells`, and the scrollback-eviction shift is `controllers::terminal_selection::shift_for_eviction`, all with tests. No behaviour changes.
- **`map/`: a code map for contributors and agents.** One card per module or type (27, in five clusters: terminal, sessions, files, shell, release), five flow cards (connect, transfer, split/broadcast, self-update, release) and a change-impact index with the open tickets. Cards are generated by `map/_tools/cards.py`, which resolves every `path:line` citation against the code and stops on a stale one. `CLAUDE.md` routes to it.
- **`src/native_window.rs` is now `src/native_window/`, one file per job.** The 27,788-line shell is split into 54 files: `app_<area>.rs` for the app's methods by area (settings, terminal pane, SFTP workspace, sidebars, ...), `app_state.rs` for the struct, `app_frame.rs` for the frame loop, and topical files for the free helpers. No behaviour changes: every line moved unchanged apart from `pub(super)` visibility, and all tests pass unchanged. The layout is in `docs/architecture/module-boundaries.md`.
- **Dependency audit passes again.** `serde_json` 1.0.157 and `url` 2.5.9 fix RUSTSEC-2026-0649, -0650, -0659 and -0592, which had started failing the security workflow on every PR.

## 0.2.2

- **New icon, on the desktop, the Home page and the repository.** The application icon is a terminal window with a `>_ OX` prompt, drawn for Linux desktops.
  - **Every package installs the whole set:** scalable and symbolic SVGs plus PNGs from 16 to 512 px, under the hicolor theme the desktop entry's `Icon=openxterm` names. Before, only the SVG was installed. `install.sh --uninstall` removes them all.
  - **The Home page leads with the logo when no tabs are open.** With tabs open it keeps its compact heading.
  - **The window icon and Help › About** use the new artwork. The README shows it too.
- **Pasting into a split pane focuses it.** A middle- or right-click paste went into the pane under the pointer, but focus stayed on the pane that had it, so the next keystroke went elsewhere. The pane you paste into now becomes the active one and takes the keyboard, as a left click does. The rule is `controllers::pane_layout::pane_takes_focus`, with a test.
- **`tools/rehearse-release.sh` rehearses the version in `Cargo.toml`.** It insisted on exactly one tarball in `dist/`, which keeps earlier builds, so the 0.2.1 rehearsal stopped with "found 3".

## 0.2.1

- **Selecting more than a screenful of terminal text.** Two ways now, both from xterm and GNOME Terminal.
  - **Drag past the top or bottom of the terminal** and it scrolls, extending the selection as it goes. It moves about 12 lines a second just past the edge and faster further out, up to 240, at the same speed whatever the frame rate. The drag keeps working over the tab strip or outside the window.
  - **Click where the selection should start, scroll (wheel or scrollbar), and Shift+click where it should end:** the selection runs from the first click to the second. Shift+click with no selection in that pane starts one, as before, and Shift still overrides a program's mouse reporting.
  - The rules are in `controllers::terminal_selection`, with tests.

## 0.2.0

- **Known limitation recorded: screen readers read nothing yet.** The Orca pass on a real desktop (#150) found no crash, but no speech either: Orca 50 rejects parts of the accessibility tree that egui 0.28's AccessKit exposes. `docs/user/limitations.md` now says so plainly instead of "not yet checked"; the fix is a toolkit upgrade, after the beta.

- **FTP and FTPS, step 3 of 3 (#162): the Remote files pane and the transfer queue use them.** A session set to FTPS or FTP is browsed, uploaded to and downloaded from over that protocol, with the same operations as SFTP: list, upload, download, rename, new folder, delete, copy and paste. FTP has no copy on the server, so copy goes through a private temporary file. Progress comes from the bytes moved.
  - **The password** is asked for on first open, offered to be remembered in the keyring under the session's FTP entry, and kept in memory for the run. A refused login forgets it and asks again, saying why.
  - **A refused FTPS certificate** opens a dialog with the reason and SHA-256 fingerprint, defaulting to Cancel. **Trust this certificate** saves exactly that fingerprint for that session's endpoint and reconnects. A revoked certificate can't be trusted.
  - **Identity everywhere:** the SFTP workspace's session list and Remote header show each session's protocol, login and endpoint, and plain FTP's warning.
  - **SSH-only behaviour stays SSH-only:** following the shell's folder, the host-key preflight and shared SSH connections apply to SFTP only.
  - **Consistent saving:** the saved protocol is now snake_case like the session kind (`"ftps"`); the capitalised spelling from step 1 still loads.

- **FTP and FTPS, step 2 of 3 (#162): the transport.** `src/ftp.rs` speaks FTP and FTPS in process through suppaftp on rustls, so the password goes from the keyring to the server and nowhere else: no argv, environment or process listing. suppaftp's `no-log` feature compiles its command tracing (which includes `PASS`) out of the build.
  - **Strict TLS by default:** FTPS verifies the certificate against the system CA store and the name against the host. The only exception is a certificate the user trusted for that session's endpoint, matched by SHA-256. Handshake signatures are still checked when pinned, and a revoked certificate is never offered for trust.
  - **Actionable refusals:** a refusal says why (self-signed or unknown issuer, wrong name, expired, not yet valid, revoked) and gives the fingerprint grouped as certificate viewers show it. Nothing, not even the login, is sent before verification.
  - **Bounded and cancellable:** timeouts on every connection; listings capped at 100,000 entries; names that could point an action elsewhere (`..`, `/`, control characters) dropped from listings; transfers cancellable.
  - **Nothing half-written:** a download lands beside its destination and is renamed into place only when complete, and a cancelled upload is removed from the server.
  - **Live fixture:** `tools/live-ftp-local.sh` runs six tests against a disposable vsftpd with a throwaway CA, now also in CI. The transport is wired into the Remote files pane in step 3.

- **FTP and FTPS, step 1 of 3 (#162): the setting and what it means.** SSH and SFTP sessions get a "Remote files over" choice in the session editor: SFTP (the default), FTPS or FTP.
  - **FTP's own login:** FTP and FTPS take their own host, port and login, falling back to the session's host and username. They never use its SSH port or credential; the FTP password gets a keyring reference of its own (`keyring://openxterm/<session>/ftp`), and no password field exists in `sessions.json`.
  - **Pinned certificates stay with their server:** a trusted FTPS certificate is dropped as soon as the endpoint's host, port or TLS mode changes.
  - **The pane names its identity:** Remote files shows the protocol, login and endpoint in use, e.g. `SFTP · tester@box:22`. Plain FTP carries a warning in the editor and in the pane.
  - **No silent fallback:** a session set to FTP or FTPS is never browsed over SFTP instead. Until the transport lands in the next step it says so; nothing else changes for existing sessions.

- **Release rehearsal, and two installer messages it found.** `tools/rehearse-release.sh [--build]` runs everything a tag sets off, without publishing: signing with a throwaway key, a local HTTPS stand-in for GitHub's release URLs (with their redirects), and the release's own `install.sh` installing, checking, reinstalling, uninstalling and refusing an unsigned release.
  - Before any release exists, GitHub answers "latest" with a 404, and `install.sh` said it "could not reach" GitHub. It now says no release is published yet, and keeps "could not reach" for real network failures.
  - A missing optional download no longer prints curl's "(22) … 404" before the installer explains it.
  - `docs/development/release-process.md` now covers the rehearsal and drops two stale claims: that installed users have no upgrade path, and that sign-release.sh signs only three files (it also signs the SBOM).

- **The menu bar and the tab menu from the keyboard** (#150 follow-up).
  - **Ctrl+Shift+M opens the menu bar**, and so does F10 when no terminal has the keys. Within it, Up/Down move through the items, Left/Right switch menus, Enter chooses and Escape closes. The menus had no keyboard route at all: F10 went to the shell. Inside a terminal F10 stays the program's, because mc and htop quit on it.
  - **The tab's right-click actions are in the Terminal menu and the command palette:** Set tab title, Duplicate tab, Close other tabs and Open session log.

- **Keyboard-only fixes from the #150 audit**: every core workflow was completed in the real app without the mouse: connect, browse and edit remote files, upload over a conflict, create/edit/delete sessions, start and stop a tunnel, find and change a setting, split and fill panes, switch tabs, and quit.
  - **Remote files actions without a key** (Upload, Download, New folder, Open terminal here, Home, Follow/Pin, and Upload edits / Done for files open for editing) are now in the command palette. Tab from the listing gave the keyboard back to the terminal, so these were mouse-only.
  - **Tab no longer leaves a confirmation dialog.** Past its last button it went to the window behind the dimmed background, and the next Tab landed anywhere; it now wraps round, as Shift+Tab does from the first.
  - **Dropdowns change with Up/Down** when focused. egui's dropdowns took no arrow keys: Down moved focus to the widget below, behind the open list, so no dropdown (bell, reduce motion, paste chords, fonts, profiles, authentication, ...) could be set from the keyboard.
  - **Settings search hands the keyboard to the group it found.** Focus was left nowhere visible, and Tab went off screen.
  - **Quick connect:** Ctrl+K selects the field's text, so a new query replaces the last (it used to append, giving "boxkb"); and a query that connected is cleared, instead of filtering the sessions list so a session saved afterwards seemed not to exist.
  - **The sessions list follows a rename saved in the editor.** Its cursor stayed on the old name, so Delete and Enter did nothing.
  - **A split tab's blank pane can be filled from the keyboard:** Ctrl+Shift+T, quick connect, the sessions list and the palette fill the focused blank pane instead of opening a tab beside the split.
  - "tunnel" in the palette now finds Tunneling (the entry said only Port Forwarding). The shortcuts guide documents Ctrl+Enter in the session editor, and the split chords as they behave (a new split tab).

- **Terminal and connection fixes from the #145 audit**: real programs were run against the disposable sshd, including vim, nano, less, htop, tmux, mc (with the mouse) and git's pager.
  - **Fixed: invalid UTF-8 swallowed the next byte.** A program writing raw Latin-1 (vim without a UTF-8 locale) had the escape after each such byte eaten, so `ESC[34m` appeared as the text "[34m", and a letter there vanished. Each broken sequence now shows one U+FFFD and nothing after it is lost.
  - **Fixed: Hangul sent as conjoining jamo spilled over the next cell.** It is now drawn as its precomposed syllable. Copy and search still return the jamo.
  - **Fixed: the terminal used one row fewer than fits.** The spare row showed old output above the screen: after `clear`, and above full-screen programs, which looked one row out of place. A full-screen program's view now never shows the shell's history.
  - **Fixed: shared SSH connections outlived a quit the system asked for.** SIGTERM, SIGHUP and SIGINT now quit like Quit does, closing them. Each OpenXterm keeps its connections in its own folder, so a second window's quit no longer cuts the first's. A connection left by a killed or crashed OpenXterm is ended at the next start instead of being reused.
  - **Fixed: the socket-path budget assumed an older OpenSSH.** A deep runtime folder could produce a control path that OpenSSH 10 failed to bind, ending the session; it now turns sharing off instead.
- **Small windows keep the terminal the largest thing on screen** (#149 audit). At the minimum window size (900×560) and 150% scale, the terminal was 20 columns × 5 lines: the host status bar wrapped onto five rows, the toolbar onto three, and the sidebar took half the width. Now it is 20 × 12:
  - **Host status bar:** a single line that shows the metrics that fit, in order, then "+N more" with the rest on hover.
  - **Sidebar:** capped at 35% of a small window, returning to its saved width when the window grows.
  - **Toolbar:** when down to icons, it drops the app name and Broadcast's label, and narrows the search field.
  - **Split tabs:** the toolbar allows for their extra controls, so Fullscreen no longer wraps onto its own row at 1920 pixels and 150%.
- **The split-pane chooser numbers its entries** as the tab strip does ("1. Local", "2. Local"); two local shells used to be listed as "Local" twice.
- **Fixed: after "Save mine beside it", the edit stayed marked unsent** (found in the #148 audit). Quitting then warned that saved work would be lost, and Upload edits only conflicted again. The edit now follows the side copy: the ● clears, further saves from the still-open editor upload to your own copy (checked for conflicts), and the original keeps the other person's change.
- **Tunnels (#147 audit)**:
  - **Exposed tunnels are not started at launch.** A tunnel that other computers could use is no longer started automatically, even when marked "Start when OpenXterm opens". It was exposed at every launch without anyone confirming it, for example after an import or an edit. It is now held back with a notice and started from Tunneling, where its exposure is confirmed.
  - **The status line shows the real bind.** A forward bound to every address said "listening on 127.0.0.1:…", the address it is probed at; it now says "listening on 0.0.0.0:…".
  - **Ctrl+Shift+Q works from Settings, Tunneling and other tool windows.** Pressed there it did nothing; it now closes the tool window and shows the quit confirmation.
  - **`tools/live-ssh-local.sh --serve`** keeps the disposable sshd running for testing the app by hand.
- **The live SSH tests run in CI** against a disposable OpenSSH server (#146):
  - **`tools/live-ssh-local.sh`:** starts an `ubuntu:24.04` sshd container with fresh host and user keys on a free local port, points `ssh` and `sftp` at it through PATH wrappers, runs all live tests (including the failed-login one, harmless against our own server), and removes everything afterwards. A new `Live SSH (disposable sshd)` CI job runs it.
  - **New ProxyJump test:** a command and an SFTP listing go through a jump host, and the server sees the connection arrive from the jump host.
  - **Steadier upload cut-off test:** it now cuts the connection when the upload is provably part-way (read from `/proc`), which works over a fast local link too.
- **Resilience (#151)**:
  - **Stalled networks:** the shared SSH connection and direct `sftp` runs now notice a peer that stops answering in about 45 s (`ServerAliveInterval=15`, unless the session sets its own keepalive). Measured against a live server: before this, a listing over a stalled network never returned.
  - **Scrollback memory:** each line is stored without its trailing blank cells. Fifty 200-column panes of ordinary shell output went from 354 MiB to 93 MiB.
  - **Transfer errors:** a transfer cut off by its connection dying now reads "Connection lost" instead of "sftp exited with signal: 13 (SIGPIPE)".
  - **New budgets:** memory after a 256 MiB flood, escape-storm throughput, the longest the window can wait on an erase-display storm (200×50 and 400×100), and 50 background panes.
  - **New live tests:** the shared connection dying before a listing, being killed mid-upload, and stalling. In each case the operation returns, nothing is left running, and the next operation reconnects.
- **Release integrity (#152)**:
  - **SBOM:** a CycloneDX SBOM is built in the release container, published with each release, and covered by the release signature.
  - **Signing default:** `tools/release-check.sh --artifacts` signs with the pinned release key by default, and accepts only a signature that verifies against the published key alone.
  - **Key expiry:** the check warns within 90 days of the key expiring, and fails once it has expired. `tools/sign-release.sh` refuses an expired key.
  - **Published fingerprint:** a test checks that `SECURITY.md` and the security guide publish the same fingerprint `install.sh` pins.
- **Help › Check for updates works for release installations** (#158):
  - **Check:** it runs the installed, verified `install.sh` off the UI thread, and shows the release it found or the installer's own error.
  - **Install:** progress follows the installer's download, verify and install steps. Cancel stops the installer and everything it started, and is offered only until files start being replaced.
  - **Success:** reported only on exit status 0 and an installer that says it updated.
  - **Blocking:** it will not start while a transfer is running or an edited remote file is unsent, and says which.
  - **Restart now:** checks the new binary runs, says what restarting will end, then saves and releases everything quitting would before switching to it.
  - **Launch check:** with "check on launch" turned on, the check also covers release installations.
- **Fixed: restarting into an update leaked processes.** It skipped what quitting does, which left tunnels, shared SSH connections and terminals' processes running and the workspace unsaved.
- **Fixed: the launch-time update chip appeared late.** It showed only after some unrelated input repainted the window.
- **Releases are signed, and `install.sh` requires it**:
  - **The key:** the OpenXterm release key (ed25519, `019C 6BBF AC90 8D91 1961  8BE0 36B3 490B 4493 6147`, the owner's key on GitHub) is built into `install.sh`.
  - **What the installer requires:** an `SHA256SUMS` signed by exactly that key, listing the tarball. An unsigned release is refused rather than installed checksum-only.
  - **The signing step:** `tools/sign-release.sh vX` runs after CI publishes. It checks the published files, signs `SHA256SUMS` (asking for the passphrase), verifies the signature against the published key, and uploads it.
  - **Where the fingerprint is published:** `SECURITY.md` and the security guide.
- **`openxterm --version` names the commit it was built from** on a second line (`commit 1a2b3c4d5e6f`, plus `(modified)` when the tree had changes). If the source has no git data, it reports `commit unknown` instead of failing the build. Help › About shows it, and `install.sh` records it in its install manifest.
- **An application icon**: an original terminal-prompt tile, as an SVG. It is installed by the `.deb`, the tarball and `install.sh` under `hicolor/scalable/apps`, so the desktop entry's `Icon=openxterm` finally resolves, and it is also used as the window icon.
- **An installer and updater for release tarballs** (#158):
  - **`install.sh`:** installs OpenXterm under `~/.local` without root, from a GitHub release or from files already downloaded. It is published beside the tarball and shipped inside it.
  - **Verification:** it checks the download (checksum, archive contents, binary architecture and version) before running or installing anything, and refuses machines OpenXterm cannot run on.
  - **Replacement:** the binary is swapped with a single rename and rolled back if the new one will not start.
  - **Signatures:** it verifies a signature against a pinned key once the project has one. Until then it reports, accurately, that only integrity was checked.
  - **Updating:** for such an installation, `openxterm --check-update` and `openxterm --update` run the installer copy that came inside the verified tarball.
  - **Fixed:** a release installation run from inside a git checkout is no longer mistaken for a source build.
- **Tag-triggered releases are built on the glibc floor.** `release-artifacts.yml` now builds the tarball and the `.deb` in an `ubuntu:24.04` container on any runner, then runs the clean-machine install test on Ubuntu 24.04 and Debian 13 before anything is uploaded. A release built on the self-hosted runner therefore no longer needs glibc 2.43. The two packaging jobs are now one job, `linux-packages`; the artifact names are unchanged.
- **Release builds on the glibc floor, and clean-machine install tests**:
  - **`tools/build-release-in-container.sh`** builds the tarball and the `.deb` in an `ubuntu:24.04` container, so the binary needs glibc 2.39 rather than the build machine's, then checks them.
  - **`tools/install-smoke.sh`** installs, upgrades, downgrades, launches (under Xvfb) and removes the `.deb`, and runs the tarball, in fresh Ubuntu 24.04 and Debian 13 containers.
  - **Fixed**: the `.deb` now depends on `libxcursor1` and `libxi6`. Without them the window could not open on a clean Debian 13.
  - **Fixed**: the `.deb`'s checksum file now names the bare file, so `sha256sum -c` works after download.
  - **Fixed**: the desktop entry now has one main category, so it is listed once in menus.
- **A user guide**, in `docs/user/`:
  - **Topics:** a quick start, SSH sessions, files and transfers, tunnels, X11 and Wayland, the security model, troubleshooting, known limitations, and supported platforms and dependencies.
  - **Accuracy:** every statement was checked against what the code does.
  - **Release check:** `tools/release-check.sh --artifacts` now refuses a binary that needs a newer glibc than the documented floor (2.39), which would not start on older supported distributions.
- **Performance budgets, measured.**
  - **The command:** `cargo run --release --example perf_budgets` measures startup, terminal output speed, screen layout, scrollback memory, keypress and search time, and the remote workflows (a 10,000-file listing, planning a 5,000-file copy, planning a 1,000-file paste). It fails if any is over its budget.
  - **Where:** `tools/release-check.sh` runs it, and the budgets and the input limits are documented in `docs/performance/performance-budgets.md`.
- **Hostile output and listings can no longer exhaust memory or hide a folder.**
  - **Endless OSC sequences:** an OSC string (a title, a clipboard write) is cut at 8 KiB. One that never ended used to grow without limit.
  - **Oversized sftp output:** `sftp` output is kept to 64 MiB per run, and a run past it fails instead of returning part of a listing.
  - **Hostile file names:** a remote file whose name holds a control character is left out of its listing. It used to make the whole folder fail to list.
  - **Tests:** cover an endless line, a flood of accent marks, giant titles and clipboard writes, 100,000 CSI parameters, oversized sftp output and control-character names.
- **Accents, emoji and wide characters, checked end to end.**
  - **Search:** scrollback search now finds text across wide (CJK) characters. "中文" was searched as "中", a hidden character, then "文", and never matched.
  - **Selection:** a selection that starts on the right half of a wide character now copies the character. It used to be dropped.
  - **Drawing:** a variation selector (as in ❤️) or a zero-width joiner is no longer drawn as a "missing glyph" box that pushed the next character aside.
  - **Tests:** new tests pin the column width of every kind of character (accents, CJK, Hangul jamo, skin tones, ZWJ families, flags) the way programs measure it, and check that copy, search and resizing give them back unchanged.
- **Live tests cover host-key and login failures.**
  - **Host keys:** against a real server, a changed host key is refused by OpenXterm's own pre-connect check and by `ssh`, and an unknown one is refused by `ssh` rather than trusted silently.
  - **Logins:** a key the server doesn't accept ends with the reason the app shows.
  - **Isolation:** the tests run `ssh` with their own temporary `known_hosts` and no config, so they never touch `~/.ssh`.
  - **Opt-in:** the one test that fails a login on purpose runs only with `OPENXTERM_LIVE_AUTH_FAILURE=1`, since servers with brute-force protection count it against your address.
- **A tunnel no longer outlives its session.** Deleting or renaming a session, or removing its last port forward, now stops its tunnel and says so in the status bar. Before, the `ssh` kept forwarding until OpenXterm quit, with no row left in Tunneling to stop it from, and a tunnel that was retrying kept retrying.
- **Live tests cover every kind of forward.** `tests/live_ssh.rs` now also checks a remote (`-R`) forward, with the server connecting back here, and a dynamic (`-D`) forward, as a SOCKS5 proxy through the server. After every tunnel's teardown it checks that no `ssh` process of the test's is left.
- **Checked at 1920×1080 at 100%, 150% and 200% UI scale, with three layout fixes.**
  - **Host status bar:** it used to break in the middle of a value ("26.1" at a line's end, "MiB/s" on the next). It now wraps between metrics.
  - **SFTP workspace:** the remote pane's toolbar wraps instead of cutting "Hidden files" off at the pane's edge.
  - **Home page:** the recent sessions sit centred under their heading.
- **Every menu action is in the command palette, and vice versa.** "Keyboard shortcuts", "Check for updates", moving tabs, switching panes and Next/Previous tab (now on any tab) were missing from the palette; the first two had no keyboard path at all. Settings is now one action (`Ctrl+,`) wherever it is offered, instead of a second "Go to: Settings" entry.
- **The SFTP workspace works from the keyboard.**
  - **Getting in:** the local and remote panes take the same keys as Remote files, and the workspace takes the keyboard whenever its tab is showing and nothing else holds it.
  - **Keys:** arrows, `Home`/`End`, `Enter` (open a folder, or edit a remote file), `Backspace` or `Alt+Up`, `F2` (remote), `Delete` (asks first), `F5` and `Escape`.
  - **Two panes:** `Tab` switches between them, and `Ctrl+Left`/`Ctrl+Right` pick one. The row the keys act on is outlined, and a dialog opened from the workspace gives the keys back to it.
- **The session editor and Settings work from the keyboard.**
  - **Session editor:**
    - It opens with the keyboard where the next answer goes: the connection-type tiles for a new session, Name when editing.
    - Arrow keys move along the tiles and `Enter` picks one; after that, its first field (Host for SSH) has the keyboard.
    - `Ctrl+Enter` saves and `Escape` cancels; either way the keyboard returns to where it was.
  - **Settings:**
    - `Ctrl+,` opens it with the keyboard in the search field.
    - `Up`/`Down` and `Enter` pick a result, and the page now scrolls to the setting found.
  - **Fixed:** the arrow keys could move focus from the editor's tiles to a button behind the window, where Enter pressed it. `Escape` in the command palette also closed the session editor underneath.
- **A manual accessibility checklist for releases**, in `docs/development/release-process.md`: a keyboard-only walk-through, a screen-reader smoke test with Orca, contrast and reduce motion.
- **Status no longer depends on telling colours apart, and icon buttons have names.**
  - **Tab status:** a shape as well as a colour, ● running, ⋯ new output, ⊗ exited.
  - **Tunnel status:** an icon and a word (up, connecting, down, stopped), where it was a coloured dot with the word only in a tooltip.
  - **Screen readers:** icon-only buttons now announce their names instead of nothing. That covers the Remote files toolbar, the main toolbar when its labels are hidden, the sidebar rail, and the small × and retry buttons.
- **Reduce motion.** A new setting, Settings › Terminal › Reduce motion, follows the desktop by default (GNOME's "animations" switch), or can be set on or off. With it on, the visual bell is a still border for a moment instead of a flash, blinking text stays lit, and interface animations jump to their end.
- **Every built-in theme now meets WCAG AA contrast.**
  - **Was failing:** egui's own Dark and Light and most named and imported themes fell short somewhere: weak text, selected text, links, error and warning colours.
  - **Fix:** text colours are moved just far enough to reach 4.5:1 (3:1 for the focus ring) on the surfaces they sit on. Backgrounds and accents keep their look.
  - **Kept in check:** a test holds every built-in theme to this. The rules are in `docs/design/accessibility.md`.
- **The Sessions list works from the keyboard.** `Down` from quick connect (`Ctrl+K`) moves into the list. `Up`/`Down`/`Home`/`End` move through the visible sessions, skipping collapsed groups, and scroll them into view. `Enter` connects, `F2` renames, `Alt+Enter` opens the session's settings, and `Delete` asks first. `Escape` clears the selection, and a second returns to the terminal. While the session editor is open, the lists leave its keys alone, so `Escape` closes it.
- **Confirmation dialogs work from the keyboard, and deleting a saved session asks first.**
  - **Focus:** each dialog takes the keyboard when it opens: quit, risky paste, delete remote files, delete local file, a file changed on the server, delete saved session. Enter answers with the focused button and Tab moves between buttons. Escape cancels without also reaching the listing or terminal behind it. Afterwards the keyboard goes back to the terminal or Remote files listing it came from.
  - **Safe defaults:** an answer that cannot be undone is never the default. Delete dialogs, the server-change dialog and the paste warning open on Cancel; quit, asked for by name, opens on Quit.
  - **Fixed:** the quit dialog re-took focus on Quit every frame, so Tab could never reach Cancel. The paste warning left the keyboard with the terminal, so an Enter could reach the shell behind it, and it ignored Escape. Deleting a saved session from its menu, or from the SSH Sessions page, removed it on the first click with no confirmation.
- **No empty edit folders left in /tmp after a crash.** The private folder that holds files opened for editing is removed on every normal quit, but a crash, `kill -9` or the desktop session ending skipped that. The folder is now named with the process id (`openxterm-edits-<pid>-<random>`), and each start removes the empty ones whose process has ended. A folder that still holds files is kept, since it may hold edits that were never uploaded.
- **Remote files works from the keyboard.**
  - **Getting there:** `Ctrl+Shift+O` shows Remote files and gives its listing the keyboard; it is also in the View menu and the command palette. The row the keys act on is outlined.
  - **In the listing:** `Up`/`Down` move (with `Shift` to extend the selection) and scroll the row into view, `Home`/`End` jump to the ends, `Enter` opens a folder or edits a file, `Backspace` or `Alt+Up` goes to the parent, and `F5` refreshes. `F2`, `Delete`, `Ctrl+A` and `Ctrl+C`/`X`/`V` work as before. `Escape` clears the selection, and a second `Escape` returns the keyboard to the terminal without losing the next key typed.
  - **Fixed along the way:** `Enter` in quick connect did nothing, because the field had already let go of focus on that frame; it now opens the match, and the `Enter` no longer also reaches the new session's shell. The `Escape` that closes a delete confirmation no longer also clears the selection behind it. Ending an inline rename with `Enter` or `Escape` leaves the keyboard with the listing, where it used to go to nothing (and so the shell).
- **File listings show the columns that fit.** The Remote files sidebar used to draw all five columns in about 240 points, so Type and Modified ran off the edge. Every listing now drops columns as it narrows: Permissions first, then Type, then Modified, then Size; the name always stays. The default sidebar shows Name and Size, widening it adds Modified and then Type, and a hidden column's value is still on the row's hover card.
- **A broken sessions file no longer floods the status bar.** When the saved-sessions file cannot be read, the bar shows a short "Saved sessions unavailable" in the theme's error colour, instead of the whole parse error in fixed light red. Hovering it explains that the file is left untouched and gives the full error.
- **Show differences no longer looks like a failure.** In the dialog for a file changed on the server, the diff tab used to end with "Session stopped (exit code 1)", which is just how `diff` says the files differ. It now ends with "Comparison finished: the files differ" (or "no differences"), the status bar says the same, and R offers to run the comparison again. A diff that could not run (exit code 2 or more) is still reported as a failure.
- **Double-click a remote file to edit it.**
  - **Opening:** double-clicking a file in Remote files or the SFTP workspace opens a private local copy in your editor, as the Edit menu item already did. Folders and links still open as folders.
  - **Saving:** once you save in the editor, the status bar says "Saved <name>, not uploaded yet" and the file's Upload edits button is marked with ●, until the save is uploaded. Nothing is uploaded on its own; Upload edits still checks the server copy first and asks before overwriting a change made there.
- **Live tests cover Remote files' Copy, Cut and Paste.** `tests/live_ssh.rs` now copies a file and a folder on a real server, moves a folder, and checks that a folder copy onto an existing name stops before writing and that a folder copy into itself is refused.
- **Copy, Cut and Paste in Remote files.**
  - **Where:** in the sidebar toolbar, the right-click menus, and the keyboard (Ctrl+C, Ctrl+X, Ctrl+V while the listing has focus).
  - **Copies stay on the server:** the bytes never travel through your machine. A file is copied with sftp's own copy; a folder is copied by making its folders and then copying each file.
  - **Cut + Paste moves.**
  - **Nothing is overwritten:** pasting where a name is taken creates `report copy.txt`, `report copy 2.txt` and so on. A folder is never pasted inside itself.
  - **Same session only:** a copy pastes only into the session it came from, and editing or removing that session clears it.
  - Copy and Cut also put the paths on the clipboard as text, ready to paste into a shell.

- **Failed transfers stay visible in the Remote files sidebar.**
  - **Before:** a failed upload or download disappeared from the sidebar, and only a status-bar line said what happened.
  - **Now:** it stays under the listing with a short reason, such as "Permission denied", "Not found" or "No space left on the destination". The full message from `sftp` shows on hover.
  - **Retry and Dismiss:** Retry runs the transfer again and replaces the failed row. Dismiss clears it.

- **File listings explain themselves, and links open as folders.**
  - **Hover card:** resting the pointer on a row in any file listing shows the details the narrow columns cut off. That is the exact size in bytes, the date and time modified, and the permissions as `ls` shows them (`rwxr-xr-x (755)`) with what they allow for owner, group and others ("open" for a folder, "run" for a file). Files older than about six months show the date alone, because the server does not report a time for them.
  - **Links open:** double-clicking a link in the remote listing opens it as a folder, so a link to a folder (such as `downloads -> /data/downloads`) can be browsed. A link to a file, or a broken link, now reads "not a folder" instead of appearing as a folder that contains only itself.
  - **Readable errors:** in the Remote files sidebar, a listing error now wraps below the listing instead of running off the pane's edge.

- **The Remote files sidebar has a toolbar, and opens terminals in folders.**
  - **Toolbar:** Up, Home, Refresh, Upload…, Download, New folder, Rename, Delete and Open terminal here, each with a tooltip. Buttons that cannot act on the current selection are greyed out, not hidden.
  - **Upload…** uses the desktop's own file picker. Files go to the folder that was showing when the picker opened; if the browser moved meanwhile, nothing is sent and you are told why.
  - **Open terminal here** opens a new SSH tab in the selected folder, or in the folder being shown. It is also in a folder's right-click menu. The folder name is quoted, so spaces, quotes and `$` are safe, and the tab shares the session's existing connection.
  - **Follow / Pinned:** a switch shows and sets whether the listing follows the terminal's `cd` or stays where you browse. Switching to Follow catches up with the shell at once.
  - **Following works on shared hosts.** It failed silently on hosts that hide other users' processes (`/proc` mounted with `hidepid`).
  - **Folder name dialogs focus their name field,** so the name can be typed at once.

- **The Remote files pane comes back when you return to a remote tab.** Focusing a local tab, such as a shell or the editor a remote file opened in, moves the sidebar to Sessions, because there are no remote files to show. That move used to stick. Back on the remote tab, the sidebar now returns to Remote files, unless you picked another mode yourself in the meantime. The automatic move also no longer reopens a sidebar you had collapsed.

- **Changing a session no longer throws away a file you are editing on it.** Saving, renaming or deleting a saved session, or changing settings that apply to all sessions, used to silently delete the local copy of any file open for editing on that session, unsaved changes included. Copies with changes you haven't uploaded are now moved, still private, to your Downloads folder as `name.mine-<stamp>.ext`, and a warning says where. The changed session may now point at a different host, so they are not offered for upload there. Copies with no changes are discarded as before. That warning, and any other the change raises, now stays on screen instead of being cleared by the save that caused it.

- **Remote file times are correct in every timezone.** OpenSSH's `sftp` prints listing times in this computer's local time, but OpenXterm read them as UTC. Recent files therefore showed as hours old: a file saved a moment ago read "5h ago" in US Central time. Times are now read in the local timezone, daylight saving included.

- **Editing a remote file can no longer silently overwrite someone else's change.**
  - **Conflict check.** Upload edits first fetches the server's current copy and compares it, byte for byte, with the copy you opened. If it's unchanged, your version is uploaded. If someone changed it in the meantime, nothing is written. A dialog offers Show differences (a `diff -u` of theirs against yours in a new tab), Save mine beside it (`name.mine-YYYYMMDD-HHMMSS.ext` next to theirs), Overwrite theirs, or Cancel. If the file was deleted on the server, the dialog offers Upload anyway or Cancel.
  - **Your edited copy is never deleted by a failure.** A failed or cancelled check or upload no longer removes it, which the old cleanup path could do.
  - **Quitting** with an edited file you haven't uploaded now says so, first in the list.
  - **Edit from the sidebar.** Right-clicking a file in the Remote files sidebar offers Edit, and the "Files open for editing" strip with Upload edits and Done appears there as well. Its buttons now come before the path, so a long path no longer pushes them out of view.
  - **Status bar messages** are coloured by severity: "Uploaded …" no longer appears in error red. They're also cut to the space available, so they no longer run under the terminal-size readout.

- **Background SSH no longer signs in on its own or fights the terminal for its ports.** All three problems were found by watching processes against a live server.
  - **Host status bar.** It ran a full, separate SSH login every five seconds, each one also requesting the session's port forwards, and kept doing so after the session ended. It now reuses the session's shared connection, requests no forwards, and stops when the session ends. The bar then reads "*session* · disconnected".
  - **Port forwards on connect.** The file browser's shared connection carried the session's port forwards. Opening a session could start it at the same moment as the terminal, and if it won, the terminal's forwards failed with "Address already in use" and the terminal fell back to a separate login. That connection now carries no forwards, agent or X11, and the browser does not start one while a terminal on the session is running.
  - **Remote files after a session ends.** The pane says the session has ended and stops listing files, so nothing signs in again behind your back. Restart session reconnects in the same tab. Browse anyway lists the files again.

- **Quitting is a real command, and asks first when it would disconnect you.**
  - **Quit.** Terminal > Quit, Ctrl+Shift+Q, the tab menu and the window's close button now all quit the same way.
  - **Confirmation.** If remote sessions, tunnels or file transfers are still running, OpenXterm lists what will end and waits for Quit (Enter) or Cancel (Escape). With only local shells open it quits at once. Turn the question off with "Don't ask again" or under Settings > General > Quitting.
  - **Menus keep their shape.** Actions that need a terminal stay in place, greyed out, instead of disappearing. Keyboard shortcuts are right-aligned beside each item.
  - **Sessions menu.** It starts with New session…, Quick connect (Ctrl+K) and Manage sessions…, and lists at most 12 saved sessions before pointing to the Sessions view.
  - **About.** Help > About shows the version, license and project link. The tab strip's "+ > New session…" now opens the new-session dialog instead of the Sessions view.

- **For contributors: CI can run on your own machine, and pushes are checked first.** Setting the repository variable `OPENXTERM_RUNNER` to `openxterm-local` sends every workflow job to a self-hosted runner, which uses no GitHub Actions minutes. Steps that would change the machine outside the runner's own folder (`sudo` cleanup, `apt` installs, installing the built package) only run on GitHub's servers. Clearing the variable switches back to GitHub's runners. A pre-push hook (`tools/git-hooks/pre-push`) runs format, lint, dependency policy and secret scan in about ten seconds. See `docs/development/self-hosted-runner.md`.

- **Installs made with `cargo install --git` update themselves.** `openxterm --check-update` reports whether the branch you installed from has a newer commit than the one installed. `openxterm --update` installs it, running the same `cargo install --git … --locked` command you installed with. Help > Check for updates does the same from the window, then offers to restart into the new build. Only the repository and branch cargo recorded are used, and the check never prompts for credentials.

- **Release checks run locally, and packages carry every font license.**
  - **One command decides whether a commit is releasable.** `tools/release-check.sh` runs format, lint and tests, a dependency policy check (no open security advisories, permissive licenses only, crates.io sources only, set in `deny.toml`) and a secret scan of the whole git history. Every check runs even after one fails, and a summary lists them all at the end.
  - **Release files.** With `--artifacts` it also builds the tarball and deb, writes a CycloneDX SBOM and a `SHA256SUMS` covering all three, and signs that file with GnuPG when given a key. `docs/development/release-process.md` explains how to verify a release. None of this depends on GitHub Actions.
  - **Font licenses.** The tarball and deb now include the licenses of the fonts egui builds into the binary (Ubuntu, Noto Emoji, Hack and the emoji icon font), which they were missing.

- **For contributors: a live test suite against a real SSH server.** `tests/live_ssh.rs` runs OpenXterm's terminal, SFTP, shared-connection and tunnel code against a server you name (`OPENXTERM_LIVE_HOST`), working only inside a temporary folder it removes afterwards. See `docs/development/live-ssh-tests.md`.

- **Tunnels: clearer controls and status, and a warning before other computers can use one.**
  - **One card per session.** Each session with forwards shows a status light, Start or Stop, Restart, Open terminal, and *Start when OpenXterm opens*. The controls come first, so a long error can no longer push Stop out of the window. The window also opens wide enough to show everything.
  - **Per-forward status.** Each forward shows whether it is listening, and where. A new tunnel shows *connecting…* for its first few seconds rather than reporting a port another program already holds as its own. A remote forward shows *accepted by the server* once the tunnel stays up. A listener is looked for on the address the forward binds, not always on 127.0.0.1.
  - **Errors that say what to fix.** A failed tunnel reports the cause, such as *port 18080 on this computer is already in use by another program*, instead of ssh's closing *Could not request local forwarding*.
  - **Restart to apply.** Changing a running tunnel's session says so on its card, and a forward added since it started is marked *restart to apply* rather than shown as failed. Restart closes the connection and reopens it with the current settings.
  - **Exposed forwards are explicit.** A forward line can now name its listening address, as in `local 0.0.0.0:8080 db 5432` or `dynamic [::1]:1080`. Without one it listens on 127.0.0.1, this computer only. Editing a session used to rewrite any other saved address to 127.0.0.1 without saying so; it is now kept. A forward other computers could use is explained under the session's forwards field and on its tunnel card, and starting it asks first.

- **Session logs keep the whole session and show where each one starts and ends.**
  - **Nothing is lost at the end.** A host's log used to get only the lines that scrolled off the top of the terminal, so a short session, or the last screenful of a long one, never reached the file. When a session ends its final screen is now written too. A session that ends inside a full-screen program such as `top` logs the shell screen beneath it.
  - **Start and end lines.** Each session is framed by a line with its name and the local time, offset from UTC included, such as `=== remote | connected 2026-10-27 19:39:43 -05:00 ===`, so one connection no longer runs straight into the next in the host's file.
  - **Open the logs from the app.** A tab's right-click menu has *Open session log*, and *Session history on disk* in Settings has an *Open folder* button beside the log location.

- **SSH connections close as soon as OpenXterm exits.** The connection a session's terminal and file pane share used to stay open for 90 seconds after the last window closed, so reopening was instant. On exit OpenXterm now tells each shared connection to stop: an idle one closes at once, and nothing logged in is left behind. Reopening a session after quitting logs in afresh. A session still running over the connection from another OpenXterm window is allowed to finish rather than being cut off.

- **Drag remote files out of the window to download them, and click empty space to deselect.**
  - **Drag out to download.** Drag entries from the remote files pane past the edge of the window and let go: the desktop's own folder picker opens, and the files download to the folder you choose. Download in the side panel's right-click menu asks the same way, since there is no local pane beside it. Without a desktop portal to ask, the files go to the local pane's folder, and a notice says so.
  - **Deselect.** A click on the empty space under the side panel's listing clears the selection. Right-clicking there offers New folder.
  - **One download conflict at a time.** When several downloads clash with existing names, the first asks whether to overwrite or rename; the rest download under a free name instead of replacing that question.
  - **Terminal folder button removed.** It could not find the terminal's folder on every server.

- **Side file panel: multi-select, rename in place, and dropped folders that show at once.**
  - **Multi-select.** Ctrl+click adds or removes an entry, Shift+click selects a range, and Ctrl+A selects everything. Dragging any selected entry onto a folder moves the whole selection. Delete asks once for all of them, and the right-click menu offers to download or delete them all.
  - **Rename in place.** Press F2, click the selected entry again, or choose Rename from its menu, and the name becomes editable right in the listing. The part before the extension starts selected. Enter or clicking elsewhere saves; Escape cancels.
  - **Following the terminal is now a setting.** The *Follow terminal* checkbox is gone from the pane. Following the terminal automatically is still available in Settings, but is now off by default.
  - **Dropped folders show at once.** A folder dropped onto the remote pane appears in the listing as soon as its upload starts. If the upload fails or is cancelled, the folder is listed again to show what actually arrived.
  - **Settings scroll bar.** The Settings window's scroll bar sits beside the groups instead of over their right border.

- **Folder uploads show progress, follow terminal keeps following, and folders open on double-click in the sidebar.**
  - **Folder upload progress.** A folder dropped onto the remote files pane now shows a percentage. Before the upload starts, the folder's total size is added up; the progress is then the files already sent plus how far sftp has read into the current one.
  - **Follow terminal.** The remote files pane now moves whenever the shell changes directory. Before, clicking anything in the pane stopped following until the checkbox was ticked again, so following was nearly always off. Browsing in the pane now holds it only until the next `cd`. The local pane follows by the same rule.
  - **Opening folders.** In the sidebar file panes, one click selects a folder and a double click opens it, so a folder can be deleted with Delete or renamed with F2. Settings › General › Remote files pane › *Open folders with a single click* brings back the old behaviour.
  - **No more leaked SSH connections.** Opening a session could leave behind a background `ssh` that held a second connection to the host for as long as the machine stayed up. It happened when the terminal and the file browser both tried to become the shared connection at the same moment, about once per launch. The browser's attempt now ends itself when it loses, and never insists on being the master.
  - **Settings layout.** Every settings group spans the full window width instead of ending where its text does. The window opens wider, and the snippet form wraps instead of running off its edge.

- **File uploads show progress, finished transfers show up at once, and drops between folders land in a folder.**
  - **Progress.** The files sidebar lists each running transfer with a progress bar and a cancel button. Uploads now report progress, read from how far sftp has read the local file, so a large upload no longer looks idle until it suddenly finishes.
  - **Immediate listing update.** When an upload or a move finishes, the remote listing shows the change straight away. The listing that confirms it still follows, but over a slow link it used to leave the new file missing for a few seconds.
  - **Drops between folders.** A file manager drop or a row drag that lands in the gap between two folder rows now goes into the nearer folder, not the folder on screen.
  - **Dropped folders.** A folder dropped from the file manager is uploaded with everything in it.

- **Drop outlines appear on Wayland desktops, and remote files can be dragged onto a folder.**
  - **Outline during a drag.** When a Wayland app such as Files drags over OpenXterm through XWayland, the X pointer doesn't move until the drop, so the drop outline never appeared. OpenXterm now reads the position from the drag's own messages.
  - **Dragging rows.** Pressing and dragging in a file listing used to scroll it; now it picks up the row. Drop a row from the files sidebar or the SFTP workspace's remote listing onto a folder row in the same listing to move it there. The move never replaces an existing entry with the same name. The mouse wheel and the scroll bar still scroll.
  - **Clipped outlines.** The hover frame and the drop outlines are now drawn just inside the listing's edge, so their left edge is no longer clipped.

- **Dropped files can go into a subfolder.** While files from the file manager are dragged over a remote listing (the files sidebar or the SFTP workspace), a thin outline shows where they'll go. Over a folder's row, that row is outlined and the files are uploaded into that folder. Anywhere else in the listing, the whole listing is outlined and they go into the folder on screen. The "Drop files to upload into …" hint names the same folder. The window system doesn't report the pointer during a drag, so OpenXterm asks the X server for it; under native Wayland, where it can't, a drop goes into the folder on screen as before.

- **Dragging files from the file manager works on Wayland desktops.** The windowing library OpenXterm uses delivers dropped files only under X11, so in a Wayland session nothing dropped onto the file panes arrived. On a Wayland desktop OpenXterm now opens through XWayland by default. **Settings > General > Window system** switches to native Wayland, for sharper text at fractional scaling, at the cost of drag-and-drop. `OPENXTERM_BACKEND=wayland` or `x11` overrides the setting for one run. Shells started in OpenXterm still see your Wayland session (`WAYLAND_DISPLAY` is untouched).

- **Settings, Keyboard shortcuts and the tool windows open as their own desktop windows.** They were drawn inside the main window, so they couldn't be moved beside it or onto another screen. Now the window manager places them like any other window. Each closes with its close button or Escape. If a desktop can't open a second window, they fall back to drawing inside the main one.

- **Selecting text starts where you click.** egui places each glyph on a whole pixel, so text drawn at, say, 8.43 px a character actually advances 8 px, while clicks were mapped to columns 8.43 px wide. Further along a line, a selection began a character or two left of the click. Cells are now measured as drawn. Glyphs from fallback fonts (CJK, symbols, prompt icons) are also kept to exactly their cells, so the text after them stays where the mouse expects it.

- **Windows over the terminal keep the mouse to themselves.** Dragging Settings or the shortcuts list around selected terminal text underneath, and the wheel inside them scrolled the terminal.

- **Ctrl+Tab no longer walks through the menu bar.** egui moves keyboard focus on Tab whatever modifiers are held, so the tab-switching chord also stepped through Terminal, Sessions, View and the rest. It's now taken out before egui sees it.

- **A tool or session started from a pop-over comes into view.** Running ping, traceroute or a port check from Network Tools, or connecting from Manage sessions, opened its tab behind the pop-over, which stayed open over the result. The pop-over now closes when it opens a tab.

- **Session folders nest.** A folder such as *Production/Databases*, the form MobaXterm's subfolders import as, sat beside *Production* in the sidebar as a separate group. It now sits inside it, as a tree, and a parent folder that holds only subfolders still gets a header. Collapsing a folder hides everything inside it. Folder colours, locks and collapsed state are unchanged, since they're still keyed by the full path.

- **RDP sessions work with FreeRDP 3.** Current Ubuntu, Debian and Fedora ship FreeRDP 3, whose clients are `xfreerdp3` and `sdl-freerdp3`; OpenXterm only looked for FreeRDP 2's `xfreerdp` and said no RDP client was installed. VNC sessions also find TigerVNC as `xtigervncviewer` (its name on Debian and Ubuntu) and `gvncviewer`.

- **File listings show finished transfers.** A downloaded file didn't appear in the local pane, and an uploaded one didn't appear in the remote pane, until the pane was refreshed by hand. Each pane was refreshed when a transfer started, before the file existed, and the remote pane's refresh did nothing at all. Both now update when the transfer finishes.

- **The remote files sidebar's Follow button is reachable.** After browsing away from the terminal's folder, the button that jumps back sat past the narrow sidebar's edge. The row now wraps.

- **Help > Keyboard shortcuts** lists every shortcut and mouse chord in one window.

- **Terminal > Save terminal text… and Print terminal text** in the Terminal menu (also in the command palette). They were only reachable from the toolbar's Copy screen menu.

- **Escape that closes a window no longer reaches the shell.** Closing Settings, the shortcuts list or any other pop-over with Escape also sent it to the terminal, eating the next letter typed, as menus did before.

- **Middle-click pastes the selection, the Linux way.** Selecting text in a terminal now also sets the primary selection, so it can be middle-clicked into any other program. Middle-clicking in a terminal pastes whatever was last selected anywhere, a browser for example, with no copy needed. Right-click still pastes the clipboard, and Shift+right-click still opens the pane menu. Before, middle-click did nothing with the default setting, and with the middle-click setting it pasted the clipboard rather than the selection. Where the desktop offers no primary selection, middle-click pastes the clipboard.

- **Leaving the quick-connect box with Escape no longer eats the next letter typed in the terminal.** The Escape reached the shell as well, the same problem fixed for menus, and a paste right after it showed `[200~` around the text.

- **Alt shortcuts in the shell work.** Alt+b moved back a word *and* typed a `b`, and Alt+. (bash's "last argument") typed a plain dot. An Alt chord now sends Escape followed by the character, as xterm does, for letters, digits and punctuation, with Shift kept (Alt+Shift+b sends `ESC B`). AltGr characters on European layouts are unaffected.

- **Closing a menu with Escape no longer eats the next letter you type.** The Escape went to the shell as well as closing the menu, and the shell read it as the start of an Alt chord with the next key, so `echo` arrived as `cho`. While a menu, context menu or dropdown is open, Escape now only closes it. Programs still get Escape as usual.

- **The Files workspace tidied up.** It was headed with the description of whichever section had been opened last (Settings, typically). A deep local folder made the local pane wider than its half of the window, so the **Edit locally** button sat under the remote pane. The path is now shortened to fit, with the full path on hover, and the buttons wrap. **Edit locally**'s pencil icon, which showed as an empty box, draws.

- **The Settings window fits on screen.** A long configuration path under *Configuration files* widened the window past both edges of the main window, cutting off the start of every line in Settings. Paths are now shortened to fit, with the full path on hover and behind **Copy**, and pop-over windows never grow larger than the main window.

- **Fast output costs less CPU.** A line scrolling off the screen reuses the row that left scrollback instead of allocating a new one, and plain ASCII skips the Unicode width lookup. The parser handles short-line floods (`seq`, logs) about a quarter faster. End to end, OpenXterm takes in 21 MB of `seq` output in about 1.6 s, against 1.3 s for the kernel's pty alone.

- **Tabs are numbered** (*1. user@host*, *2. user@host*), so two shells on the same machine can be told apart, and the number is the one Alt+1…9 jumps to.

- **Authentication and X11 forwarding are menus in the session form.** They were text boxes where you had to type `agent`, `identity`, `password`, `off`, `untrusted` or `trusted`. The jump host's user and port boxes also no longer run past the edge of the dialog.

- **Security: a session's host or username can no longer run a command.** A username such as `-oProxyCommand=…` reached ssh as an option, and ssh ran the proxy command on connect. A shared or imported session file (a MobaXterm export, say) could carry one. Every ssh and sftp command line now ends its options with `--` before the host, and a host or username that starts with `-` or holds control characters is refused when the session is saved or opened.

- **An SSH session needs only a host.** The username is optional, as in ssh itself. Left blank, ssh uses the `User` from `~/.ssh/config` or your login name. A session saved without a name is named after its host.

- **Opening or saving in the session wizard no longer says "Edit cancelled".**

- **Ctrl+Tab and Ctrl+Shift+Tab switch tabs**, as Ctrl+PageDown and Ctrl+PageUp already did. Plain Tab still goes to the shell for completion.

- **Narrow windows lay out cleanly.** In a narrow window the status line ran into the terminal size on its right, and an empty split pane's hint spilled into the next pane. The size and UI scale now keep their place and the status text is shortened to fit, and the hint wraps inside its pane.

- **OpenXterm can save its files when a system folder in the path is a link.** OpenXterm writes its files without following links in the path, so a planted link can't redirect a write. That also refused links only an administrator can make, such as `/home` pointing at another disk or at `/var/home` (as on Fedora Silverblue), so a home folder reached through one couldn't hold sessions, settings or the workspace. A link is now followed only when root alone controls it: it's owned by root and sits in a root-owned folder nobody else can write to. Links anywhere else, including in your own folders and in shared folders such as `/tmp`, are still refused.

- **A finished session offers what to do next.** When a shell or connection ends, the pane now says so, with the exit code when it is not zero (ssh's 255 means the connection dropped), and offers three choices. **Return** closes the tab, **R** starts the same session again in the same tab, and **S** saves the terminal's text to a file. A saved session restarts through its normal launch, so edits made since and the host key check both apply; any other tab reruns its command. Other keys are ignored instead of going nowhere. The status bar no longer reports an ordinary exit as an error.

- **Closing the tab you're on shows its neighbour.** It used to drop you on the Home page whenever other tabs were open. Now the tab that slides into its place is shown, or the one before it if it was last. Home appears only when no tabs are left.

- **Saved terminal text is private.** **Save terminal text** (and **S** at the end of a session) now writes the file readable only by you, like the rest of OpenXterm's files, since a session's output can include anything it printed.

- **The mouse wheel scrolls the terminal by whole lines.** Scrollback used to move by pixels and could stop with a line cut in half at the top of the pane. It now moves in whole lines, the same distance per notch as before. Small trackpad steps add up to a line instead of being lost.

- **Ctrl+C interrupts even when pressed quickly.** Whether Ctrl was held was read when the frame was drawn, not when C went down. A Ctrl+C pressed and let go within one frame (a quick tap while the app was busy, or one delivered all at once by a remote desktop or `xdotool`) ended the frame with nothing held, and the interrupt was lost. The chord is now read from the moment the key went down. The same applies to Ctrl+X, Ctrl+V and the Ctrl+Shift copy and paste chords.

- **Chinese, Japanese and Korean text draws instead of empty boxes.** File names, commit authors and messages in CJK used to draw as empty boxes even with CJK fonts installed. OpenXterm now falls back to an installed CJK font (Noto Sans Mono CJK, Droid Sans Fallback or WenQuanYi Micro Hei), and to Unifont Upper for emoji, behind the terminal font, so only glyphs it lacks come from them. Wide characters still take exactly two columns. Colour emoji fonts are bitmaps, which the renderer can't draw, so emoji show in Unifont's plain style where it's installed.

- **An idle window does less work.** The every-two-seconds workspace check was woken a millisecond or so early, treated that as "not yet" and asked to be woken again a moment later, four or five times in a row. An early wake now counts as on time. With a terminal open and nothing happening, CPU use under a software renderer fell from about a quarter of a core to a tenth.

- **Imported MobaXterm sessions keep their terminal look.** A session whose font size or colours were changed in MobaXterm, for example green on black, now imports pointing at a terminal profile with that look. Each distinct look becomes one profile and one colour scheme (named like *MobaXterm #00ff00 on #000000*), shared by every session that used it, and importing again reuses it instead of making copies. Sessions left at MobaXterm's default grey keep OpenXterm's own appearance. Font families aren't carried over, since MobaXterm's are Windows fonts.

- **The file browser follows `cd` on hosts whose shell doesn't report its folder.** A stock `sh`, BusyBox, an appliance shell or a `sudo -i` root shell never says where it is, so the remote files pane used to stay put. After you press Enter, OpenXterm now reads the shell's folder from the remote `/proc` over the session's existing connection, without guessing which shell is the session's. Every shell on that connection belongs to one `sshd` process, so it knows exactly which shells are yours, and each tab carries a marker (`LC_OPENXTERM_TAB`) to tell tabs to the same host apart. Where a server doesn't accept the marker, the terminal you just typed in wins. A shell that already reports its folder (OSC 7) is never probed. A probe takes about a tenth of a second and runs only after Enter, never on a timer.

- **Following the terminal moves the remote browser again.** The remote browser lists folders in the background, and the step that should have moved it when the terminal changed folder did nothing, so the pane only followed at the moment it first connected. The **Follow** button that jumps back to the terminal's folder had the same problem. Both now move it.

- **Alt+1…9 no longer type the digit into the tab they switch to.**

- **Sessions can go back to MobaXterm.** **Export for MobaXterm**, beside the MobaXterm import in SSH Sessions, writes the saved sessions to a `.mxtsessions` file that MobaXterm's *Import sessions from file* reads. SSH (host, port, user, key, compression, command on connect, jump host), Telnet, rsh, RDP, VNC, SFTP and serial sessions go across, and folders become MobaXterm folders. An SSH line comes out byte for byte as MobaXterm writes it for the same settings, and a session's X11 forwarding stays as it was set here instead of MobaXterm's default of on. Port forwards, agent forwarding, tags and colours have no place in a MobaXterm session line and stay behind. Local shells and raw sockets are named as not exported. No passwords are written.

- **MobaXterm sessions that use a saved credential get a real username.** MobaXterm writes `[name]` in the user field to mean "the saved credential *name*", and the importer was keeping the brackets, so ssh tried to log in as `[name]`. Importing a full `MobaXterm.ini` now takes the username from its `[Credentials]` section (the encrypted password beside it is never read). A `.mxtsessions` export doesn't include credentials, so those sessions use your local username and the import names them so you can check.

- **A risky paste is shown before it is sent.** Text copied from a web page can carry a hidden command and a newline. A shell without bracketed paste runs each pasted line as it arrives, so the paste can run before you have seen it. OpenXterm now stops and shows the text first in two cases:
  - several lines going into a program that has not turned on bracketed paste;
  - text with invisible characters (control characters such as an escape, or Unicode direction overrides), whatever the paste mode.

  Invisible characters are spelled out (`^[`, `<U+202E>`), lines are never wrapped, and **Paste** or **Cancel** decides. The check covers the paste chord, mouse paste, and broadcast paste into a split. A single line, even with its trailing newline, goes straight through, as does a multi-line paste into bash or zsh, which hold it for editing. It can be turned off under **Settings > Copy and paste > Paste safety**, or with *Don't ask again* in the dialog. It is a paste prompt aimed at the paste that is actually dangerous, not at every multi-line one.

- **Tunnels can start with OpenXterm.** Tick **At launch** next to a session in the Tunneling window — or *start these as a tunnel when OpenXterm launches* under its port forwards in the session form — and its forwards come up by themselves every time OpenXterm starts, reconnecting as before (MobaSSHTunnel's *Autostart*). Only SSH sessions that still have forwards can be marked.

- **A tunnel no longer outlives OpenXterm.** Tunnels were closed on a normal quit, but if OpenXterm was killed, crashed, or went with a logout, their `ssh` kept forwarding with nothing left to show or stop it. The kernel now ends them along with OpenXterm.

- **An SSH session can run a command when it connects.** The SSH session form has a **Command** — `htop`, `tmux attach`, `tail -f /var/log/syslog` — that runs on the remote host as the session opens, and **keep a shell open when it ends**, so quitting it leaves you at a shell instead of a closed tab (MobaXterm's *Execute command* and *Do not exit after command ends*). The command is handed to `ssh` as an argument, never through a local shell. *Copy SSH command* includes it, and MobaXterm sessions that use these settings now import with them.

- **Tunnels that run on their own.** A session's port forwards can now be brought up without opening a terminal: **Start tunnel** in the Tunneling window runs them in an `ssh` of their own, shows whether each is up, and brings it back if the connection drops — quickly after a blip, and with a growing wait (2 s up to a minute) when it keeps failing straight away, so a wrong password or a taken port does not hammer the server. The reason it last failed, in ssh's own words, sits next to it. **Stop** closes it, and quitting OpenXterm closes them all. A tunnel never forwards your SSH agent or your display, whatever the session is set to: it opens no shell, so the remote side has no use for either. Running tunnels also appear in *Active tunnels* with the same live listener check as a session's.

- **Section windows no longer say their title twice.** SSH Sessions, Port Forwarding, X11, Local Terminal, Network Tools and Secure Credentials each printed their heading and description, and then the view inside printed them again.

- **The toolbar stays on one row in a narrower window.** Below about 1200 pixels at 100% scale, Split, Copy screen, Options, Snippets and Fullscreen drop their names and keep their icons; below about 950 the main ribbon does the same. Hovering any of them still names it. Before, Fullscreen wrapped onto a row of its own in an 1100-pixel window and took a line of terminal height with it.

- **Alt+1 to Alt+9 jump straight to a tab.** Alt+1 to Alt+8 pick a tab by position and Alt+9 always goes to the last one, as in GNOME Terminal and Konsole, so it still works with more than nine tabs open. Alt+0 is left to the shell.

- **Bring your MobaXterm sessions with you.** **Import MobaXterm sessions**, in the **SSH Sessions** window beside *Import ~/.ssh/config*, takes the path typed into the import/export field and reads a `.mxtsessions` export (MobaXterm: *Sessions → Export*) or a whole `MobaXterm.ini`, keeping your folders. SSH sessions come across with their host, port, user, compression, private key and SSH gateway (as a jump host); SFTP, Telnet, rsh, RDP, VNC and serial sessions come across too. Sessions with nothing to map to on Linux — WSL, Windows shells, FTP, XDMCP, Mosh, the embedded browser — are counted and named in the status line instead of disappearing. Two things are deliberately left behind: **passwords**, which MobaXterm keeps in its own store, and **X11 forwarding**, which MobaXterm switches on for every session because it ships an X server; here it stays something you turn on per session.

- **Opening more tabs than fit no longer makes the terminal wider than the window.** The tab strip only *clipped* tabs that did not fit; it still laid every one of them out, and the panel under it grew to match. With nine tabs in a 1100-pixel window a terminal showing 94 columns told its shell it had 186, so anything past column 94 was written off the right edge and long lines wrapped in the wrong place. The strip now scrolls instead: the mouse wheel moves it, the tab you switch to or open is brought into view (including after its shell reports a longer title), and a **▾** button beside **+** lists every open tab, numbered, once they stop fitting.

- **Resizing re-wraps long lines instead of cutting them off.** A line wider than the terminal is one line that happened to wrap, and changing the width now wraps it again at the new width — the way GNOME Terminal, Konsole and Alacritty do. Before, narrowing the window truncated every line at the new edge, and widening it again could not bring the text back: drag a window narrower and back and the middle of every long line was gone for good. History reflows with the screen, the cursor stays on the character it was on, wide characters are never split across rows, and the screen behind vim or htop is reflowed too, so it is right when you quit them.

  **Copying a line that wrapped on screen now gives you one line.** A long command copied out of the terminal used to come back with a line break at every point the screen had wrapped it — paste it into a shell and the first half ran on its own.

- **Dragging a divider or the window edge no longer re-wraps on every frame.** A width change now applies once the width has held still for a moment (about 80 ms), so re-wrapping a long history and telling the shell its new size happen once per drag rather than dozens of times a second. A change of height alone, and a pane's first size, still apply at once.

- **An idle window stays idle.** With any terminal open, the whole window was redrawn twenty times a second whether or not anything had changed. Terminals now wake the window when output arrives, so a window with three idle shells uses roughly a tenth of the CPU it did, and output still appears the moment it is written.

- **Resizing a terminal no longer leaves a copy of the line you were on.** The screen gave back space by scrolling rows off the **top** into history, whatever was on them — so a shell sitting at a prompt with an empty screen below it had that prompt filed into scrollback to make room for blank rows nothing was using, and then drew it again live when the pty told it the size had changed. The prompt was in two places at once. That is the duplicated line, and it fired on every resize: once when you resized the window, once *per frame* while you dragged a divider, and hard the moment you bound a tab into a pane, where a terminal goes from filling the window to one cell of a grid in a single step and the tab strip may re-measure every other pane with it.

  Shrinking now gives back the rows that were **not being used**: blank rows below the cursor go first, and content only scrolls off the top once the screen genuinely cannot hold it. So a drag that makes a pane smaller and larger again ends exactly where it started, and a full screen still scrolls, because that is what a full screen does. Nothing about this is specific to splits — the same artifact was there on a plain window resize with no split open.

- **Every cell a grid draws is now a pane.** A grid with fewer than four panes left the rest of the shape blank, as asked — but those leftovers were *filler*, not panes. They wore the same background and the same border as an empty pane and were the one thing on screen that could not be bound to, so clicking one did nothing and gave no reason. A grid now holds at least four panes, and its pane count is always a whole shape: four, six, nine, twelve, sixteen, twenty, twenty-four. (+) and (−) step between those, because five equal cells do not tile a rectangle and a grid that stopped at five would be drawing filler again. Hovering either button says the count you will land on.

  Cycling the orientation onto a grid **adds** blank panes to reach four; it never takes any away. A pane may be holding a session you put there, and the orientation button's one promise is that it changes the geometry and nothing else.

- **A pane's tab carries one icon again.** While a split was broadcasting, each pane's tab grew a third control — a small broadcast glyph — sitting immediately beside the small X that stops showing a tab there. Same size, same weight, same frameless style: it read as a second close button, which is a bad thing to have to guess about. Everything a pane can do now lives in a menu on its own title, where each entry is a sentence rather than a glyph: which tab to show here, a new local shell, whether it receives the broadcast, zoom it, stop showing it, end its session. A pane the broadcast skips says `muted` in words.

  Each pane also wears its **number** — the same one the broadcast **Targets** menu calls it by. "Pane 3" used to be a puzzle you solved by working out the draw order of a grid.

- **Broadcast sits with Split, as a checkbox that says what it is.** It was an icon button five controls further along the toolbar, past Copy screen, Maximize, Close pane, Options and Snippets, and it showed itself as on by looking pressed. For a mode where every keystroke reaches every bound pane, that is not enough. It is a full **Enable Broadcast** checkbox now, immediately after the orientation and (+)/(−) controls, and while it is on the split itself wears an amber frame in the same colour as the target count — so the state is visible even when the toolbar is too narrow to show the checkbox at all.

- **Split mode drops three toolbar buttons it could not be clear about.** *Copy screen*, *Maximize* and *Close pane* all act on "the focused pane", which on a session tab is the tab you are looking at and in a split is something you work out from the layout while looking at a row of buttons that says nothing about it. Copy screen is a session tab's button now. Maximize and Close pane moved onto the pane itself, in the menu on its own tab, next to the thing they act on — and **Ctrl+Shift+Z** still zooms.

  Ending a pane's session now leaves the **pane** where it was, blank. A split tab is a layout you built, and one session ending is not a reason to rearrange it.

- **An empty pane says what it is for, and can fill itself.** A fresh split was a screen of identical dark rectangles whose only control was an 11-point label reading "Blank". It reads *Choose a session* now, with the same words written across the empty cell, and its menu offers **New local shell**. That last one closes a dead end: open OpenXterm, click Split with nothing else running, and every pane's picker used to tell you it had nothing to offer and stop there.

- **Your tabs are saved as you arrange them, not only when you quit.** The layout used to be written on the way out and nowhere else, which quietly made it conditional on a clean shutdown — a `kill -9`, an out-of-memory kill, a graphics driver fault, a power cut, or the window being destroyed out from under the app all took it with them. That mattered more once a split tab started carrying real work: which session sits in which pane, which cells you left empty, the widths you dragged, the panes you excluded from broadcast. It is written within a couple of seconds of any change now, so the worst an unclean exit costs you is the last few seconds of rearranging.

  One case is deliberately left alone: while **Recover previous sessions** is still on offer, an empty window does not overwrite the workspace that offer is about. Closing every tab yourself is still saved — that is an arrangement like any other — but the moments between launching and clicking Recover are not mistaken for it.

- **A split tab is still there after a restart.** The saved workspace recorded one *spawn recipe per pane*, which is what a pane was when that format was written — a thing that owned a process. Restoring reopened one tab per saved pane and glued them together afterwards, so a split came back as a rough copy of itself: no blank cells, no idea which session belonged in which pane. It now records the terminals **once**, and the tab strip names them. A grid with three sessions and one empty cell comes back as a grid with three sessions and one empty cell, focused where you left it, with the pane widths you dragged, the panes you excluded from broadcast still excluded, and broadcast itself still on if it was on.

  **A session that will not reopen now leaves its pane empty rather than closing up the gap.** Delete a saved session and restore, and the old behaviour dropped that pane and slid every later pane down one — a four-pane grid came back as three panes in a different arrangement. The empty cell stays where it was, so what is missing is visible and the layout you built is still the layout you get.

  Workspaces saved by older versions still restore, including ones predating panes entirely. A multi-pane tab from an older file opens as a split, which is what it always was. This version also keeps writing the older shape, so downgrading finds a workspace rather than an empty window.

- **Broadcast is something a split does, not a mode the application is in.** Turning it on used to mean every open terminal, everywhere, and it replaced the screen with a grid of tiles — a second renderer that knew nothing of maximize, of the widths you had dragged, of the dividers, of search, or of which pane had the keyboard. That last one had a sharp edge: while the toolbar's search box was open, what you typed into it went to every session as well. The tiled view is gone. A broadcast is now a **split tab with the sessions bound into it**, drawn by the one renderer that gets all of that right, and **Broadcast** turns it on for that tab alone.

  Each pane's tab grows a small **exclude** toggle while its split is broadcasting, and **Targets** lists that split's panes rather than every pane in the application. The count beside the warning speaks in *bound* panes now: it used to include empty slots, so it promised to reach sessions that did not exist.

  Exclusion belongs to the pane rather than to the terminal in it. Swap what a pane shows and the pane stays excluded; send a session back to the tab strip and it arrives carrying nothing. One consequence worth naming: **snippets now honour exclusions.** Typed input and paste always did, and snippets did not — so a snippet went to sessions you had deliberately left out. There is one rule for all three now, and it is tested on its own.

- **A split tab gains and loses panes with (+) and (−).** They sit beside **Split** with the orientation button, appearing while a split tab is showing because that is what they act on, and they run from one pane to twenty-four. At either end the button is greyed rather than hidden, so the limit reads as a limit instead of as a control that went missing; hovering (+) says how many panes the tab has of the twenty-four it may.

  A pane arrives **blank**. Adding a slot and saying what goes in it are separate acts — the pane's own picker fills it, which is what keeps a terminal in exactly one place. The new pane takes half the last one's width rather than an even slice of everything, so panes you have dragged to a size keep it.

  (−) drops the last pane, and whatever it was showing **goes back to the tab strip, alive**. It is the pane's X one pane at a time: a viewport closing is not a request to end the session inside it, and nothing about a minus sign says otherwise. The floor is one pane, because a tab with none cannot be drawn or focused — emptying a split tab is what closing it is for.

- **A split can be a grid, and the button that says which is a picture of it.** A split had a direction — panes went right, or they went down — and that is all it could have, because the shape it drew was one axis of shares and nothing else. It has an orientation now: **columns**, **rows**, or a **grid**. The button beside **Split** wears the layout drawn in text, `[ | ]`, `[—]` or `[-|-]`, and clicking it cycles to the next one; it appears only while a split tab is showing, because it acts on that tab. Cycling changes the geometry and nothing else — the panes keep their order, their terminals and their scrollback — so it is safe to press to find out what it does. Whichever you land on is what the one-click **Split** opens next time.

  A grid fills row-major into as many columns as keep the cells square — three panes are a 2x2 whose fourth cell is blank, sixteen are a 4x4 — and it never draws smaller than that 2x2, so the cells a pane has not reached are left empty rather than the grid collapsing into a row. Its cells are equal by construction, so it has no dividers to drag; columns and rows keep theirs.

  A tab may now hold **up to 24 panes**. The old limit was ten, and it was never a decision: no pane could be dragged below a tenth of its axis, so eleven panes could not be expressed, and asking for one reported a minimum-size error. A grid's cells are not a fraction of any single axis, so that rule could not describe one at all. The maximum is a stated number now, and the minimum size goes back to constraining what it should always have constrained — dragging a divider.

- **The tab sits on the terminal, and a split gives every pane its own.** Three things stood between the tabs and the terminal. A row of controls — **Copy screen**, **Split**, **Close pane**, **Options**, **Snippets**, **Broadcast** and the search box — spent a line of every session's height on buttons that were partly duplicates, because the toolbar above already carried **Split** and **Broadcast**; they have all moved up into that toolbar, where **Split** also gained the **Maximize pane** and **Close pane** entries the row used to own. A split tab captioned each pane in dim text, repeating what the tab already said. And a divider line plus a gap held the tab off the pane below it. All three are gone: the active tab's own fill now meets the terminal directly, with nothing drawn between them.

  A split can't have one tab touching two panes, so each pane wears its own — rounded top, flat bottom, in that pane's session colour, sitting on a border of the same colour that frames its terminal. The pair reads as one tabbed document, which is what tells the panes apart and says which has the keyboard: the focused pane's tab and border are the vivid fill an active tab paints, the others the tint an inactive one does. Clicking a pane's tab focuses it. A tab with one pane draws none of this — the strip's tab is already sitting on it, and the terminal keeps the height. What each control does is unchanged, as are the shortcuts that reach them: Ctrl+Shift+D, Ctrl+Shift+E, Ctrl+Shift+Z and Ctrl+Shift+F.

## 0.1.0

- **The local terminal has the same status bar as a remote session.** A local shell showed no host metrics at all - not because local metrics are unwanted, but because the collector was written around `ssh` and the local case was never wired up, so the bar returned before drawing anything. It now reports this machine with the full metric set: CPU, memory, network up and down, processes, uptime, connected users and disk. The script doing the gathering never needed a network - it reads `/proc` and asks `hostname`, `who`, `ss` and `df` - so locally it runs directly, without the connection, the authentication or the timeout the remote path pays. The bar leads with **This machine** in place of a session name, and right-clicking still chooses which metrics show. Established network connections are among them, off by default as they always were; turn on **Network clients** to see the count.

- **The files pane beside a terminal fills its space, and keeps its button reachable.** The listing, the heading and the **Open full SFTP workspace** button were one scrolling column, which went wrong three ways: the listing was only as tall as its contents, so a short directory left dead space below it and a long one pushed the button below every file - you had to scroll past forty names to reach it. Scrolling sideways to read a long filename dragged the heading, the path and the Follow checkbox along with it. And the heading scrolled away, so you could lose track of which host and directory you were looking at. Now the heading stays put at the top, the listing fills everything between it and the bottom, the sideways scrollbar sits directly under the rows and moves only the rows, and the button sits below it where it is always one click away.

- **Every file listing offers a `..` row at the top.** Clicking it goes up one level, the way `cd ..` does. The full SFTP workspace's remote pane already had this; the pane beside a terminal, the local pane and the workspace's local side did not, so all four now draw the same row. It is absent at the filesystem root, where there is nowhere to go, and it cannot be selected, downloaded, renamed, deleted or dragged - it is a way out of the folder, not a file.

- **The Debian package declares `libxkbcommon-x11`, without which it would not start.** The library is loaded on every X11 session and ships in its own package, separate from the `libxkbcommon0` already declared - so installing the `.deb` on a machine that happened to have one and not the other produced a program that crashed before drawing its window rather than one that reported a problem. Found by running the binary against the package's own declared dependency set, which had never been executed before, only derived.

- **Fixed two phantom rows in every remote directory.** Every folder you opened over SFTP listed two extra entries named after the folder's parent - clicking one re-opened the folder you were already in, the other quietly took you up a level. `ls -la` writes full paths when it is given a folder to list, and the code that reads its output expected bare filenames, so the entries for "this folder" and "the one above" were not recognised and were shown as real files. The same mistake was building every entry's path with its folder name doubled; nothing acted on those paths, so no file was ever transferred or deleted from the wrong place, but they were wrong. Found by running the application against a real server rather than a test fixture.

- **Settings can be searched, and every group says what it is for.** Six pages fixed the old problem of the clipboard controls sitting midway down a twelve-row Terminal list, but they left a new one: you still had to guess which page. A search box at the top of Settings searches every setting on every page - its name, its description, the words people actually use for it, and the keyboard gesture that does the same thing - so typing `right-click` finds Mouse paste, `ctrl+shift+b` finds the sidebar toggle, and `prefs.json` finds where the configuration lives. Clicking a result switches to its page and outlines the group holding it. Each group now also carries a line of context under its caption, and the two file paths on the General page can be copied rather than retyped.

- **Both colour scheme pickers are galleries of previews instead of lists of names.** Choosing among thirty-three application schemes and thirty-eight terminal schemes meant selecting one, looking at the window, and going back, because a name is not a preview - and `Dawn` and `Mostly Bright` sound alike while only one of them is light. Every scheme is now a card that previews itself in its own colours: the application cards as a miniature window, the terminal cards as their background carrying all sixteen ANSI colours and a line of sample text. A filter box matches the name, the author or the family, and an **All / Dark / Light** filter answers the question a name never does. Imported schemes still credit their authors.

- **Every scheme now says whether you will be able to read it.** The galleries and both scheme editors show the WCAG contrast of the scheme's text against the surfaces it is drawn on, warning when it falls below the readable threshold, and a terminal scheme also names the ANSI colours that will disappear into its own background - the defect people describe as "my prompt vanished". Building ten colours by eye is exactly where an unreadable panel gets saved and selected without anyone noticing. It found one immediately: **Mostly Bright** is slightly under the standard's target. That is what its author published and it has not been altered, but you can now see it before choosing it.

- **The accent colour can be changed without building a whole scheme.** **Settings ▸ Appearance ▸ Accent color** replaces the selected scheme's highlight - selection, links, pressed controls - and leaves everything else alone, which is the answer to liking a scheme apart from one colour. It works on every scheme, including the ones that follow the desktop.

- **The window's colours can be derived from any terminal scheme in one click.** The derivation that gives the nineteen bundled terminal.sexy schemes their matching window chrome was only ever available to those nineteen. **Appearance ▸ Custom chrome schemes ▸ Start from '<scheme>'** now runs it on whichever terminal scheme you have selected, including one you built or imported, and loads the result into the editor so it can be adjusted before saving. **Start from the current window** does the same with the scheme already on screen.

- **Colour schemes can be imported and exported.** **Terminal ▸ Custom color schemes ▸ Import or export a scheme** reads a scheme pasted from terminal.sexy, from a Windows Terminal profile, or from an `.Xresources` file, and writes terminal.sexy's own format - so an exported scheme can be pasted straight back in, or into terminal.sexy's editor. An import whose name is already taken is saved under a numbered name rather than replacing anything, and a paste that is not a scheme says what was wrong with it rather than failing silently.

- **Fixed the SFTP browser freezing and crashing the application.** Starting a shared SSH connection is not a repeatable action: `ssh -M` against a control socket that already exists does not fail, it reports that it is disabling multiplexing and then holds a live connection open forever. It was being started once per directory listing — and once every 400ms while the browser followed the shell's working directory — so every folder opened left another connection behind, each one able to raise its own password prompt. One is started per host now, and only after asking whether one is already listening.

- **The SFTP browser is a tab rather than a separate window.** The separate window was the wrong shape: it put the browser on its own code path for focus, input and layout, which is where its layout defects came from. As a tab it sits beside Home in the tab strip and inherits the theme, the keyboard handling and the tab bar that everything else already uses.

- **Each file pane is drawn as its own surface.** The local and remote listings used to share the window's background and run into it and into each other, which is a poor way to present two different machines when dragging between them moves real files. Each pane now sits in a recessed, outlined frame using the theme's inset colour, so it works in the light schemes and in a user-defined one rather than being a grey that only suits the dark ones.

- **Tab completes in a shell again, and Ctrl+PageUp/PageDown always leads home.** egui reads Tab and the arrow keys as requests to move focus between controls, so pressing Tab in a terminal parked focus on a button — and because the terminal only accepted keystrokes while nothing was focused, it then went deaf to *everything*, not just to that Tab. The active terminal now holds the keyboard, so Tab reaches the shell as a completion and the arrow keys reach vim. Because a terminal keeps Tab, tab cycling now includes the Home screen in the ring, so there is always a keyboard route back to somewhere Tab moves focus.

- **The SFTP browser is fast, opens instantly, and has its own window.** Four separate problems with one subsystem. It was slow because nothing was reused: every directory listing was a whole new `sftp` process, so it paid a fresh TCP connection, key exchange and authentication — opening a browser cost two of those and every folder you clicked cost another, which is exactly why an interactive shell felt instant beside it. Connections are now multiplexed, so the handshake is paid once and a browser opened for a host you already have a terminal on costs nothing. It froze on open because the listing happened before the window was drawn; the window now appears immediately with your local files already listed and a spinner on the remote side, and a listing you navigate away from is cancelled rather than left to overwrite where you went. The two panes sit side by side instead of stacked, in a real window you can move to another monitor rather than a pop-over trapped inside the main one. And directories show a folder icon everywhere, including the file panel beside an SSH session, which used to spell it `[dir]`.

- **`--gui-plan` describes the window that exists.** The plan printed a `tabs: Local Terminal` line for an application that has no fixed tabs at all, and a toolbar line from a constant the toolbar itself never consulted — so the two were free to disagree, and had. The invented line is gone, and the toolbar line is now read off the same table the toolbar draws. Scripts parsing this output will see one fewer line; nothing else about the window changed.

- **Renaming a remote file no longer overwrites an existing one.** The confirmation asks whether to replace, and answering *no* now actually refuses: the rename is issued as `rename -l`, which is the form OpenSSH fails on a collision, while replacing uses plain `rename`. Previously the refusing answer was rejected by the transfer worker and the replacing one clobbered the destination without saying so.

- **Password-authenticated sessions can browse and transfer files.** The SFTP browser only ever passed an identity file, and batch transfers ran with `BatchMode` implied on, which disables password authentication outright — so a password session could open a terminal but not a file browser. Both paths now carry the same credential handshake a terminal session gets.

- **A password prompt appears when the keyring cannot answer.** A stored credential that was never saved, was deleted, or sits behind a locked keyring used to be a dead end with nowhere to type, because OpenXterm forces OpenSSH to ask a helper rather than the terminal. The helper now opens its own small window with a masked field: Enter or **Unlock** submits, Escape or **Cancel** dismisses. A session saved without a stored secret prompts every time, which is the "don't store my password" case. Host-key confirmations are still refused rather than turned into a password box, so a trust decision can never be approved by reflex.

- **Cancelling that prompt costs one authentication attempt instead of three.** OpenSSH gives a password helper no way to report a cancellation — it reads the empty result as an empty password — so cancelling always spends an attempt against the server. Password sessions now ask once, so the window does not reopen twice more and burn the server's whole allowance before disconnecting.

- **Large SFTP transfers no longer hang, and cancelling one takes effect immediately.** Every command in a transfer batch was written to `sftp` before any of its output was read, so a batch big enough to fill the pipe deadlocked with both sides waiting — and because the deadlock happened before the cancellation check, **Cancel** did nothing. Output is now drained while the batch is written, and cancelling stops waiting on a process that has been killed.

- **Mouse dragging works in full-screen terminal applications.** Applications that ask to track motion — tmux resizing a pane by dragging its divider, vim extending a visual selection, `less` dragging its scrollbar — received the button press and release but no movement in between, so the drag did nothing. Motion is now reported while a button is held, and reported continuously for the applications that ask for that instead.

- **Modified arrows, Home/End/Page keys and function keys now send their modifiers.** `Ctrl+Right`, `Shift+Down`, `Alt+PageUp` and the rest were byte-for-byte identical to the unmodified key, which silently removes most tmux and vim bindings — word-wise cursor movement, pane navigation, visual-block selection. `Shift+Tab` sends a back-tab rather than a plain tab.

- **A connection is refused before it starts when a host's key has changed.** OpenSSH already refuses this, but OpenXterm's own trust display was decorative — it showed a verdict nothing acted on. Opening a session or a file browser for a host whose stored key disagrees now stops with an explanation. Unknown hosts are unaffected and still go through OpenSSH's own prompt, deliberately: hashed `known_hosts` files are the default on Debian and Ubuntu and cannot be matched by name, so treating "cannot read an entry" as "untrusted" would refuse almost every connection.

- **Errors stay on screen until you dismiss them, and are written to a log.** The status bar had one slot for the most recent message, so a failure arriving from a background transfer overwrote a host-key warning nobody had read yet, and the next successful action erased both. Messages now accumulate with a severity and a repeat count, and a failing poll reads as one problem with a count rather than a flood. Everything also goes to `openxterm.log` in the application's state directory (`~/.local/state/openxterm` by default), which rolls over at a size cap; stored secrets never reach it.

- **Fixed a restored split layout being rebuilt with the wrong pane sizes.** Reopening a workspace added the panes but not their split positions, leaving the layout to be patched up while drawing.

- **Two vulnerable dependencies updated.** `webbrowser` (which every link OpenXterm opens goes through) substituted the URL into the `BROWSER` environment template before splitting it into arguments, so a URL containing spaces could add arguments to the browser command — RUSTSEC-2026-0257. Terminal link following only accepts `http(s)` URLs, which the advisory's technique needs to avoid, so this was not reachable there; it is fixed regardless. `quick-xml`, used by the Wayland code generator at build time, carried two denial-of-service advisories against untrusted XML — RUSTSEC-2026-0194 and -0195. Both were resolved by updating the lockfile; no dependency version requirement changed.

- **The Debian package declares the libraries it actually needs.** `Depends` named two packages and was missing eight, so installing the `.deb` on a clean system could produce a binary that would not start. The dependency list is now derived from the linked and dynamically loaded libraries at build time, and the build fails rather than shipping a list nobody verified.

- **Panels are shaded rather than flat.** The toolbar and status bar now carry a subtle vertical gradient - lighter at the top, as if lit from above - with a hairline highlight along their top edge. egui has no gradient support in its widget styling, so these are painted directly as meshes with per-vertex colors. Both stops are derived from each theme's own panel color, so every scheme including user-defined ones gets a coherent gradient for free, and light themes ramp less because the same delta that reads as subtle on a dark panel reads as dirty on a near-white one. **Settings > Appearance > Surfaces** turns it all off for flat fills, which also draw slightly cheaper.

- **Settings > General > Updates** can check for updates when OpenXterm starts. Off by default, since it runs `git fetch` on every launch. When the upstream branch is ahead, a dismissible **"N updates available"** chip appears in the status bar and opens the update pop-over - deliberately not a dialog, because a modal on every start is how update checks get switched off. A failed background check stays silent; **Help > Check for updates…** reports failures properly, since that one you asked for. No check runs at all for an installation that cannot self-update, so a packaged copy makes no network call.

- **Help > Check for updates…** The updater does not download release artifacts, so there is no prebuilt binary to swap; what it can do is update the checkout it was built from. The pop-over reports how many commits upstream is ahead, then fast-forwards, rebuilds with a live progress bar and cargo's output, and offers **Restart now** to re-exec the new binary. Two things it refuses: a binary under a system prefix (`/usr`, `/opt`, `/snap`, `/nix/store`) is owned by your package manager, so OpenXterm points you at that instead of overwriting it; and a checkout with uncommitted changes is left alone rather than rebuilt into something that is neither your work nor upstream's. The pull is `--ff-only` and the build is `--locked`, so an update can only ever advance to upstream and can never bump dependencies on its own.

- **The terminal tab menu gained the rest of its actions**: Open new tab, Save terminal text, Print terminal text, Find in terminal, Write commands on all terminals (which reads "Stop writing…" while broadcast is on), and Quit, alongside the existing Set tab title, Duplicate, Move, and Close entries. Saving writes the pane's scrollback and live screen to your home directory and the status line names the exact path. Printing pipes the same text to `lpr` or `lp` on stdin, and the entry is disabled with an explanation when neither is installed rather than failing silently.

- **The file browser listing is reworked.** Directories rendered as buttons while files rendered as list items, so the two read as different kinds of thing, and a single stray click on a directory navigated away with no way to select it. Rows are now uniform: a click selects any row and a double-click opens a directory, as in a file manager. Entries get folder/file/symlink icons instead of a `[dir]` text prefix, a `..` row navigates up without reaching for the toolbar, and a **Modified** column shows mtime - which was already being fetched for every entry and then discarded. A footer summarizes the directory (`2 folders · 3 files · 2.0 KiB`), so an empty directory is now distinguishable from a failed listing; both previously rendered as nothing but column headers. The current path was shown twice, as the path box's placeholder and again as a label beneath it - now once.

- Terminal profiles are now created and managed in **Settings > Terminal** rather than inside the **Local Terminal** pop-over. Profiles apply to saved sessions - the session wizard's **Terminal profile** picker lists them - so the only way to create one being a pop-over about launching local shells meant the picker offered a choice with no discoverable way to add options to it. Local Terminal keeps its launcher and its profile picker.

- **Settings is now a tabbed page** rather than one long scroll. Six pages - **General**, **Appearance**, **Terminal**, **Clipboard**, **Logging**, **Snippets** - each open as a short set of labeled groups with a line describing what the page covers, in the style of a commercial client's configuration dialog. The clipboard controls get their own page: they were previously unfindable midway down a twelve-row Terminal list, which is what prompted the rework. Every existing control is preserved and none changed behavior; the two collapsing groups and two loose headings are gone.

- Fixed clicking a saved session sometimes opening the rename editor instead of the session. egui reports the first press of a double-click as an ordinary click and the second as a double-click, on *different frames*, so a rename fired straight from the first click - before anything could know a second click was coming. Clicking the already-selected row now only *remembers* the click and promotes it to a rename once egui's double-click window has passed with no second press, so a double-click opens the session and a deliberate slow click still renames it. A drag cancels the pending rename.

- **Terminal clipboard bindings are now configurable** in Settings: which chord copies (`Ctrl+C` or `Ctrl+Shift+C`), which pastes (`Ctrl+V` or `Ctrl+Shift+V`), which mouse button pastes (right-click, middle-click, or neither), and whether selecting text copies it. The chords come in pairs and each pair is always split - bind copy to `Ctrl+C` and the interrupt moves to `Ctrl+Shift+C`, so no key is ever left doing nothing. Defaults are right-click paste, `Ctrl+Shift+C`, `Ctrl+Shift+V`, and select-to-copy on, which keeps `Ctrl+C` free to interrupt. Because right-click pastes by default, the pane menu moves to **Shift+right-click**; choosing middle-click paste or no mouse paste leaves the menu on plain right-click. Mouse paste is suppressed while an application owns the mouse (vim, htop), which still receives the raw button events.

- **Ctrl+C now sends `^C` to the session**, so a runaway command can be interrupted from the keyboard. It previously did nothing at all: `egui-winit` intercepts the platform copy chord, emits `Event::Copy`, and returns before producing the matching key event, so the terminal never saw the keypress - it neither copied nor interrupted. The clipboard chords are now translated back into the bytes a terminal expects (Ctrl+C → `0x03`, Ctrl+X → `0x18`) before input reaches a pane, in both the normal and broadcast paths. **Ctrl+Shift+C copies** the current selection instead, matching GNOME Terminal and Konsole, and does nothing when the pane has no selection rather than clearing the clipboard. Because an interrupt makes the shell draw a fresh prompt, Ctrl+C also snaps the viewport back to the active line, while Ctrl+Shift+C deliberately leaves it where it is. Text fields elsewhere in the UI are untouched and still copy with Ctrl+C, and macOS's Cmd+C - which arrives without `ctrl` - is left alone.

- The toolbar's **Session** button now opens a wizard instead of the saved-session list. It starts on "Choose a session type…" - an icon row of the nine connection types OpenXterm can launch (SSH, SFTP, Telnet, Rsh, Raw socket, Serial, VNC, RDP, Local shell) - and then asks only for the settings that type actually uses. A serial console is no longer asked for a hostname, Telnet is no longer asked for a username the far end will prompt for, and the Save button names the specific inputs still outstanding rather than sitting disabled without explanation. Editing a saved session opens the same wizard on its own type. The field lists are read off what each protocol's argv builder consumes, so the wizard cannot offer a box the launcher would ignore.

- **Local terminals can now be saved as sessions** with their own settings: a command line (blank runs your login shell), a working directory, a terminal profile, and the usual folder, tags and color. Opening one starts the shell in its own directory. Saved sessions carry a connection type on disk, so a session is launched according to what it actually is - a serial console attaches to its device, VNC and RDP hand off to an installed client, and SFTP opens the file browser - rather than everything being handed to `ssh`. Sessions saved before this update have no recorded type and load as SSH, which is what they were.

- Saving a session now discards settings its connection type does not use, so retyping one no longer leaves a stale host, jump host, or set of port forwards in `sessions.json` - invisible in the wizard yet still on disk.

- The workspace tab is now a **Home** tab, shown as an icon-only house at the head of the tab strip. It opens a landing page with OpenXterm branding in the UI accent color, a **Start local terminal** button, a **Recover previous sessions** button (disabled when there is nothing saved from the last exit), and a list of recently attached sessions that reopens any of them in one click. The tab carries an explicit accessible name, since its label is a glyph rather than text. Recents are remembered in `prefs.json` keyed by tab origin - session/profile names only, never hosts or credentials - deduplicated so re-attaching moves an entry to the front instead of repeating it, and rows naming a session that was since renamed or deleted are dropped rather than left dead.

- Every workspace section (SSH Sessions, SFTP Browser, Secure Credentials, Local Terminal, Network Tools, Port Forwarding, X11 / Remote GUI, Settings) now opens as a movable, resizable pop-over window instead of rendering inside the tab body, matching the Settings pop-over that already worked this way. Sections are reachable while a terminal is active, and the content-heavy ones open wider. One section is open at a time, so a single **Escape** cannot dismiss several windows at once.

- Fixed each workspace section showing the wrong description. All eight opened with the blurb for whichever section the model had *selected*, not the one being drawn - so the toolbar **Settings** button, which opens Settings without changing the selection, displayed the Local Terminal blurb. Each section now describes itself.

- The terminal scrollbar can now actually be dragged. Previously a press anywhere in a pane - the scrollbar strip included - was claimed by the pane-wide selection gesture, so dragging the bar selected text and never scrolled: egui's floating scrollbar allocates no width of its own, so the text grid ran underneath it and the selection hit-test's right-edge bound excluded nothing. The grid now reserves a real gutter at the pane's right edge, egui's own bar is disabled outright (so it cannot lose the hit test), and a custom overlay bar takes its place. It keeps the auto-hide - invisible at rest - and on mouseover fades in a rounded drag handle plus minimalistic up/down arrow buttons. The bar is suppressed while an application owns the mouse or drives the alternate screen (less, vim, htop), where there is no scrollback viewport to move. A click in the gutter is also no longer encoded and forwarded to the application as a click on the last column.

- Typing, pasting, or using the arrow keys while scrolled back in a terminal now snaps the viewport to the active line, so input never lands somewhere off-screen. Copying and **PgUp**/**PgDn** deliberately do not - those are how scrollback is read, and following the prompt would lose your place.

- Fixed the **Fullscreen** toolbar button showing a padlock instead of out-pointing arrows. The bundled symbol font carries Powerline's `U+E0A0`-`U+E0BF` block, which overlaps twelve Phosphor icons - `U+E0A2` is Powerline's "readonly" padlock and Phosphor's `ARROWS_OUT` - and the symbol font was registered ahead of Phosphor in the UI font family, so it won glyph lookup. Phosphor is now registered first for proportional UI text, which also repairs `FOLDER_OPEN` (`U+E256`, the Remote Files rail icon). The terminal's font chain is unchanged, so Powerline prompt separators still render, and geometric/Braille glyphs such as the tab strip's status dot still fall through to the symbol font.

- All pop-over windows (Settings, the command palette, the link-confirmation and group/session dialogs) are now movable and resizable, opening centered by default.

- Session groups now have an **Edit group…** entry in the header right-click menu (color, rename, and locks moved out of the collapsible body). The Edit-group popover offers a color picker, a rename box, and two locks - **Lock reordering** and **Lock adding new sessions**. A locked group shows a padlock next to its name, and the locks are enforced when dragging or moving sessions.

- Sidebar session rows reworked: labels are left-justified, ungrouped sessions now sit in their own collapsible **Ungrouped** group, a single click selects a session (bounding box + highlight), a second click on the selected row renames it inline, and double-click connects. While dragging, a copy of the row follows the pointer so the item stays visible.

- Saved sessions can be reorganized by drag and drop in the sidebar: drop on a session's top/bottom edge to reorder (a theme-colored line shows where it lands), or drop onto a session's middle (it highlights) to group the two - creating a new group if the target wasn't in one. Groups remain expandable/collapsible.

- Terminal tabs now read as proper tabs: rounded top corners with a flat bottom that meets the divider line flush, instead of a highlighted pill floating above a gap.

- Saved sessions can be reorganized without the editor: the right-click menu now has a **Move to group** submenu listing existing groups, **New group…** (names a fresh group for the session), and **Ungroup**.

- The broadcast **Targets** menu gained **Include all** / **Exclude all** buttons, and the status label now reads "N of M panes" so you can see the target count at a glance.

- Session groups can now be renamed from the group header menu (**Rename group…**); the rename moves every member session and carries the group's color and collapsed state to the new name.

- Saved-session right-click menu gained **Copy SSH command** (the full shell-quoted `ssh ...` line) and **Copy address** (`user@host[:port]`).

- The command palette (Ctrl+Shift+P) and the View menu now include **Toggle multi-broadcast** and **Toggle host status bar**, so both recent features are keyboard-discoverable.

- Collapsed/expanded state of session groups is now remembered across restarts, and the group header menu gained **Collapse all groups** / **Expand all groups**.

- Session groups gained a right-click menu on their sidebar header: **Connect all** (opens a terminal for every session in the group - handy with broadcast tiling), **Clear group color**, and **Ungroup sessions** (moves members out of the folder).

- Added a workstation-style status bar at the bottom of remote sessions showing the connection endpoint plus live host metrics, with a right-click menu to choose which to display (host, CPU, RAM, network up/down, connected clients, processes, file descriptors, uptime, connected users, partitions, NFS) - persisted in preferences. Metrics are gathered by a background poller running a non-interactive `ssh` (`BatchMode=yes`, short `ConnectTimeout`, key/agent auth only) so it never prompts, hangs, or disturbs the interactive session; anything unavailable on the host shows a placeholder.
- Multi-broadcast mode now tiles every open session's terminal in a near-square grid, as broadcast-capable clients do, so input mirrored to all panes is visible across every session at once. Clicking a tile's title focuses that session.
- Saved sessions can now be color-coded. Each session group (folder) can be given a color from the sidebar, and each session can set its own **Tab color** in the editor. A session's color tints both its sidebar button and its terminal tab (the same color), and a session with no color of its own inherits its group's color.

- The left activity-rail sidebar now uses Phosphor icons (servers, toolbox, code, folder) instead of the single-letter placeholders.
- Added **Import ~/.ssh/config**: the SSH Sessions view can now import Host entries from your OpenSSH client config (HostName, User, Port, IdentityFile, ProxyJump, ForwardAgent, ForwardX11, Compression), merging by name. Wildcard patterns and `Match` blocks are skipped.
- Multi-broadcast is now per-pane: a **Targets** menu next to the toolbar toggle lists every open pane with an include/exclude checkbox, and the status label shows how many panes are excluded. A **Paste** button pastes the system clipboard into every included pane at once.
- Toolbar buttons now show real icons: the Phosphor icon font is bundled and registered in the UI font family, so the Session/Local/SFTP/Tools/Tunneling/Settings ribbon and the Split/Broadcast/Fullscreen actions render glyphs (previously the emoji were missing from the UI font and showed nothing).
- Fixed the tab strip's status dot rendering as a green tofu box: the bundled symbol font now also backs proportional UI text, so the `●` running/activity/exited indicator draws correctly.
- Fixed clicking a tab doing nothing and drag-reorder not taking effect: the tab is now a single click-and-drag control, so a click activates the tab, a drag reorders it, and the close **×** lives inside the tab (no longer a detached button beside it).
- The **Fullscreen** toolbar button now illuminates and switches to **Exit fullscreen** while fullscreen is active.
- The toolbar broadcast toggle is now labeled **Broadcast** (matching the per-terminal control) instead of the vendor-specific name it first shipped with.
- **Settings** now opens as a floating pop-over window, so it works while a terminal tab is active (previously it changed the hidden workspace section and appeared to do nothing).
- The scrollback search field is now a bare searchbar with a "Search..." placeholder that clears on focus (no more "Search scrollback" caption).
- Main toolbar reworked into a workstation-style function ribbon: each button now pairs an icon with its label - Session, Local, SFTP, Tools, Tunneling, Settings - and a **Tunneling** button was added so the port-forwarding workspace is reachable from the toolbar (previously only the sidebar/palette). The active-terminal quick actions (Split, multi-broadcast, Fullscreen) gained icons too.
- Saved sessions gained a right-click context menu in the Sessions sidebar, workstation-style: **Connect**, **SFTP session**, **Edit session** (opens the editor in the SSH Sessions workspace), **Duplicate session**, and **Delete session** - so a session can be managed without leaving the terminal view. Left-click still connects.
- Fixed the terminal rendering every line on top of one another with no line breaks. Panes are laid out inside a horizontal row (the default single-pane "split right" arrangement included), and each pane's content inherited that horizontal direction, so the per-row text labels flowed left-to-right instead of stacking. Each pane now renders with an explicit top-down layout, so terminal output wraps into rows as expected. Copied text was always correct; only the on-screen layout was affected.
- Persistent quick connect: the Quick connect field (`Ctrl+K`) now sits above the contextual sidebar in **every** sidebar mode - Sessions, Tools, Snippets, and Remote Files - instead of only the Sessions view, and it stays visible as a slim strip even when the sidebar body is collapsed, so a saved session is always reachable by name, host, user, folder, or tag. Enter connects to the exact or first matching session; the mode content still collapses to reclaim width.
- Application menu bar, workstation-style: a top menu bar with **Terminal**, **Sessions**, **View**, **Tools**, **Settings**, **Macros**, and **Help** menus now sits above the toolbar. Every entry is generated from - and dispatched through - the same command definitions as the command palette (`Ctrl+Shift+P`), so the menus and palette stay in sync instead of duplicating behavior; terminal-only actions, saved sessions, and snippets appear only when applicable, and Help reports the running version. Core actions are now reachable from both a visible menu and the palette.
- Terminal combining marks are now preserved instead of silently dropped. Zero-width marks - combining diacritics, emoji variation selectors, and ZWJ - attach to the base glyph in their cell (up to three per cell), so decomposed accented and composed text (for example `e` followed by a combining acute) renders and copies back as one grapheme without ever shifting the column grid. A mark merges onto a wide (CJK/emoji) character's lead cell, a mark that arrives with no base to its left is dropped, and the per-cell cap keeps a pathological zero-width burst from growing a cell without bound. Copy/selection extraction, on-disk session history, and scrollback search now include each cell's combining marks. New deterministic tests pin the cell widths of box-drawing, block, Braille, Powerline, CJK, and emoji glyphs, and new escape-sequence acceptance fixtures exercise the alternate screen, cursor modes, mouse reporting, bracketed paste, and window resize that full-screen applications (vim/tmux/fzf/less) depend on.
- Remote OSC 52 clipboard writes are now disabled by default. Settings → Terminal can explicitly allow writes from the visible active pane only; writes from background tabs and unfocused split panes are drained and discarded, clipboard-read queries remain unsupported, and decoded payloads are capped at 512 bytes.
- Local persistence is now written through a shared private-storage boundary: session, preference, workspace, history, export, and known-host files use user-only modes, unique atomic sibling files, symlink-safe replacement, and failure cleanup. Remote-edit downloads now live under an unpredictable process-private directory, are restricted before an editor opens them, are removed on cancellation/failure/discard and normal application exit, and remain private for operating-system temporary-file cleanup after an abnormal crash.

- Terminal behavior settings under Settings → Terminal: the per-pane **scrollback limit** is now configurable (100-100,000 lines, default 2,000) instead of hard-coded, applied to new panes and live-updated on every open pane when changed (lowering it trims the oldest history immediately, keeping any active selection aligned); and a **bell** control chooses what happens when an application rings the terminal bell (BEL) - "Visual flash" briefly washes the pane in the foreground color (the default; there is no audio) or "Off" ignores it. Persisted as `scrollback_limit` / `terminal_bell` in prefs.json, both clamped/validated on load.
- Optional on-disk **session history**, one file per remote host: enable "Save history" under Settings → Terminal to append each remote (SSH/SFTP) session's output as plain text to a per-host log under the config directory's `history/` folder. Reconnecting to the same host (by hostname or IP) keeps appending to the same file, so a host accumulates a continuous history across sessions. Retention is chosen from a dropdown - **Lines** (keep the most recent N rows), **Size** (keep the most recent N MB/GB), or **Unlimited** - with a numeric entry and up/down stepper for the Lines/Size amount and an MB/GB unit selector for Size. Trimming keeps the newest tail (byte trims align to a line boundary) via a streamed rewrite that never loads the whole file into memory. It is **off by default and opt-in**: captured output can include secrets echoed to the terminal, and local shells (which have no host) are never logged. Host file names are sanitized so a hostile host string cannot escape the history directory. Persisted as `save_history_to_disk` / `history_mode` / `history_lines` / `history_size_value` / `history_size_unit` in prefs.json.
- Clickable terminal links: `Ctrl+click` an `http(s)` link in terminal output to open it in the browser. By default a confirmation dialog shows the target with Follow/Cancel and a "Don't ask again" checkbox; ticking it and following disables the prompt by clearing the new Settings → Terminal option "Warn before following links". Plain clicks still select text and never open links, and Ctrl+click never starts a selection.
- Command palette (`Ctrl+Shift+P`): a fuzzy-searchable overlay to run workstation actions (new terminal, split, maximize, clear scrollback, font size, fullscreen, sidebar), jump to any workspace section, open a saved SSH session, or send a snippet - all from the keyboard, with arrow-key navigation and Enter to run. The entry list is context-aware (terminal-only actions and snippets appear only with a terminal focused).
- Custom UI color schemes: Settings → Interface gains an editor to build your own application-chrome scheme from all its colors (background, panels, inset, striped rows, widget/hover/active fills, outlines, text, accent, plus a dark/light base), seeded from the OpenXterm Dark palette. Saved schemes appear in the UI color scheme picker beside the built-in presets and are selected on save; editing one live-updates the chrome, removing the selected one reverts to its preset, and a stale selection falls back safely. Persisted as `custom_ui_themes` / `ui_theme_custom` in prefs.json.
- The terminal font family is now selectable in Settings → Terminal from the monospace fonts installed on the system (DejaVu Sans Mono, Ubuntu Mono, Liberation Mono, JetBrains Mono, Fira Code/Mono, Hack, Source Code Pro, Cascadia Code, Noto Sans Mono, Inconsolata, FreeMono - whichever are present), discovered at startup by probing the standard font locations. The chosen font is placed ahead of the bundled fallback so the terminal renders in it while Braille/symbol coverage is preserved; "Default (bundled)" restores the built-in stack, and a family that is no longer installed silently falls back. Persisted as `terminal_font_family` in prefs.json.
- The Settings workspace now separates **Interface** and **Terminal** into their own collapsible areas, and the UI color scheme actually restyles the whole application chrome instead of only toggling dark/light: pick from System default, Dark, Light, OpenXterm Dark, Nord, Solarized Dark, Gruvbox Dark, or High Contrast, applied to panels, widgets, accents, and text and rebuilt only when the choice (or, for System, the desktop mode) changes. The terminal color scheme is now clearly a separate control under Terminal, so the two no longer read as one confusing "themes" list.
- New-tab launcher in the tab strip, workstation-style: a `+` button at the end of the strip opens a menu to start a local terminal or jump straight into a saved SSH session (the list caps at eight with a "More in Sessions…" entry, and a "New session…" entry opens the sessions view), and double-clicking the empty part of the tab strip opens a local terminal.
- Split terminal workspace topology now restores across restarts, including each pane's local or saved-session origin, split direction, and focused pane, while retaining compatibility with existing single-pane workspace files.
- The contextual sidebar now remembers its bounded width and collapsed state; clicking the active rail item collapses or reopens it, while choosing another mode reopens it without per-frame preference writes.
- Main-screen visual identity, workstation-style: terminal tabs now carry a colored session-type badge (`$` local shell, `ssh`, `sftp`) and a live status dot - green while every pane runs, amber when a background tab's panes produce output it hasn't shown yet (tmux monitor-activity style, driven by a per-terminal output counter), red once a pane's process exits - with the kind and state spelled out on hover; the toolbar gains quick actions (a Split menu for the active terminal, a multi-broadcast toggle with its warning indicator, and a right-aligned Fullscreen button); and Settings gains a UI theme picker (System default / Dark / Light) that themes the application chrome independently of the terminal color scheme and holds against desktop theme changes.
- Tab and pane management QoL: terminal tabs gain a right-click menu with Rename (inline edit; an empty name restores the pane's own title), Duplicate (reopens the same local shell/profile, saved SSH session, or SFTP terminal), Move left/right, Close, and Close other tabs; tabs can be reordered by dragging them along the strip (an insertion mark shows the drop position; a plain click still selects) or with `Ctrl+Shift+PageUp`/`Ctrl+Shift+PageDown` (clamped at the ends) while plain `Ctrl+PageUp`/`Ctrl+PageDown` keeps cycling, with focus, selections, and in-progress renames following every move; middle-clicking a tab closes it; `Ctrl+Shift+Z` (or the Split menu) temporarily maximizes the focused pane of a split tab tmux-zoom style without disturbing the divider layout underneath; and a Clear scrollback action in the terminal's Options and right-click menus drops a pane's history while preserving its live screen.
- Main-screen polish toward workstation parity: the whole-window UI scale (50-200%) is now a Settings slider persisted in prefs.json, also adjustable with `Ctrl+Shift+wheel` and applied on top of the platform's native scaling; `Ctrl+wheel` over a terminal pane zooms its font browser-style (targeting a tab profile's own font size when it has one) and `Ctrl+0` resets the font to the default, with the Ctrl-modified wheel kept away from application scrolling and mouse reporting so zooming never also scrolls the terminal or leaks wheel bytes to a remote TUI.
- Split panes and the contextual sidebar are now freely arrangeable: pane dividers can be dragged in both split directions (a new pane takes half of its neighbor, closing one redistributes its share proportionally, and neither side of a divider can shrink below 10% - double-click a divider to return to equal sizes), the sidebar edge remembers its dragged width across runs, and the sidebar itself can be collapsed and reopened from the activity rail, `Ctrl+Shift+B`, or Settings.
- Layout protection and at-a-glance state: Settings gains three independent resize locks (panel dividers, UI scale gesture, terminal font zoom gesture) so a stray mouse gesture cannot disturb a finished layout while keyboard shortcuts and the Settings controls keep working; the status bar now shows the focused pane's grid size and font, the current UI scale, and a "layout locked" indicator; `F11` toggles fullscreen (a modified F11 still reaches terminal applications); and egui's built-in browser zoom shortcut is disabled so terminal and interface zoom never fire together.
- Trust-on-first-contact: a first-contact result in the pre-connect host key check offers a "Trust key" action that writes the scanned key to known_hosts atomically (plain host or `[host]:port` pattern, never duplicating an existing entry) and re-scans so the result flips to a green match; changed keys deliberately get no such shortcut.
- Pre-connect host-key checks: a per-session "Check key" action runs a bounded ssh-keyscan in the background and classifies each presented key against known_hosts - green match, amber first-contact (verify the fingerprint out of band), or red HOST KEY CHANGED with both fingerprints shown - so trust decisions happen explicitly before connecting.
- Transfer panel management: failed transfers gain a Retry button that re-runs the original operation as a fresh queue entry (destructive retries stay pre-confirmed), and a Clear finished button prunes completed/failed/cancelled rows while leaving running and queued transfers untouched.
- Known-hosts trust recovery: the Known hosts view gains a per-entry Remove action (with explicit confirmation) that deletes a host's non-hashed entries after a legitimate host-key change, rewriting known_hosts atomically and keeping the previous contents as known_hosts.old; hashed entries, comments, and other hosts are preserved byte-for-byte.
- Per-session SSH connection options: saved sessions can enable agent forwarding (`-A`, behind an explicit warning that a root user on the remote host can use the forwarded agent while the session is open) and transport compression (`-C`, also applied to SFTP); both default off and round-trip through the session editor.
- Contextual Remote Files now follows the active saved SSH or SFTP terminal tab: remote tabs expose a session-bound connect action without leaving the terminal, connected browsers are reused only for their owning session, and local tabs cannot expose stale remote listings.
- X11 / Remote GUI display diagnostics: the workspace now classifies DISPLAY (local, SSH-forwarded, or insecure direct-remote), reports the session type, and - when xauth is available - checks that a forwarding cookie exists for the current display, surfacing colored ok/info/warning findings with actionable guidance.
- Terminal panes can split in either direction: the Split menu opens a local shell to the right (`Ctrl+Shift+D`) or below (`Ctrl+Shift+E`), while `Ctrl+Shift+Left` and `Ctrl+Shift+Right` move pane focus with wraparound.

- Drag-and-drop upload: dropping local files onto the SFTP browser while a remote session is open queues them as uploads into the current remote directory (overwriting name clashes), with a live hint showing the destination while files hover.
- Release packaging now enforces the x86_64-only policy instead of trusting artifact names: unsupported tarball/Debian labels fail before compilation, staged ELF executables must identify as little-endian ELF64 AMD x86-64, Debian metadata must be `amd64`, and CI repeats architecture inspection after extracting each artifact.
- SFTP downloads now show live progress: the transfer panel displays a running percentage and byte count for a download once its remote file size is known (polled from the growing local destination file), falling back to bytes-transferred when the total is unknown.
- Add `Ctrl++`/`Ctrl+=` and `Ctrl+-` shortcuts to adjust and persist the global terminal font size between 8 and 32 points.
- Add `Ctrl+Shift+F` to focus scrollback search in the active terminal tab.
- SFTP transfers can be cancelled and are shown in a transfer panel: the SFTP browser lists each queued/running/finished transfer with its status and, on failure, the error text; running transfers gain a Cancel button that kills the underlying sftp process mid-flight. Background transfers now run through a cancellation-aware sftp client.
- Terminal tabs can now be selected without leaving the keyboard: `Ctrl+PageDown` advances to the next tab and `Ctrl+PageUp` returns to the previous tab, wrapping at either end.
- Terminal tab lifecycle is now keyboard-first: `Ctrl+Shift+T` opens a local terminal and `Ctrl+Shift+W` closes the active terminal tab; toolbar and tab-close tooltips advertise the bindings.
- rlogin and raw-socket launchers: the Network Tools workspace can open an rlogin session (optional username) or a raw TCP socket via netcat against a strictly validated host/port, behind the same prominent insecure-protocol warning as telnet, for legacy equipment and protocol debugging.
- Remote file editing: the SFTP browser's "Edit locally" button downloads the selected remote file to a per-session temp copy, opens it in $EDITOR (or nano/vi) in an embedded terminal tab, and lists it under "Files open for editing" with an Upload-edits write-back to the original remote path. Temp paths are sanitized so a hostile remote path cannot escape the edit directory.
- Terminal rendering now installs a bundled fixed-cell OpenXterm Symbols fallback so Braille artwork, including the Hermes-agent logo, renders as glyphs without drifting from the terminal grid.
- Saved-session quick connect is now keyboard-first: press `Ctrl+K` to focus the sidebar field, filter by session, host, user, folder, or tag, and press Enter to open the exact name or first visible match.
- Terminal rows now explicitly claim pointer drag gestures, and releasing a non-empty selection publishes its text through the desktop clipboard bridge when copy-on-select is enabled.

- The SSH session editor gained a terminal-profile selector: pick a named terminal profile (or the global settings) per saved session from a dropdown; the binding round-trips through editing and is applied when the session's terminal opens.
- Session storage now loads legacy profile JSON that predates newer optional fields, applying safe SSH defaults instead of rejecting the entire saved-session file during upgrades.
- Remote desktop launch helpers: the X11 / Remote GUI workspace can open an installed VNC viewer (vncviewer, remmina) or RDP client (xfreerdp, remmina) against a strictly validated `host[:port]` target (optional RDP username), with the client's output captured in an embedded terminal tab. Mature clients are integrated rather than reimplementing the protocols.
- Custom color scheme editor: the Settings workspace can now build, edit, and remove custom terminal themes with color pickers (text, background, and the 16 ANSI slots, seeded from the standard xterm palette) instead of hand-editing prefs.json; saved schemes join the built-ins in every theme menu, with built-in names protected from being shadowed.
- Telnet launcher with insecure-protocol warnings: the Network Tools workspace can open a telnet session to a strictly validated host/port in an embedded terminal tab, behind a prominent plaintext-protocol warning, for lab gear and legacy devices that offer nothing better.
- Tunnel status viewer: the Port Forwarding workspace now shows an Active tunnels table for every forward whose session tab is open - the forward's flag/spec plus live state. Local (`-L`) and dynamic (`-D`) binds are probed on 127.0.0.1 (cached, refreshed every two seconds), so a failed forward (port collision, ssh error) is flagged as "no listener" even while the session itself is up; exited sessions and remote-side (`-R`) binds are labeled accordingly.
- Dual-pane transfer conflict handling: Upload/Download no longer silently overwrite an existing destination. When the target name already exists (checked against the remote listing for uploads, the local filesystem for downloads), the transfer is held and an explicit choice is offered - Overwrite, Save as a non-colliding name (`report (1).txt`-style, suffix before the extension), or Skip.
- Workspace restore: on exit OpenXterm records the open terminal tabs as non-secret metadata (`workspace.json` in the config directory - tab kind plus profile/session name, never hosts, credentials, or terminal contents), and the Local Terminal workspace offers a one-click "Restore last workspace" that reopens local shells, SSH sessions, and SFTP terminals in order, skipping (and reporting) tabs whose sessions no longer exist.
- Saved SSH sessions can now configure an optional jump host, username, and port directly in the session editor; SSH and SFTP emit the validated setting as a structured `-J` argument, including non-default ports.
- Saved-session tags are now editable as a normalized comma-separated list in the SSH session form, visible in the session table, and searchable from the sidebar filter; duplicate tags are removed case-insensitively.
- Command snippets (macros): saved name/command pairs managed from the Settings workspace appear in a terminal Snippets menu; selecting one pastes the command into the focused pane (or every pane while Broadcast is active). Snippets auto-run by default - trailing newlines are normalized so they execute exactly once - or can be marked edit-first to stay on the prompt for editing.
- Added a Settings workspace (the toolbar's Settings button now opens it): global color scheme, font size, copy-on-select, and output-highlighting preferences in one place, plus the on-disk locations of prefs.json and sessions.json.
- Release pipeline: the release-artifacts workflow now also builds and verifies the Debian package, and pushing a `v*` tag publishes a GitHub Release with the tarball, `.deb`, and their checksums, using the changelog's Unreleased section as release notes.
- Multi-broadcast input mirroring: a Broadcast toggle in the terminal controls mirrors typed input, pastes, and key sequences to every open terminal pane across all tabs (with a visible warning indicator while active), for running the same commands on many hosts at once.
- Terminal profiles: named presets combining a shell command, color scheme, and font size, managed from the Local Terminal workspace and persisted in `prefs.json`. Pick a profile when opening local shells, or assign one to a saved session via its terminal-profile field; unset fields fall back to the global Options-menu settings.
- The terminal font size is adjustable from the Options menu (8-32pt, default 14) and persists in `prefs.json`; the grid, cursor, selection, and mouse-reporting cell math all follow the chosen size.
- The SFTP Browser is now dual-pane: a local file browser sits beside the remote one, and one-click Upload/Download transfers the selected file or folder into the other pane's current directory (directories transfer recursively via sftp's `-r`), running on the existing background transfer queue.
- Password-authenticated sessions now connect automatically: OpenXterm wires `SSH_ASKPASS` to itself so OpenSSH fetches the keyring-stored secret at connect time (for both SSH and SFTP launches). Only the opaque `keyring://` reference travels through the environment - never the secret - and the helper answers exclusively password/passphrase prompts, refusing host-key confirmations so trust decisions are never silently approved.
- Added Debian packaging: `packaging/deb/build.sh` produces an installable `.deb` (binary, desktop entry, license/changelog docs, `libc6`/`openssh-client` dependencies) using plain `dpkg-deb`, with a checksum and an end-to-end packaging test.
- The SSH Sessions workspace gained a Known hosts view: `~/.ssh/known_hosts` entries are listed with host patterns (hashed entries flagged), key algorithm, `@revoked`/`@cert-authority` markers, and OpenSSH-style `SHA256:` fingerprints (validated against GitHub's published host key).
- Custom terminal color schemes: user-defined themes in `prefs.json` (`custom_themes`, with `[r,g,b]` triples for foreground, background, and the 16 ANSI slots) appear in the terminal Options menu alongside the built-ins and resolve by name.
- Terminal emulator overhaul, phase 3: DECOM origin mode addresses the cursor relative to the scroll margins; DECSTR (`CSI !p`) soft-resets modes/pen/margins and RIS (`ESC c`) additionally clears the screen and tab stops (scrollback preserved); SGR blink (5/25) renders as a one-second blink cycle; and terminals gained a right-click context menu with Copy selection, Select all, and Clear selection.
- Mouse wheel input over an alternate-screen app without mouse reporting (less, man) now scrolls the application by sending arrow keys (alternate-scroll behavior).
- Terminal emulator overhaul, phase 2: wide (CJK/emoji) characters now occupy two columns with correct wrapping, cursor math, and orphan-half cleanup; insert mode (IRM `CSI 4h`) shifts existing text; `CSI b` repeats the last character; tab stops are real (HTS/TBC/CBT) instead of fixed 8-column math; DECSCUSR cursor shapes render as block, underline, or bar; and double-click selects a word while triple-click selects the line (both honoring copy-on-select).
- Hardened the new selection/mouse features after review: scrollbar drags can no longer start a selection (and silently overwrite the clipboard), selections survive pane/tab closes by remapping their indexes (or clearing when their pane closes), selections stay glued to their content when the scrollback cap starts evicting old lines, split panes no longer share one scroll position (egui ID clash), and toggling Shift mid-drag can no longer leave a mouse-reporting application with a stuck button.
- The embedded terminal gained workstation-style customization and interaction: selectable color schemes (OpenXterm Dark, Solarized Dark, Monokai, Light) that recolor the 16 named ANSI slots and default foreground/background; drag-to-select text with configurable copy-on-select (Shift bypasses an application's mouse reporting, and "Copy selection now" is available from the Options menu); and optional output highlighting that marks URLs (underlined links), IPv4 addresses, and error/warning keywords in otherwise-uncolored output. All three settings persist to `prefs.json` in the config directory.
- The Local Terminal workspace gained a serial console launcher: enter a `/dev` device and baud rate (validated; default 115200) and OpenXterm opens picocom, minicom, or GNU screen - whichever is installed - in an embedded terminal tab.
- The release tarball now bundles a freedesktop `openxterm.desktop` entry under `share/applications/`, with install instructions for launcher integration.
- Terminal tabs now support split panes: a Split button opens a local shell beside the current pane(s), clicking a pane focuses it (keyboard input and scrollback search follow focus, and the focused pane is marked in multi-pane tabs), Close pane removes the focused pane, and tab labels show the pane count.
- Cursor keys honor DECCKM (`CSI ?1 h/l`): while application cursor-key mode is active, arrows and Home/End are sent in their SS3 form as vim/less expect.
- Hardened the terminal against a review's findings: DECSET/DECRST now applies every mode in a parameter list (`?1002;1006h`), private-marker CSI sequences (XTSAVE/XTRESTORE, XTSMGRAPHICS) no longer corrupt cursor/margins by falling into plain-CSI handlers, bracketed-paste sanitizing strips spliced end-markers, background tabs get their query replies and OSC 52 clipboard serviced every frame, and wheel input goes to the application instead of also scrolling the viewport while mouse reporting is active.
- Added a terminal parser throughput benchmark (`cargo bench`) with shell-output and full-screen-redraw workloads, reporting MB/s (currently ~80/~130 MB/s in debug-free release builds).
- The embedded terminal honors DECAWM (`CSI ?7 h/l`): with autowrap disabled, output overwrites the last column instead of wrapping.
- Terminal rendering is now virtualized: only the visible slice of scrollback is cloned and laid out each frame instead of the entire buffer (up to 2000 lines), keeping redraws fast with large histories.
- The embedded terminal now renders DEC special graphics (`ESC ( 0`, SO/SI): tmux panes and vim window borders draw as real box characters instead of `lqqk` letter soup. Applications can copy to the system clipboard via OSC 52 (write-only; clipboard read queries are deliberately not answered), and Alt+letter sends ESC-prefixed bytes so readline word motions work.
- The embedded terminal now reports mouse input to applications that request it (`CSI ?1000/?1002/?1003h`, SGR encoding via `?1006`): clicks, releases, and wheel scrolling reach htop, less, tmux, and vim, in both SGR and legacy X10 encodings.
- Terminal tabs now show the title the running application sets via OSC 0/2 (falling back to the spawn title), and the terminal view gained a scrollback search box that filters the buffer to matching lines with a live match count.
- Saved sessions can be exported to and imported from a JSON file from the SSH Sessions workspace. Imports merge by name: profiles whose names already exist locally (or that fail validation) are skipped, and the result reports how many were added and skipped.
- The embedded terminal now answers application queries: cursor position reports (`CSI 6n`), status reports (`CSI 5n`), and primary device attributes (`CSI c`, identifying as VT220-class). Programs that probe the terminal on startup no longer stall waiting for replies.
- The Port Forwarding workspace now lists saved sessions that configure tunnels with their `-L/-R/-D` specs and connects them in one click, and the X11 / Remote GUI workspace reports live DISPLAY/XAUTHORITY/Wayland diagnostics with helper-tool guidance instead of placeholder text.
- Added a Network Tools workspace: ping, DNS lookup, traceroute, whois, and TCP port checks run against a validated host target and open in embedded terminal tabs. Targets are strictly validated (no shell metacharacters, no option injection) before any command is built.
- The embedded terminal now supports bracketed paste (`CSI ?2004h`): pasted text is wrapped in paste markers for applications that opt in (vim no longer auto-indent-cascades pastes), with embedded end-markers stripped so clipboard contents cannot inject keystrokes.
- SFTP operations (mkdir, delete, rename, upload, download) now run on background threads: the GUI stays responsive during transfers, the status-bar transfer queue shows live running/completed/failed counts, and the remote browser refreshes automatically when an operation succeeds. Plan building also stopped contacting the remote host when every path is absolute or the session has a saved start directory - the remote home is resolved only when a relative path actually needs it.
- The embedded terminal now renders a visible cursor (inverse-video block) that honors show/hide requests (`CSI ?25 h/l`), and supports the in-line editing sequences shells depend on: insert/delete/erase character (`CSI @`/`P`/`X`), vertical position absolute (`CSI d`), and cursor save/restore (`ESC 7`/`ESC 8`, `CSI s`/`u`). Function keys F1-F12 are now sent to the PTY, so apps like htop and mc are usable.
- The embedded terminal now handles scroll regions and line editing: DECSTBM margins (`CSI r`), scroll up/down (`CSI S`/`CSI T`), insert/delete line (`CSI L`/`CSI M`), and index/next-line/reverse-index (`ESC D`/`ESC E`/`ESC M`), so full-screen apps that scroll sub-regions (vim splits, less, tmux panes) render correctly.
- The embedded terminal now supports the alternate screen buffer (`CSI ?47/?1047/?1049 h/l`): full-screen apps like vim and htop run on a separate screen, their output stays out of scrollback, and the shell's screen contents and cursor are restored on exit.
- Fixed SFTP directory listings showing phantom entries for `.` and `..`: the parser now skips them, so the browser no longer offers a broken parent-directory row that navigated to a nonexistent path.
- Fixed colon-form SGR escape parsing in the embedded terminal: `38:2::R:G:B` truecolor now renders the right color instead of a wrong one followed by a spurious style reset, and `4:3`-style underline selectors no longer switch on italic.
- Erase-line/erase-screen sequences now honor xterm semantics in two more cases: the last column is erased when the cursor is in the deferred-wrap state, and cleared cells keep the current SGR background color (back-color-erase).
- Typing into other widgets (like the session filter box) no longer also sends the keystrokes to the active embedded terminal's shell.
- The SFTP Browser workspace is now a working file browser: directory listing with type/size columns, click-to-descend navigation, Up/Home/Refresh, a jump-to-path field, and a hidden-files toggle. It browses the local filesystem through a `FileSystem` trait that a remote SFTP transport can implement to reuse the same browser and UI.
- Saved sessions gained a Duplicate action that clones a profile under a unique "(copy)" name, and embedded terminals gained a Copy-screen button that puts the scrollback plus screen text on the clipboard.
- The session form now exposes advanced SSH settings: keepalive seconds, X11 forwarding mode (off/untrusted/trusted), and port forwards entered one per line (`local|remote PORT HOST PORT`, `dynamic PORT`), all round-tripping through session editing and into the generated `ssh` command.
- Added session organization: sessions can be assigned to folders and marked as favorites from the session form, the sidebar groups sessions by folder (favorites pinned first, folders sorted, unfoldered sessions last), and a filter box searches name, host, username, folder, and tags case-insensitively.
- Embedded terminals now render ANSI colors and text attributes: 16/256-color and 24-bit SGR foreground/background, bold (brightened), italic, underline, and inverse video, using the standard xterm palette.
- Saved SSH sessions can now be edited: the session form loads an existing profile, supports renames with duplicate-name protection, and preserves fields the form does not expose (tags, port forwards, keepalive, jump hosts).
- Added an embedded terminal: local shells and saved SSH sessions now open as tabs inside the workstation window, backed by a real PTY (`portable-pty`) and a `vte`-driven screen model with scrollback, cursor addressing, and line/screen erase support.
- Added keyboard input handling for embedded terminals (printable text, Enter/Backspace/Tab, arrow and navigation keys, Ctrl-key combinations) and automatic PTY resize to fit the window.
- External terminal emulators remain as an automatic fallback when no PTY is available.
- Added a persistent SSH session store (`sessions.json` in the XDG config directory) with validation, duplicate-name protection, and atomic writes.
- Wired the SSH Sessions workspace in the GUI to the store: save new sessions from a form, list them in the sidebar, and connect or delete saved sessions.
- Connecting to a saved session launches `ssh` in a detected terminal emulator with argv-safe argument passing.
- Replaced the hardcoded `x-terminal-emulator` launcher with detection via `$OPENXTERM_TERMINAL`/`$TERMINAL` and a `$PATH` scan, honoring each emulator's exec style (`-e`, `-x`, `--`, or trailing args).
- Removed the dead `SshLaunchPlan::shell_command` API.

- Added initial project documentation, roadmap, MVP scope, architecture drafts, security drafts, and GitHub templates.
