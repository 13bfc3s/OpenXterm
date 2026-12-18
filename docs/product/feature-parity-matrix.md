# Feature Parity Matrix

This matrix tracks OpenXterm goals against MobaXterm and comparable Linux/remote-access tools. It is intentionally product-facing: the goal is to decide what OpenXterm must match, exceed, defer, or explicitly avoid.

## Legend

- **Target:** OpenXterm delivery intent.
  - **MVP:** required for the near-parity MVP release.
  - **Post-MVP:** valuable, but not required before the first near-parity release unless dependencies make it cheap.
  - **Beta:** packaging/polish expected before broad beta distribution.
  - **Research:** feasibility or stack decision needed before commitment.
  - **Non-goal:** intentionally excluded.
- **Priority:** P0 blocks the near-parity product, P1 is expected for strong parity, P2 is useful but deferrable, P3 is optional/nice-to-have.
- **Comparator cells:**
  - **Core:** central capability of that product.
  - **Partial:** supported, but not as an integrated/full-workstation workflow.
  - **External:** usually handled by launching/integrating another tool.
  - **No:** not a meaningful capability.
  - **N/A:** not relevant to that product category.

## Comparator Coverage

| Tool | Why it matters for OpenXterm parity |
| --- | --- |
| MobaXterm | The most feature-rich of the integrated workstations - terminal, SSH, file transfer, X11, network tools and session management in one product - and the closest thing to a complete reference for what OpenXterm is trying to be. Several design decisions here follow from it. |
| Remmina | Linux-native remote desktop/session manager reference, especially RDP/VNC/SPICE workflows. |
| Tabby | Modern cross-platform terminal with tabs, profiles, plugins, and SSH-oriented workflows. |
| Tilix | Linux terminal reference for panes, sessions, profiles, and GTK desktop integration. |
| GNOME Terminal | Baseline Linux terminal expectations and distro availability. |
| Konsole | Mature KDE terminal reference for tabs, split views, profiles, and SSH/bookmark-adjacent workflows. |
| Termius | Commercial SSH/session-management reference with polished onboarding and sync-oriented workflows. |
| Warp | Modern terminal UX reference for command palettes, blocks, AI-adjacent UX, and polished defaults. |
| SecureCRT | Enterprise-grade SSH/terminal/session-management benchmark. |

## Terminal Workstation

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Local terminal emulator | P0 | Milestone 2 | MVP | Core | No | Core | Core | Core | Core | Partial | Core | Core | Must be fast, Unicode-safe, truecolor-capable, and compatible with common TUI apps. |
| Compact integrated workstation shell | P0 | Milestone 6 | MVP | Core | Partial | Partial | Partial | No | Partial | Partial | Partial | Core | Menu/toolbar, quick connect, activity rail, contextual sidebar, colored tabs, terminal-first canvas, and status strip; see `workstation-ux-parity.md`. |
| Contextual sidebar modes | P0 | Milestone 6 | MVP | Core | Core | Partial | No | No | Partial | Partial | No | Partial | Saved sessions, tools, macros/snippets, and active SSH remote files share one resizable/collapsible sidebar. |
| Tabs | P0 | Milestone 2 | MVP | Core | Partial | Core | Core | Core | Core | Core | Core | Core | Basic workstation affordance. |
| Split panes | P0 | Milestone 2 | MVP | Core | No | Core | Core | No | Core | Partial | Partial | Core | Required for power users and MobaXterm-style workflows. |
| Profiles | P0 | Milestone 2 | MVP | Core | Partial | Core | Core | Core | Core | Core | Core | Core | Include shell, working directory, font/theme, and environment defaults. |
| Scrollback search | P0 | Milestone 2 | MVP | Core | N/A | Core | Core | Core | Core | Partial | Core | Core | Must work reliably after large output bursts. |
| Copy/paste controls | P0 | Milestone 2 | MVP | Core | Partial | Core | Core | Core | Core | Core | Core | Core | Copy-on-select ships enabled; explicit actions remain available; bracketed paste is safe; Wayland and X11 external clipboard round-trips are release tests. |
| ANSI/256-color/truecolor | P0 | Milestone 2 | MVP | Core | N/A | Core | Core | Core | Core | Core | Core | Core | Covered by terminal compatibility test plan. |
| Unicode and wide-character handling | P0 | Milestone 2 | MVP | Core | N/A | Core | Core | Core | Core | Core | Core | Core | Deterministic fallback must render box drawing, block elements, Braille (including the Hermes-agent logo fixture), combining marks, Powerline-style glyphs, CJK, and emoji with correct cell widths. |
| Mouse reporting and bracketed paste | P0 | Milestone 2 | MVP | Core | N/A | Core | Core | Core | Core | Partial | Core | Core | Needed for vim, tmux, fzf, and modern shells. |
| Session restore/workspaces | P1 | Milestone 5 | Post-MVP | Core | Partial | Partial | Partial | Partial | Partial | Core | Partial | Core | Restore non-secret layout and session metadata. |
| Macros/snippets | P2 | Post-MVP | Post-MVP | Core | No | Partial | No | No | Partial | Partial | Partial | Core | Useful, but defer until core terminal/SSH behavior is stable. |
| AI command assistance | P3 | Post-MVP | Research | No | No | Partial | No | No | No | No | Core | No | Research only; must be privacy-preserving and optional if ever added. |

## Remote Access and Session Management

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Saved SSH sessions | P0 | Milestone 3 | MVP | Core | Partial | Core | External | External | Partial | Core | Partial | Core | Include host, port, user, identity, tags, folders, and profile binding. |
| Fast session search | P0 | Milestone 3 | MVP | Core | Core | Core | No | No | Partial | Core | Partial | Core | Must scale to many saved sessions. |
| SSH key authentication | P0 | Milestone 3 | MVP | Core | Partial | Core | External | External | External | Core | Partial | Core | Support identity files and agent usage. |
| SSH agent integration | P0 | Milestone 3 | MVP | Partial | Partial | Partial | External | External | External | Partial | Partial | Core | Must not require storing private keys in OpenXterm. |
| Password prompt without plaintext storage | P0 | Milestone 3 | MVP | Core | Partial | Core | External | External | External | Core | Partial | Core | Passwords are prompted or stored only via platform keyring if explicitly enabled. |
| Host-key verification UX | P0 | Milestone 3 | MVP | Partial | Partial | Partial | External | External | External | Partial | Partial | Core | Prompts must be explicit, auditable, and resistant to unsafe habituation. |
| Known-host inspection | P1 | Milestone 3 | MVP | Partial | No | Partial | External | External | External | Partial | Partial | Core | Needed for trust debugging and safe recovery. |
| Jump hosts / ProxyJump | P1 | Milestone 3 | MVP | Core | Partial | Partial | External | External | External | Core | Partial | Core | Required for real infrastructure parity. |
| Keepalive settings | P1 | Milestone 3 | MVP | Core | Partial | Partial | External | External | External | Core | Partial | Core | Per-session settings with sane defaults. |
| Local/remote/dynamic port forwarding | P1 | Milestone 5 | MVP | Core | No | Partial | External | External | External | Core | Partial | Core | Include status visibility and safe teardown. |
| Serial console | P2 | Post-MVP | Post-MVP | Core | No | Partial | External | External | External | No | No | Core | Defer until terminal and SSH foundations are stable. |
| Telnet/rlogin/raw sockets | P2 | Post-MVP | Research | Core | Partial | Partial | External | External | External | Partial | No | Core | Support only with clear insecure-protocol warnings. |
| RDP/VNC helpers | P2 | Milestone 5 | Post-MVP | Core | Core | No | No | No | No | No | No | Partial | Launch/integration helpers, not a first-class remote-desktop clone. |

## File Transfer and Remote Files

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Integrated SFTP browser | P0 | Milestone 4 | MVP | Core | Partial | Partial | No | No | External | Core | No | Core | Core MobaXterm parity feature; a successful SSH session can expose a contextual remote browser tied to or pinned beside that terminal. |
| Upload/download files and folders | P0 | Milestone 4 | MVP | Core | Partial | Partial | No | No | External | Core | No | Core | Include progress, cancellation, and useful errors. |
| Transfer queue | P1 | Milestone 4 | MVP | Core | Partial | No | No | No | External | Core | No | Core | Needed for predictable bulk transfers. |
| Conflict handling | P1 | Milestone 4 | MVP | Core | Partial | Partial | No | No | External | Core | No | Core | Require explicit overwrite/rename/skip options. |
| Remote mkdir/rename/delete | P1 | Milestone 4 | MVP | Core | Partial | Partial | No | No | External | Core | No | Core | Destructive operations require confirmations where appropriate. |
| Remote edit | P2 | Post-MVP | Post-MVP | Core | No | Partial | No | No | External | Partial | No | Core | Requires careful temp-file, sync, and conflict semantics. |
| Drag-and-drop transfer | P2 | Beta | Post-MVP | Core | Partial | Partial | No | No | Partial | Partial | No | Partial | Polished UX feature after transfer correctness. |

## X11, Wayland, and Remote GUI Workflows

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| SSH X11 forwarding toggle | P1 | Milestone 5 | MVP | Core | No | Partial | External | External | External | Partial | Partial | Core | Provide prominent security/trust messaging. |
| Xauthority/display diagnostics | P1 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Partial | Linux-native diagnostics can be better than MobaXterm. |
| Built-in X server | P3 | Non-goal | Non-goal | Core | No | No | No | No | No | No | No | No | Linux already has X11/Wayland infrastructure; do not embed a Windows-style X server. |
| Wayland remote GUI guidance/integration | P1 | Milestone 5 | Research | No | Partial | No | External | External | External | No | No | No | Research waypipe/xpra/VNC/RDP guidance and integrations. |
| VNC/RDP launch helpers | P2 | Milestone 5 | Post-MVP | Core | Core | No | No | No | No | No | No | Partial | Prefer integration with mature clients over reimplementing protocols. |

## Network Tools and Diagnostics

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Ping/reachability check | P1 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Partial | Keep bounded and transparent. |
| DNS lookup | P1 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Partial | Useful for remote troubleshooting. |
| Traceroute/tracepath | P1 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Partial | Prefer system tools with clear errors if unavailable. |
| Whois | P2 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Partial | Optional where distro tools are unavailable. |
| Port connection tester | P1 | Milestone 5 | MVP | Core | No | No | External | External | External | No | No | Core | Bounded connect test, not stealth scanning. |
| SSH tunnel status viewer | P1 | Milestone 5 | MVP | Partial | No | Partial | No | No | No | Partial | Partial | Core | Show active forwards and failure state. |
| Stealth scanning/exploitation tooling | P0 | Non-goal | Non-goal | Partial | No | No | No | No | No | No | No | No | Explicit non-goal for safety and scope. |

## Security, Storage, and Administration

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Platform keyring secret storage | P0 | Milestone 5 | MVP | Partial | Core | Partial | N/A | N/A | Partial | Core | Partial | Core | Required: no plaintext secret storage by default. |
| Secret-free export by default | P0 | Milestone 5 | MVP | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Export session config without credentials unless user explicitly chooses otherwise. |
| Sanitized logs/diagnostics | P0 | Milestone 1 | MVP | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Already foundational; expand as features are added. |
| Safe process invocation | P0 | Milestone 1+ | MVP | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Avoid shell-string command construction for user-controlled inputs. |
| Cloud sync | P3 | Non-goal initially | Non-goal | No | No | Partial | No | No | No | Core | Partial | Partial | Defer unless a secure, optional, transparent model is designed. |
| Plugin ecosystem | P2 | Post-MVP | Post-MVP | Partial | Partial | Core | No | No | Partial | No | Partial | Partial | Requires stable trust and sandboxing model. |

## Packaging, Distribution, and Project Quality

| Feature | Priority | Target milestone | OpenXterm target | MobaXterm | Remmina | Tabby | Tilix | GNOME Terminal | Konsole | Termius | Warp | SecureCRT | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Source build instructions | P0 | Milestone 1 | MVP | N/A | Core | Core | Core | Core | Core | N/A | N/A | N/A | Required for open-source contributor workflow. |
| One easy-to-run Linux artifact | P0 | Milestone 1 | MVP | Core | Core | Core | Core | Core | Core | Core | Core | Core | Initial tarball proof of concept exists; improve toward beta packaging. |
| x86_64-only release architecture | P0 | Milestone 1+ | MVP | N/A | Partial | Partial | Partial | Partial | Partial | N/A | N/A | Partial | Production target is `x86_64-unknown-linux-gnu`; Debian uses `amd64`; CI rejects 32-bit x86 and mislabeled artifacts by inspecting binaries/packages. |
| CI build/test/lint gates | P0 | Milestone 1 | MVP | N/A | Core | Core | Core | Core | Core | N/A | N/A | N/A | Required before broad collaboration. |
| AppImage | P1 | Milestone 6 | Beta | N/A | Partial | Partial | Partial | Partial | Partial | Partial | Partial | N/A | Candidate universal package format. |
| Flatpak | P1 | Milestone 6 | Beta | N/A | Core | Partial | Partial | Core | Core | Partial | Partial | N/A | Strong Linux desktop distribution path. |
| deb/rpm packages | P1 | Milestone 6 | Beta | N/A | Core | Partial | Core | Core | Core | Partial | Partial | Partial | Automate after stack stabilizes. |
| Checksums/signing | P0 | Milestone 7 | MVP | Core | Core | Core | Core | Core | Core | Core | Core | Core | Required for release trust. |
| Performance benchmarks | P1 | Milestone 6 | Beta | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Partial | Protect startup, rendering, scrolling, and file transfer performance. |
| Accessibility pass | P1 | Milestone 6 | Beta | Partial | Partial | Partial | Partial | Core | Core | Partial | Partial | Partial | Keyboard navigation, contrast, screen-reader considerations. |
| Troubleshooting docs | P0 | Milestone 7 | MVP | Core | Core | Core | Core | Core | Core | Core | Core | Core | Include SSH, SFTP, X11/Wayland, packaging, and diagnostics. |

## Explicit Non-Goals

| Non-goal | Reason |
| --- | --- |
| Built-in Windows-style X server | OpenXterm is Linux-native; X11/Wayland integration should use the host desktop stack instead of bundling a Windows compatibility server. |
| Proprietary account requirement | The app must remain usable without cloud accounts or vendor lock-in. |
| Plaintext secret sync | Conflicts with the security model and threat model. |
| Stealth scanning or offensive tooling | Network tools should be bounded diagnostics, not recon/exploitation features. |
| Reimplementing full RDP/VNC clients for MVP | Mature Linux clients already exist; helpers/integrations are more realistic and safer. |
| Cross-platform Windows/macOS parity before Linux maturity | Linux-native quality is the differentiator and should not be diluted before v1.0. |
