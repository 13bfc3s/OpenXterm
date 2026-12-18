# Product Information Architecture

The default information architecture follows the compact workstation hierarchy defined in `docs/product/workstation-ux-parity.md`.

## Persistent Window Regions

- Application menu and labeled primary-action toolbar.
- Quick-connect field above the left navigation area.
- Narrow activity rail plus a resizable/collapsible contextual sidebar.
- Compact terminal-tab strip and dominant terminal canvas.
- Optional compact status strip for the active session and background activity.

## Contextual Sidebar Areas

- Session manager: saved SSH/local sessions, folders, tags, favorites, state, and search.
- Active remote files: session-bound SFTP/SCP browser, operations, transfers, and optional terminal-directory following.
- Tools: grouped network, system, tunnel, remote-GUI, and helper integrations.
- Macros/snippets: create/record action and saved automation entries.

## Main Workspaces

- Terminal workspace: tabs, panes, search, command palette, and active sessions.
- File transfer: local/remote browsers, transfer queue, progress, and conflicts.
- Network tools: ping, DNS, traceroute, port checks, and tunnel status.
- Settings: terminal profiles, themes, custom colors, keyboard shortcuts, security, and storage.

## Navigation Goals

- Users should be able to launch a saved session quickly.
- Keyboard users should be able to access all major workflows.
- Connection state and trust prompts must be visible.
- Dangerous actions need clear confirmation.
- Switching sidebar modes must not close, retarget, or steal focus from active terminal tabs.
- Core actions must be available through menus, toolbars/context menus, and keyboard shortcuts.
