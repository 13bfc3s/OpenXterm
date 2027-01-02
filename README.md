<p align="center"><img src="assets/icons/hicolor/scalable/apps/openxterm.svg" width="128" height="128" alt="OpenXterm icon"></p>

# OpenXterm

OpenXterm is an ambitious native Linux application intended to bring the best of the integrated remote-access workstation to Linux users: terminal multiplexing, remote access, file transfer, X11/Wayland integration, network tools, and session management in one fast, secure, polished, open-source package.

## Vision

Create a Linux-native, open-source integrated remote-access workstation - drawing on what SecureCRT, Termius, Tabby, Remmina, Tilix and Konsole each do well - that is:

- Secure by default: audited dependencies, safe credential handling, sandbox-friendly design, and explicit trust boundaries.
- Extremely fast: low-latency terminal rendering, responsive UI, efficient session startup, and minimal background overhead.
- Beautiful: modern, themeable, keyboard-friendly interface with excellent fonts, tabs, panes, and session organization.
- Easy to obtain: reproducible builds plus downloadable packages/AppImage/Flatpak/deb/rpm where practical.
- Feature rich: common terminal, SSH, SFTP, tunneling, X11/Wayland forwarding, serial, VNC/RDP helpers, macros, and network tools.
- Linux native: designed around Linux desktops, package managers, freedesktop standards, Wayland/X11 realities, and local shell workflows.

## Project Status

OpenXterm is under active development with a working native workstation window (Rust + egui/eframe). Already functional today:

- An embedded terminal on a real PTY with a `vte`-driven screen model: 256/truecolor SGR (including colon-form subparameters), alternate screen, scroll regions, line/character editing, mouse reporting, bracketed paste, DEC line drawing, OSC titles and OSC 52 clipboard, cursor rendering, scrollback search, and virtualized rendering.
- Saved SSH session management: persistent profiles with folders/favorites/tags, editing, duplication, JSON import/export, identity files or keyring-backed password references, jump hosts, keepalives, X11 forwarding flags, and port forwards.
- An SFTP browser over OpenSSH batch transport with a transfer queue that runs uploads/downloads/renames/deletes on background threads.
- Network tools (ping, DNS lookup, traceroute, whois, TCP port check) with strict target validation, plus port-forwarding and X11 diagnostics workspaces.

See the [changelog](CHANGELOG.md) for detail. The roadmap below still describes where the project is heading.

## Persistent local shells

Local shells keep running after you quit, and are back the next time you start
OpenXterm. Turn this off with **Persistent local shells** in Settings; it
applies to shells you open from then on. The same OpenXterm binary runs a small
process for each shell. There is no additional package or service to install.

- Quit the application to leave shells running. Close an individual terminal
  to end its session. Moving a terminal between split panes keeps its identity.
- A workspace containing only persistent local shells reopens automatically.
  For a mixed workspace, choose **Recover previous sessions** on Home before
  opening new tabs. Saved SSH and SFTP connections still require reconnection.
- A running shell that no saved tab shows gets a tab of its own, so none is
  left running unseen.
- After a GUI crash, the next window can attach to the same running shell. A
  shell is shown by one window at a time: a second window leaves the first its
  shells. A logout, reboot, power loss or desktop session manager can stop the
  background process.
- When the process is gone, OpenXterm starts a fresh shell in the last saved
  directory if it exists. A marker separates recovered plain text from the new
  prompt. Running jobs, variables, input editing state, colours and interactive
  application state cannot be reconstructed from disk. No commands are replayed.

**Privacy.** Recent output and the working directory are saved under `recovery/`
in the OpenXterm config directory, encrypted (AES-256-GCM) with a key that is
kept in the desktop's keyring. Without a keyring, or while it stays locked,
nothing is saved: shells still keep running, but cannot be recovered after a
restart of the computer. Settings says so when that is the case. What is saved
is deleted when you close the terminal or leave the shell with `exit`.

Each session checks for changes every five seconds, even while detached, and on
disconnect. It retains up to 1,000 history lines plus the screen, limited to
approximately 256 KiB of text. Changes since the last successful checkpoint or
layout autosave can be lost.

OpenXterm 0.7.3 and older saved this unencrypted. Such files are encrypted at
the first start. A shell that an older version started and that is still running
keeps saving unencrypted until you close it; OpenXterm tells you when there is
one.

## Documentation

- **[User guide](docs/user/README.md)**: install, first session, files, tunnels, security model, troubleshooting, known limitations, supported platforms.

Start with:

- [Roadmap](docs/product/roadmap.md)
- [MVP scope](docs/product/mvp-scope.md)
- [Feature parity matrix](docs/product/feature-parity-matrix.md)
- [Workstation UX parity specification](docs/product/workstation-ux-parity.md)
- [Personas](docs/product/personas.md)
- [User stories](docs/product/user-stories.md)
- [Architecture overview](docs/architecture/system-overview.md)
- [Security threat model](docs/security/threat-model.md)
- [Development getting started](docs/development/getting-started.md)

## Initial Feature Targets

- Terminal emulator with tabs, panes, profiles, themes, search, scrollback, and GPU-accelerated rendering where appropriate.
- SSH session manager with keys, agents, jump hosts, tunnels, port forwarding, and known-host visibility.
- Integrated SFTP/SCP browser for drag-and-drop file transfer.
- X11 forwarding support and a practical Linux-native story for Wayland-era remote GUI workflows.
- Local and remote session bookmarks with import/export.
- Network utilities: ping, traceroute, port scan helpers, DNS lookup, whois, and socket testing.
- Optional integrations for RDP, VNC, serial consoles, containers, WSL-like remote contexts where relevant, and tmux/screen.
- Secure credential storage using platform keyrings rather than plaintext config files.
- Plugin/extension architecture after the core security model is clear.

## Guiding Principles

1. Native Linux first, not a Windows port.
2. Security and privacy are product features, not afterthoughts.
3. Performance must be measured and protected with benchmarks.
4. Packaging should be boring and reliable.
5. Defaults should be simple, but advanced workflows should be possible.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Major technical decisions should be captured as Architecture Decision Records under `docs/architecture/adr/`.

## Security

See [SECURITY.md](SECURITY.md). OpenXterm must not store secrets in plaintext by default.

## License

MIT License. See [LICENSE](LICENSE).

## Trademarks

OpenXterm is an independent open-source project. It is not affiliated with, endorsed by or sponsored by Mobatek or any other vendor. MobaXterm is a trademark of Mobatek, and other product names belong to their owners. They are named here and in the app only to identify compatible file formats, such as MobaXterm session import and export, or to compare features.
