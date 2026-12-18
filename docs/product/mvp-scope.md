# MVP Scope

For OpenXterm, MVP means a full integrated remote-access workstation for Linux users, built according to the project specifications: open source, secure, extremely fast, visually polished, easy to compile or download, and feature rich.

This is a larger MVP than a typical startup-style "smallest possible product." In this project, the MVP is the first release that delivers the full integrated workstation experience natively on Linux, not merely a small terminal prototype.

The required workstation hierarchy, density, terminal typography, clipboard behavior, and visual-review gates are defined in the [Workstation UX parity specification](workstation-ux-parity.md). Functional coverage without that integrated experience is not MVP completion.

## Approval Status

This scope is approved for implementation planning based on the project-owner direction captured in GitHub issue #1: OpenXterm should target a complete Linux workstation of the kind SecureCRT and Termius represent commercially, rather than a tiny terminal-only MVP.

Rejected or explicitly deferred features are listed in [Post-MVP Enhancements](#post-mvp-enhancements) and [Non-Goals](#non-goals). Any future scope expansion should update this document, the feature parity matrix, and the roadmap together.

## MVP Definition

The MVP is complete when OpenXterm can credibly replace an integrated workstation's workflows for a Linux user. It must combine terminal, remote access, file transfer, GUI-forwarding support, network tools, session management, secure credential handling, packaging, and polished UX in one application.

## Required MVP Capabilities

### Native Linux Application

- Native Linux desktop application targeting 64-bit x86 Linux only (`x86_64-unknown-linux-gnu` / `amd64`); no 32-bit x86 release.
- Modern, polished, compact workstation UI recognizably organized like the approved workstation references while retaining original OpenXterm branding.
- Integrated menu strip, labeled action toolbar, quick-connect row, activity rail, contextual sidebar, compact terminal tabs, dominant terminal canvas, and optional status strip.
- Resizable/collapsible sidebar modes for saved sessions, tools, macros/snippets, and the active SSH file browser.
- Fast startup and responsive interaction.
- Keyboard-first workflows.
- Light/dark theme support.
- Clear settings/preferences UI.
- Works well on common Linux desktop environments.

### Terminal Workstation

- Local terminal sessions.
- Tabs.
- Split panes.
- Terminal profiles.
- Font and theme configuration.
- Scrollback.
- Search.
- Copy-on-select enabled by default, explicit copy/paste shortcuts and context-menu actions, and end-to-end X11/Wayland clipboard integration.
- ANSI/truecolor support.
- Unicode support with deterministic terminal-font fallback for box drawing, block elements, Braille patterns, combining marks, Powerline-style glyphs, CJK, and emoji.
- Visual regression coverage for the Hermes-agent Braille logo so supported glyphs never degrade into tofu squares.
- Mouse reporting.
- Bracketed paste.
- Compatibility with common CLI tools such as vim, nano, htop, tmux, less, ssh, git, and shell prompts.

### SSH and Remote Sessions

- Saved SSH sessions.
- Session folders/tags/favorites.
- Fast session search.
- SSH username, host, and port settings.
- Identity file selection.
- SSH agent support.
- Password prompt support without plaintext storage.
- Host-key verification UX.
- Known-host visibility.
- Jump hosts / ProxyJump.
- Keepalive settings.
- Per-session terminal profile.
- Local, remote, and dynamic/SOCKS port forwarding.

### File Transfer

- Integrated SFTP browser.
- Upload files and folders.
- Download files and folders.
- Transfer progress.
- Transfer queue.
- Conflict handling.
- Rename, delete, and mkdir operations with confirmations.
- File permission visibility.
- Open terminal at remote path where feasible.

### X11, Wayland, and Remote GUI Workflows

- SSH X11 forwarding toggle.
- Xauthority/display diagnostics.
- Clear documentation and UI messaging for X11 vs Wayland limitations.
- Practical Linux-native remote GUI guidance.
- Evaluation or integration path for tools such as xpra, waypipe, VNC, or RDP helpers where appropriate.

### Network Tools

- Ping or equivalent reachability check.
- DNS lookup.
- Traceroute/tracepath.
- Whois where available.
- Port connection tester.
- SSH tunnel status viewer.
- Bounded, transparent network diagnostics that avoid unsafe stealth-scanning behavior.

### Secure Storage and Security Behavior

- No plaintext secret storage by default.
- Platform keyring integration where available.
- Sanitized logs.
- Clear host-key warnings.
- Safe structured process invocation instead of shell-string command construction.
- Session export that excludes secrets by default.
- Security policy and threat model maintained in the repo.

### Packaging and Distribution

- Source build instructions.
- x86_64-only release policy enforced by executable and package-architecture inspection; 32-bit x86 artifacts are rejected.
- At least one easy-to-run Linux artifact before public MVP release.
- CI-built release artifacts.
- Checksums.
- Documented installation path.
- Packaging roadmap for AppImage, Flatpak, deb, and rpm.

### Documentation and Quality

- Installation documentation.
- Quick start.
- SSH session guide.
- SFTP guide.
- Port forwarding guide.
- X11/Wayland guide.
- Troubleshooting guide.
- Contributor docs.
- Automated tests and CI.
- Performance benchmarks for terminal-heavy workflows.

## Release Boundaries

The near-parity scope is intentionally broad, but implementation is staged so each public version has a clear boundary:

### v0.1 Developer Foundation

v0.1 proves the project can be built, tested, packaged experimentally, and run as a minimal Linux-native application. It includes the Rust application skeleton, CI, diagnostics/redaction foundation, developer documentation, and enough UI/application structure to begin vertical feature work. It is not expected to replace a full workstation's workflows.

### v0.5 Integrated Beta

v0.5 is the first broad beta target. It should include usable local terminals, tabs/splits, saved SSH sessions, core SFTP transfer flows, tunnel management, basic network tools, secure credential handling, and installation artifacts with known limitations documented. It should be suitable for adventurous users to test real workflows, but may still have incomplete polish, limited protocol breadth, and beta-quality performance tuning.

### v1.0 Stable Near-Parity Release

v1.0 is the stable release that hardens the near-parity MVP after beta feedback. It should meet the MVP definition of done, pass documented terminal compatibility and security gates, publish release artifacts with checksums, and provide mature installation, quick-start, SSH, SFTP, tunneling, X11/Wayland, troubleshooting, and contribution documentation.

## Post-MVP Enhancements

These are desirable but may follow the first near-parity MVP if needed:

- Plugin system.
- Macro recording.
- Snippets library.
- Serial console support.
- Container/Kubernetes integrations.
- Remote editor integration.
- Cloud sync, only if a secure model is designed.
- Windows/macOS support.

## Non-Goals

- A proprietary cloud account system.
- Storing secrets in syncable plaintext files.
- Unsafe network scanning or stealth recon tooling.
- Sacrificing Linux-native design to copy Windows-specific implementation details.

## MVP Definition of Done

The MVP is done when a Linux user can use OpenXterm as a polished, secure, fast, open-source, native Linux replacement for integrated-workstation workflows: local terminals, SSH sessions, tunnels, file transfer, remote GUI support, network diagnostics, saved sessions, secure credentials, and straightforward installation. Product-owner visual review must also confirm the compact workstation hierarchy, contextual sidebars, terminal tabs, typography, and information density defined in the UX parity specification; Braille glyph rendering and real Wayland/X11 clipboard round-trips must pass release QA.
