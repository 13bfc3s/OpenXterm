# ADR 0001: Application Stack

Status: Superseded by ADR 0003

Date: 2026-07-01

> **Superseded on 2026-09-01 by
> [ADR 0003](0003-eframe-egui-application-stack.md).** Decisions 2 (GTK4/
> libadwaita), 3 (VTE-backed terminal widget) and the storage half of this
> record were never built; the program uses `eframe`/`egui` with a hand-written
> terminal. Decisions 4 and 5 — process-backed OpenSSH for SSH and SFTP behind a
> narrow abstraction — *were* built as written and remain in force. Decision 6's
> packaging order diverged: tarball and deb ship, Flatpak does not exist.
>
> The text below is left exactly as it was decided. It records what was chosen on
> 2026-07-01, which is still an accurate record of that date, and ADR 0003
> explains why the reasoning that changed it cannot be recovered.

## Context

OpenXterm needs a Linux-native desktop UI, high-performance terminal behavior, secure SSH/SFTP workflows, strong packaging support, and maintainable open-source development. The product target is a near-parity integrated remote-access workstation for Linux, not a small terminal-only prototype.

The initial stack must optimize for:

- Linux desktop integration.
- Terminal compatibility and performance.
- Safe SSH/SFTP behavior with clear trust prompts.
- Reproducible builds and packaging.
- Long-term maintainability for an open-source project.
- Contributor accessibility.
- Security posture.

## Decision

OpenXterm will use this initial implementation stack:

1. **Core language:** Rust.
2. **Desktop UI:** GTK4/libadwaita.
3. **Terminal strategy:** VTE-backed terminal widget for the first production terminal, wrapped behind an internal terminal abstraction.
4. **SSH strategy:** process-backed OpenSSH for interactive terminal sessions, invoked with structured arguments and explicit trust/diagnostic handling.
5. **SFTP strategy:** start with OpenSSH-compatible SFTP behavior, with a narrow abstraction that can use process-backed operations first and permit a library-backed implementation later if it proves safer or more testable.
6. **Packaging strategy:** keep source builds and the tarball proof of concept now; prioritize Flatpak as the first polished Linux desktop package, with AppImage and deb/rpm following once runtime dependencies stabilize.

This decision favors Linux-native integration and mature protocol behavior over premature custom terminal/SSH implementations. The architecture should keep seams around terminal, SSH, SFTP, and packaging so later spikes can replace a component without rewriting the product.

## Options Compared

### UI Toolkit

| Option | Strengths | Risks | Decision |
| --- | --- | --- | --- |
| Rust + GTK4/libadwaita | Best Linux-native fit; strong GNOME/freedesktop alignment; good accessibility path; works well with VTE; Flatpak-friendly; Rust core remains memory-safe. | More GNOME-oriented visual language; GTK async/state patterns require discipline; some users prefer KDE/Qt styling. | **Accepted initial UI path.** |
| Rust + Qt 6 bindings | Mature widgets; strong KDE fit; good cross-desktop story; rich UI toolkit. | Rust bindings add maturity and packaging risk; terminal widget story is less direct; Qt dependency/bundle complexity is higher. | Defer unless GTK/VTE spikes fail. |
| Rust core + Tauri/webview UI | Fast iteration; web UI ecosystem; possible polished interface. | Terminal rendering and PTY integration are higher risk; webview security surface; native accessibility/desktop integration concerns; bundle/runtime complexity. | Not initial stack. Revisit only for non-terminal companion UI if needed. |
| C++ + Qt 6 | Mature desktop stack; broad contributor familiarity in desktop apps. | Gives up Rust safety for core product; larger memory-safety burden around terminal/protocol code; less aligned with existing Rust skeleton. | Rejected for initial stack. |
| Go + GTK/Qt bindings | Simple deployment for some services; approachable language. | Desktop binding maturity, terminal embedding, and long-term GUI ergonomics are weaker for this product. | Rejected for initial stack. |

### Terminal Backend Strategy

| Option | Strengths | Risks | Decision |
| --- | --- | --- | --- |
| VTE-backed widget | Mature Linux terminal behavior; GTK integration; proven compatibility with common TUI apps; avoids premature custom renderer; pairs with GTK4/libadwaita. | Requires careful abstraction; VTE behavior constrains custom terminal effects; verify GTK4/VTE API availability and packaging. | **Accepted for first production terminal.** |
| Qt/QTermWidget-style integration | Mature in KDE ecosystem; strong fit if Qt chosen. | Less aligned with accepted GTK path; Rust/Qt binding and package complexity. | Defer. |
| Rust parser/renderer components | Maximum control; potential performance tuning; deeper automated test hooks. | High compatibility burden; large surface area for escape sequences, Unicode width, input modes, scrollback, and rendering performance. | Research later after VTE baseline. |
| Custom PTY + custom renderer | Full control and differentiated UX. | Highest risk; likely delays MVP; easy to get terminal compatibility wrong. | Rejected for MVP. |

Terminal compatibility remains a product risk. The VTE path must still pass the terminal compatibility test plan in `docs/development/testing.md`.

### SSH and SFTP Approach

| Option | Strengths | Risks | Decision |
| --- | --- | --- | --- |
| Structured OpenSSH process integration | Mature behavior; respects user SSH config, keys, agents, known_hosts, ProxyJump, algorithms, and distro security updates; lower protocol maintenance burden. | UI must carefully surface prompts/trust state; process supervision and diagnostics need strong tests; avoid unsafe shell-string construction. | **Accepted for interactive SSH MVP.** |
| Rust SSH/SFTP libraries | Better in-process control and typed APIs; potentially easier custom UI for SFTP. | Protocol maturity, host-key edge cases, auth method coverage, algorithm support, and security maintenance are substantial risks. | Research selectively, especially for SFTP. |
| Hybrid OpenSSH + library | Balances mature interactive SSH with richer file APIs where useful. | Two implementations can diverge; trust/session config must stay consistent. | **Accepted direction for later evaluation.** Start process-backed, preserve abstraction. |

OpenXterm must never hide host-key decisions or store plaintext secrets by default. SSH/SFTP integration must produce sanitized diagnostics and keep command invocation structured.

### Packaging Implications

| Package path | Strengths | Risks | Decision |
| --- | --- | --- | --- |
| Source build | Transparent and contributor-friendly. | Not enough for end users. | Keep documented. |
| Tarball | Already proven for current Rust skeleton; easy to inspect; useful for early smoke testing. | Not a polished desktop install; dependency story grows with GTK/VTE. | Keep as proof of concept. |
| Flatpak | Strong Linux desktop distribution story; sandboxing model; handles GTK/libadwaita well; good beta target. | Requires portal/sandbox work for SSH, files, keyring, and host integration. | **Preferred first polished package.** |
| AppImage | Simple single-file distribution; useful outside Flatpak-first environments. | Bundling GTK/VTE and desktop integration can be fragile; update/signing story needs work. | Secondary beta target. |
| deb/rpm | Enterprise/distro-friendly; integrates with system packages. | More packaging maintenance; matrix grows quickly. | Add after stack stabilizes. |

## Consequences

- The Rust skeleton remains the foundation.
- UI work should start with GTK4/libadwaita and VTE feasibility, not Qt/Tauri production code.
- Terminal, SSH, SFTP, and packaging modules must be wrapped behind internal interfaces to preserve replaceability.
- Early prototypes may still compare alternatives, but production code should follow this ADR unless a later ADR supersedes it.
- The spike plan in `docs/architecture/spikes/application-stack-spike-plan.md` remains useful for validating the accepted stack and opening follow-up issues, but it no longer blocks the initial architecture decision.
- If VTE, GTK4/libadwaita, or process-backed OpenSSH fails the documented success criteria, create a new ADR to revise this decision.

## Follow-up Work

- Build a GTK4/libadwaita shell prototype with VTE terminal embedding.
- Define Rust module boundaries for UI, terminal, SSH, SFTP, storage, diagnostics, and packaging.
- Add compatibility tests around PTY/session behavior as soon as terminal code exists.
- Add SSH process-invocation tests that prove structured argument handling and redacted diagnostics.
- Create a Flatpak feasibility issue once GTK/VTE dependencies enter the project.
