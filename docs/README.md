# OpenXterm Documentation

This directory contains product, architecture, design, development, security, performance, and packaging documentation for OpenXterm.

User guide: `docs/user/README.md` (install, sessions, files, tunnels, security, troubleshooting, limitations, supported platforms).

Start here:

- Product roadmap: `docs/product/roadmap.md`
- MVP scope: `docs/product/mvp-scope.md`
- Feature parity matrix: `docs/product/feature-parity-matrix.md`
- Workstation UX parity: `docs/product/workstation-ux-parity.md`
- Architecture overview: `docs/architecture/system-overview.md`
- The stack, and why it is settled: `docs/architecture/adr/0003-eframe-egui-application-stack.md`
- How the app's state is laid out: `docs/architecture/adr/0004-app-state-grouped-by-concern.md`
- Windows and macOS, what works and what is missing: `docs/architecture/adr/0005-windows-and-macos.md`
- Where new logic goes: `docs/architecture/controllers.md`
- Error handling and logging: `docs/architecture/error-handling.md`
- Security threat model: `docs/security/threat-model.md`
- Development guide: `docs/development/getting-started.md`
- Agent skill configuration: `docs/agents/` (issue tracker, triage labels, domain docs)

OpenXterm is under active implementation. Major architecture changes should be recorded as ADRs, and broad UX work should satisfy the product-owner review gates in the UX parity specification.
