# Workstation UX Parity Specification

## Purpose

OpenXterm must feel immediately familiar to anyone experienced with a commercial remote-access workstation while remaining a distinct, Linux-native, open-source product. Functional checkboxes alone are not parity: the information density, workspace hierarchy, fast session access, contextual side panels, terminal behavior, and visual polish must form one coherent workstation.

This specification records product-owner feedback and observations from five reference screenshots of a commercial remote-access workstation, reviewed on 2026-07-14. The screenshots are design references only; OpenXterm must not copy any product's trademarks, proprietary artwork, or implementation details.

## Supported Product Architecture

- Production builds and release artifacts target **64-bit x86 Linux only**: Rust target `x86_64-unknown-linux-gnu`, Debian architecture `amd64`, and artifact label `x86_64`.
- 32-bit x86 (`i686`, `i386`) is unsupported and must not be advertised, built, or accepted as a release artifact.
- Other CPU architectures are out of scope unless the project owner explicitly changes this specification.
- CI and package verification must inspect the resulting executable/package architecture rather than infer it from the build host.

## Reference Workspace Anatomy

The default workstation should reproduce the following hierarchy, adapted to Linux conventions:

1. **Application menu strip**
   - Compact text menus for Terminal, Sessions, View, Tools, Settings, Macros, and Help.
   - Settings includes configuration, keyboard shortcuts, import/export, reset, shared-session management, and session presets where those capabilities exist.
   - Menus expose the same actions as toolbars and shortcuts; important actions must not exist only as unlabeled icons.
2. **Primary icon toolbar**
   - One compact row of recognizable actions: new session, server/session browser, tools, saved sessions, view/layout, split, multi-broadcast, tunnels, packages/integrations, settings, and help.
   - Icons include short labels at normal desktop widths and accessible tooltips at every width.
   - Rare or unavailable Linux integrations may be omitted or disabled with a useful explanation.
3. **Quick-connect row**
   - A persistent quick-connect field above the sidebar for rapidly opening or filtering hosts and saved sessions.
   - Keyboard focus must be reachable with a documented shortcut.
4. **Left activity rail and contextual sidebar**
   - A narrow icon rail switches the sidebar between sessions, tools, macros/snippets, and the active connection's remote files.
   - The adjacent resizable sidebar is approximately 220–280 logical pixels by default and may be collapsed without closing terminal tabs.
5. **Terminal tab strip**
   - Compact tabs sit directly above the terminal workspace.
   - Tabs show connection type/icon, ordinal or useful status, title/host, close affordance, and active/focused state.
   - Users may assign or inherit tab colors; inactive tabs remain legible and visually distinct.
   - A trailing plus button opens a new local or saved session through a compact chooser.
6. **Primary terminal canvas**
   - The terminal dominates the window. Chrome must not consume excessive vertical space.
   - Padding is small and consistent; the visual density should support many sessions on a 1080p display.
7. **Bottom status strip**
   - A compact, optional strip shows active session identity and useful live state such as CPU, memory, network throughput, uptime/session duration, working directory or filesystem usage, and transfer/tunnel activity.
   - Expensive probes are throttled and may be disabled. Status must not reduce terminal responsiveness.

## Contextual Sidebar Modes

### Saved Sessions

- Show a hierarchical, collapsible tree of folders and sessions.
- Provide favorites, visible connection-state indicators, and immediate double-click/Enter launch.
- Search/filter must match name, host, user, folder, and tags without destroying the hierarchy.
- Drag-and-drop reordering is desirable after keyboard-accessible move operations exist.

### Tools Catalog

- Group tools under clear headings such as System, Office/Editors, Network, and Remote GUI.
- Each entry has an icon, concise label, availability state, and optional explanation of the Linux helper it launches.
- Missing helper binaries must produce an actionable installation message, not a dead control.

### Macros and Snippets

- Provide a prominent record/create action and a compact list of saved macros or snippets.
- Running a macro is explicit; destructive or auto-run behavior is never silently enabled.
- The sidebar remains usable while a terminal retains keyboard focus.

### Active SSH File Browser

- A successful SSH session can automatically expose a contextual SFTP/SCP browser in the sidebar.
- Show a compact operation toolbar, editable remote path, sortable directory listing, refresh, upload/download, mkdir, rename, delete, and transfer state.
- The browser follows the active terminal session and may optionally follow the terminal's current directory when reliably detectable.
- The user can pin a browser to a session so switching terminal tabs does not unexpectedly retarget a file operation.
- Destructive operations and overwrite conflicts retain explicit confirmation semantics.

## Visual Language and Density

- Default to a polished dark workstation theme: near-black terminal canvas, dark neutral chrome, subtle separators, and restrained accent colors.
- Use accent color for focus, selected rows, active tabs, warnings, and connection state—not as decoration on every surface.
- Keep borders and dividers thin; avoid oversized cards, large empty margins, and web-dashboard layouts.
- Default control density should approximate a professional desktop administration tool:
  - menu strip: 20–26 logical pixels high;
  - labeled toolbar: 54–72 logical pixels high;
  - tab/status rows: 24–30 logical pixels high;
  - compact lists: 20–26 logical pixels per row.
- Scale cleanly at 100%, 125%, 150%, and 200% without clipped labels, overlapping icons, or unusably small hit targets.
- Preserve Linux desktop expectations for window decoration, dialogs, keyboard navigation, clipboard, notifications, file pickers, and keyring prompts.
- OpenXterm branding and iconography must be original even where layout and workflow intentionally feel familiar.

## Terminal Typography and Glyph Coverage

Terminal text is a correctness surface, not cosmetic decoration.

- The configured terminal font family must actually control rendering; it must not be stored while the renderer silently uses a different generic family.
- Register and use a deterministic monospace fallback chain that covers at minimum:
  - ASCII and Latin scripts;
  - Unicode box drawing (`U+2500–U+257F`);
  - block elements (`U+2580–U+259F`);
  - Braille patterns (`U+2800–U+28FF`), including the Hermes-agent logo fixture;
  - combining marks;
  - common Powerline/private-use prompt glyphs where licensing permits;
  - CJK wide characters;
  - emoji fallback without corrupting cell geometry.
- Missing glyphs must fall back to another registered font rather than render as tofu squares when a bundled or system fallback contains the glyph.
- Font fallback must preserve terminal cell width. Ambiguous, combining, wide, and emoji characters require explicit width tests.
- The following fixture is a mandatory visual regression case and must render as Braille artwork, not squares:

  ```text
  ⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⣀⡀⠀⣀⣀⠀⢀⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀
  ⠀⠀⠀⠀⠀⠀⢀⣠⣴⣾⣿⣿⣇⠸⣿⣿⠇⣸⣿⣿⣷⣦⣄⡀⠀⠀⠀⠀⠀⠀
  ```

- Automated tests must validate code-point preservation and cell widths; release QA must include a screenshot or human visual check because code-point tests alone cannot prove the selected font has visible glyphs.

## Selection and Clipboard Contract

- Dragging with the primary pointer selects terminal text.
- Releasing a non-empty selection copies it to the desktop clipboard by default (copy-on-select, as terminal workstations do).
- Copy-on-select is configurable, but the shipped default is enabled.
- `Ctrl+Shift+C` and a context-menu **Copy** action copy the current selection regardless of the preference.
- `Ctrl+Shift+V`, middle-click where supported, and the context-menu **Paste** action honor bracketed-paste safety.
- Double-click selects a word; triple-click selects a logical line; Shift bypasses application mouse reporting for local text selection.
- Copy preserves visible Unicode text and sensible line breaks while omitting terminal padding cells.
- Clipboard integration must be verified end-to-end on both Wayland and X11. Updating only egui's internal copied-text field is insufficient unless an external clipboard client can read the result.
- Selecting text must not copy an empty string, lose the highlight immediately, or send mouse bytes to the remote application unless mouse reporting owns the gesture.

## Interaction and State Requirements

- Opening, closing, reordering, coloring, splitting, and restoring tabs must feel immediate and preserve the active pane.
- Sidebar mode, width/collapsed state, active workspace, open non-secret tabs, tab colors, and split layout persist across clean restarts.
- Session status uses both icon/shape and color so it remains accessible.
- Tooltips, context menus, keyboard shortcuts, and menus expose the same core actions.
- UI errors remain local to the relevant pane or operation; a failed helper or transfer must not replace the entire workspace.
- The terminal remains responsive while file transfers, tunnel probes, remote listings, or system-status probes run.

## Acceptance Gates

### P0: Blocks Broad Beta

- x86_64-only build/package policy enforced and documented.
- Compact menu/toolbar/sidebar/tab/terminal/status hierarchy implemented.
- Saved-session tree and quick-connect workflow are first-class.
- Terminal font selection is honored and Braille/box-drawing fallback renders correctly.
- Copy-on-select and explicit copy/paste pass real Wayland and X11 clipboard tests.
- Active SSH sessions expose an integrated contextual remote-file workflow.
- No major clipping or overlap at 1920×1080 across 100%, 150%, and 200% scale.

### P1: Blocks Stable v1.0

- Tools and macro/snippet sidebar modes reach parity with the reference hierarchy.
- Tab colors, activity states, status strip, and workspace persistence are polished.
- Visual comparison review passes at 1280×720, 1920×1080, and one HiDPI configuration.
- Keyboard-only navigation and accessible labels cover all core workflows.
- Terminal compatibility fixture covers Braille, box drawing, combining marks, CJK, emoji, Powerline-style prompts, and common TUI applications.

## Visual Review Process

For each broad-beta visual milestone:

1. Capture the same OpenXterm workspaces at 1920×1080: saved sessions, tools, macros/snippets, and active SSH file browser.
2. Compare hierarchy, density, alignment, contrast, and interaction—not proprietary icons or branding—against the approved reference observations.
3. Record discrepancies as issues categorized by layout, typography, terminal correctness, interaction, or accessibility.
4. Require product-owner visual approval before declaring the workstation shell polished.
