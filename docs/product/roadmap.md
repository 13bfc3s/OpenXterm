# OpenXterm Roadmap

OpenXterm is a Linux-native, open-source terminal and remote-access workstation intended to deliver the integrated workstation experience commercial clients offer, natively for Linux users while improving security, performance, packaging, native desktop integration, and transparency.

## Product Principles

1. Near-parity MVP: the MVP is not a tiny prototype; it is the first release that can credibly replace integrated-workstation workflows on Linux.
2. Linux native first: respect freedesktop conventions, keyrings, Wayland/X11 realities, desktop themes, and package formats.
3. Security by default: avoid plaintext secrets, unsafe command construction, and unclear trust boundaries.
4. Performance is a product requirement: terminal rendering, startup, file transfer, and session management must be measured.
5. Feature-rich but modular: the user experience should feel integrated, while the implementation remains cleanly separated into terminal, session, SSH, SFTP, storage, network, GUI-forwarding, and packaging layers.
6. Easy installation and contribution: reproducible builds, CI, and clear developer docs.
7. Familiar workstation hierarchy: match the approved workstation information architecture and compact density without copying any product's proprietary branding or artwork.
8. Terminal correctness before decoration: configured fonts, glyph fallback, selection, and desktop clipboard behavior are release gates.
9. One production architecture: build and publish for 64-bit x86 Linux (`x86_64`/`amd64`) only; do not spend project effort on 32-bit x86 or other CPU ports without an explicit scope change.

## Milestones

### Milestone 0: Project Definition

Goal: turn the near-parity integrated-workstation-for-Linux vision into an executable project.

Deliverables:

- Product vision and project principles.
- Near-parity MVP scope.
- Feature parity matrix.
- Architecture decision shortlist.
- Security threat model draft.
- Contribution and security policies.

Exit criteria:

- The implementation team understands that MVP means the full integrated-workstation feature set, not a minimal terminal-only prototype.
- The first implementation milestone can begin without major ambiguity.

### Milestone 1: Developer Foundation

Goal: establish build/test/CI foundation and skeleton app.

Deliverables:

- Chosen language and UI toolkit.
- Skeleton app starts successfully.
- Logging and error-handling foundation.
- Unit-test framework.
- CI pipeline.
- Basic packaging proof of concept.

Exit criteria:

- Developers can clone, build, run, test, and package a minimal app.

### Milestone 2: Local Terminal Workstation

Goal: build the local terminal foundation expected from a workstation-class client.

Features:

- Launch local shell.
- Tabs.
- Split panes.
- Terminal profiles.
- Font/theme configuration.
- Copy-on-select enabled by default plus explicit copy/paste controls and real X11/Wayland clipboard verification.
- Search.
- Scrollback.
- ANSI/truecolor support.
- Unicode font fallback and cell-width correctness for box drawing, Braille, combining marks, Powerline-style glyphs, CJK, and emoji.
- Compatibility testing against common CLI tools.

Exit criteria:

- A developer can use OpenXterm for serious local shell work.

### Milestone 3: SSH Session Workstation

Goal: make OpenXterm useful for secure remote shell work.

Features:

- Create/edit/delete SSH sessions.
- Launch SSH session in terminal.
- Key-based authentication.
- SSH agent support.
- Password prompt support without plaintext storage.
- Host-key verification prompts.
- Known-host visibility.
- Jump hosts.
- Keepalive settings.
- Basic folders/tags/favorites.
- Session search.

Exit criteria:

- A user can manage and launch common SSH sessions safely and efficiently.

### Milestone 4: SFTP/File Transfer Workstation

Goal: add integrated remote file workflows comparable to a commercial workstation's.

Features:

- Browse remote files over SFTP.
- Upload/download files and folders.
- Transfer queue.
- Transfer progress.
- Conflict handling.
- Basic file operations: mkdir, rename, delete with confirmation.
- File permissions visibility.

Exit criteria:

- A user can transfer and manage remote files without leaving the app.

### Milestone 5: Power Remote Workflows

Goal: match the most important integrated-workstation power workflows.

Features:

- Port forwarding UI.
- Local, remote, and dynamic/SOCKS tunnels.
- X11 forwarding toggle and diagnostics.
- Wayland-era remote GUI guidance/integration path.
- Network tools panel.
- Import/export sessions without secrets by default.
- Secure secret storage fully integrated.

Exit criteria:

- The app covers the majority of daily remote-admin workflows.

### Milestone 6: Beta Polish and Packaging

Goal: prepare a broad beta that feels fast, secure, and polished.

Features:

- Performance benchmarking.
- Workstation shell polish following `docs/product/workstation-ux-parity.md`: compact menu/toolbar, quick connect, activity rail, contextual sidebar, colored terminal tabs, terminal-first canvas, and status strip.
- Saved-session, tools, macros/snippets, and active-SSH-file-browser sidebar modes.
- Product-owner visual comparison at 1280×720, 1920×1080, and HiDPI scale.
- Terminal glyph and clipboard compatibility pass, including the Hermes-agent Braille fixture and real Wayland/X11 clipboard round-trips.
- Accessibility pass.
- x86_64-only AppImage/Flatpak/deb/rpm packaging path with architecture assertions.
- Privacy-respecting crash/error reporting strategy, if any.
- Beta-ready documentation.

Exit criteria:

- Beta users can install and use the app with known limitations documented.

### Milestone 7: Near-Parity MVP Release

Goal: release the first OpenXterm version that can credibly replace integrated-workstation workflows for Linux users.

Requirements:

- Local terminal workstation features are stable.
- SSH session management is stable.
- SFTP/file transfer workflows are stable.
- Tunneling and remote GUI workflows are documented and usable.
- Network tools are present.
- Secure credential handling is implemented.
- No known critical security issues.
- No known data-loss bugs.
- Upgrade/migration path tested.
- UX parity acceptance gates pass, including compact workstation hierarchy, font fallback, and clipboard behavior.
- Release artifacts published.
- Docs complete.
- Security policy active.
- Issue triage process active.

Exit criteria:

- MVP release is created with changelog, artifacts, checksums, and installation documentation.

### Milestone 8: Stable v1.0

Goal: harden the near-parity MVP into a stable public release.

Requirements:

- Beta feedback addressed.
- Performance targets met or documented.
- Packaging improved across target formats.
- Security review completed.
- Accessibility pass completed.
- Documentation and troubleshooting guides mature.

Exit criteria:

- v1.0 release is published as a stable, secure, documented, open-source Linux alternative to the commercial remote-access workstations.
