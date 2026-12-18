# User Stories

These stories translate the approved primary personas into implementation-ready product outcomes. MVP stories describe the near-parity release bar; later stories guide post-MVP and beta polish without blocking the core workstation.

## MVP User Stories

### Terminal Workstation

- As a Linux user, I want to open a local shell so I can use OpenXterm as my daily terminal.
- As a power user, I want tabs and split panes so I can monitor multiple tasks at once.
- As a developer, I want terminal profiles so I can choose shell, working directory, font, theme, and environment defaults per workflow.
- As a developer, I want search and scrollback so I can inspect previous output.
- As a user with visual preferences, I want themes and fonts so the terminal is readable and pleasant.
- As a terminal-heavy user, I want vim, nano, htop, tmux, less, ssh, git, Unicode, truecolor, mouse reporting, and bracketed paste to work correctly so OpenXterm can replace my current terminal.
- As a cautious user, I want bracketed paste support so pasted commands do not execute unexpectedly.
- As a keyboard-first user, I want predictable shortcuts for tabs, panes, search, copy/paste, and command navigation so I can stay in flow.

### SSH Sessions

- As an administrator, I want to save SSH sessions so I can reconnect quickly.
- As an administrator with many hosts, I want folders, tags, favorites, and fast search so I can find the right session quickly.
- As an SRE, I want jump-host support so I can reach private infrastructure.
- As a security-conscious user, I want clear host-key prompts so I can detect unexpected server changes.
- As a security-conscious user, I want known-host visibility so I can inspect or repair trust records safely.
- As a user, I want SSH agent support so I do not need to re-enter key passphrases unnecessarily.
- As a user connecting with passwords, I want safe password prompts that do not store plaintext credentials by default.
- As a user, I want per-session terminal profile settings so local and remote workflows can have different defaults.
- As a remote operator, I want local, remote, and dynamic/SOCKS port forwarding with visible status so I can safely expose and stop tunnels.

### File Transfer

- As a remote user, I want an integrated SFTP browser so I can move files without a separate app.
- As a user transferring large files, I want progress, cancellation, and error messages so I know what happened.
- As a user moving many files, I want a transfer queue so operations are predictable.
- As a cautious user, I want confirmations for destructive remote actions.
- As a user managing remote files, I want upload, download, rename, delete, mkdir, and permission visibility so I can complete common file workflows in one app.
- As a user handling conflicts, I want explicit overwrite, rename, skip, retry, or cancel choices so file transfer never surprises me.

### Network and GUI Workflows

- As an administrator, I want port forwarding controls so I can reach remote services securely.
- As a Linux user, I want X11 forwarding support and diagnostics so remote GUI apps are understandable.
- As a Wayland user, I want clear guidance about X11, Wayland, waypipe/xpra/VNC/RDP options, and limitations so I can choose a practical remote GUI workflow.
- As a troubleshooter, I want ping, DNS, traceroute/tracepath, whois where available, and port-test tools integrated with session context.
- As a security-conscious user, I want network tools to be bounded and transparent rather than stealthy or exploit-like.

### Security, Storage, and Diagnostics

- As a security-conscious user, I want secrets stored in the platform keyring or prompted on demand so OpenXterm does not create plaintext secret files.
- As a user exporting sessions, I want exports to exclude secrets by default so I can share or back up configuration safely.
- As a user reporting a bug, I want diagnostics to redact credentials, tokens, private host details where configured, and local secret paths so reports are safe to share.
- As an administrator, I want host-key, credential, and tunnel decisions to be visible and auditable so I can understand the trust state of a connection.

### Packaging and Documentation

- As a Linux user, I want documented source builds and at least one easy-to-run artifact so I can try OpenXterm without reverse-engineering the build.
- As an enterprise Linux desktop user, I want clear installation, upgrade, troubleshooting, and security documentation so OpenXterm can be evaluated in a managed environment.
- As an enterprise Linux desktop user, I want checksums and documented installation steps so I can verify what I install.
- As a contributor, I want CI build, test, formatting, lint, and secret-scan gates so changes remain safe.
- As a contributor, I want documented build, test, lint, package, and ADR workflows so I can make changes safely.

## Later User Stories

### Terminal and Productivity Enhancements

- As a power user, I want session layout restore so I can resume a saved workstation quickly.
- As a repetitive-task user, I want snippets or macros with explicit execution prompts so I can speed up safe recurring commands.
- As a desktop user, I want optional quake/dropdown terminal behavior so I can access a shell quickly.
- As a privacy-conscious user, I want any command-assistance or AI-like feature to be optional, local-first where possible, and explicit about data flow.

### Remote Access Enhancements

- As a legacy systems administrator, I want clearly marked insecure protocol support such as telnet only when explicitly enabled, so legacy access is possible without normalizing unsafe defaults.
- As a serial-console user, I want serial session support so I can administer embedded devices or network gear.
- As a remote desktop user, I want helpers for RDP, VNC, or SPICE clients so I can launch GUI sessions alongside terminal sessions.

### File Transfer Enhancements

- As a frequent remote editor, I want safe remote-edit workflows with conflict detection and cleanup so I can edit files without manual transfer steps.
- As a desktop user, I want drag-and-drop upload/download so file transfer feels polished.
- As a bulk-transfer user, I want a persistent transfer queue with retry policy so large jobs are manageable.

### Administration, Packaging, and Ecosystem Enhancements

- As an administrator, I want deb/rpm, AppImage, and Flatpak options so I can choose the package format that fits my environment.
- As a security reviewer, I want checksums, signatures, and dependency/audit documentation for release artifacts.
- As an advanced user, I want plugin or extension points only after a trust and sandbox model is defined.
- As a user with multiple machines, I want optional cloud or file sync only if the security model is explicit and secrets remain protected.

## Non-User Stories / Out of Scope

- As a user, I should not be asked to create a proprietary hosted account to use local terminals, SSH, or SFTP.
- As a user, I should not get stealth scanning, exploitation, or evasion tooling as part of built-in network diagnostics.
- As a user, I should not have secrets silently included in exported configuration.
- As a Linux user, I should not receive a Windows-specific implementation copied at the expense of Linux-native behavior.
