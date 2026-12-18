# Application Stack Technical Spike Plan

> **Never executed. Kept as a record.**
> This plan was written to validate ADR 0001's GTK4/libadwaita + VTE choice. No
> spike report was ever produced and ADR 0001 gained no evaluation section, which
> is part of the evidence in
> [ADR 0003](../adr/0003-eframe-egui-application-stack.md) that the stack change
> went unrecorded. The program now uses `eframe`/`egui` with a hand-written
> terminal; nothing below describes work that is planned. It is retained so the
> gap stays visible rather than tidied away.

This plan defines the bounded experiments needed before accepting ADR 0001. The spikes are intentionally small and comparative: each should produce evidence, not production code.

## Rules for Every Spike

- Timebox strictly; stop when the success criteria can be answered.
- Keep throwaway prototypes outside the production code path unless a follow-up issue explicitly promotes them.
- Capture findings in `docs/architecture/adr/0001-application-stack.md` under an evaluation-results section or in a linked appendix.
- Record commands, dependencies, binary sizes, startup time notes, security concerns, accessibility notes, and packaging blockers.
- Prefer Linux-native behavior over cross-platform convenience when the two conflict.

## Evaluation Scorecard

Each spike should score candidate approaches from 1 (poor) to 5 (excellent) for:

| Criterion | What to measure |
| --- | --- |
| Terminal compatibility | vim/nano/tmux/less behavior, truecolor, resize, bracketed paste, mouse reporting, Unicode width. |
| Startup and responsiveness | Cold start, first terminal ready time, resize smoothness, large-output behavior. |
| Security posture | Secret handling, host-key visibility, process invocation safety, dependency trust, sandboxing story. |
| Linux desktop fit | Theming, keyboard navigation, accessibility, Wayland/X11 behavior, freedesktop conventions. |
| Packaging complexity | Required system dependencies, bundle size, reproducibility, AppImage/Flatpak/deb/rpm feasibility. |
| Maintainability | Binding maturity, documentation quality, contributor availability, testability, long-term risk. |

## Spike 1: UI Toolkit Feasibility

**Question:** Which UI stack can deliver a polished Linux-native workstation without blocking terminal performance or packaging?

**Candidates:**

1. Rust + GTK4/libadwaita.
2. Rust + Qt 6 bindings.
3. Rust core + Tauri/webview UI.
4. C++ + Qt 6 as a control comparison.

**Timebox:** 2 working days total, maximum 4 hours per candidate before pruning.

**Prototype scope:**

- Main window with sidebar, tab strip, split-pane placeholder, command palette placeholder, and settings dialog placeholder.
- Dark/light theme check.
- Keyboard navigation through major regions.
- Basic accessibility inspection with available Linux tooling.
- Minimal startup-time measurement from launch to visible window.

**Success criteria:**

- At least two candidates can render the shell of the product UI with tabs, panes, and session navigation.
- Packaging blockers and required native dependencies are known for each candidate.
- ADR 0001 can identify a preferred UI path or a smaller follow-up spike.

**Evidence to capture:** screenshots, dependency list, binary/bundle size, startup notes, theming/accessibility notes, and developer-experience concerns.

## Spike 2: Terminal Rendering and Widget Strategy

**Question:** Should OpenXterm embed an existing terminal widget, build around a terminal parser/renderer crate, or integrate with a mature external terminal component?

**Candidates:**

1. GTK/VTE integration.
2. Qt terminal widget or QTermWidget-style integration.
3. Rust terminal parser/renderer path using crates such as `alacritty_terminal`-style components where licensing and embedding fit.
4. PTY backend with custom renderer prototype as a risk benchmark.

**Timebox:** 3 working days total.

**Prototype scope:**

- Spawn a local shell through a real PTY.
- Run the terminal compatibility smoke commands from `docs/development/testing.md`.
- Exercise resize, scrollback, copy/paste, truecolor, alternate screen, bracketed paste, mouse reporting, and Unicode width.
- Emit redacted diagnostics on child-process or PTY failure.

**Success criteria:**

- A candidate can run `vim`, `nano`, `tmux`, `less`, colored `git diff`, and unicode stress output without obvious rendering failures.
- The path supports automated regression tests or a credible harness plan.
- Performance risks for large output and scrollback are understood.

**Evidence to capture:** command transcript, compatibility failures, CPU/memory notes for stress commands, license/dependency review, and testability assessment.

## Spike 3: SSH Integration Strategy

**Question:** Which SSH approach provides safe host-key handling, key/agent auth, jump hosts, forwarding, diagnostics, and maintainability?

**Candidates:**

1. Invoke system OpenSSH with carefully structured arguments and PTY integration.
2. Use a Rust SSH library for protocol-level control.
3. Hybrid approach: OpenSSH for interactive terminal sessions; library support for metadata and future non-interactive operations.

**Timebox:** 2 working days total.

**Prototype scope:**

- Connect to a controlled local/container SSH server.
- Test key auth, password prompt behavior, known-host prompt visibility, host-key mismatch behavior, ProxyJump/jump-host path, and local port forwarding.
- Verify no command construction uses unsafe shell-string interpolation.
- Capture diagnostics with secrets redacted.

**Success criteria:**

- At least one approach preserves OpenSSH-grade compatibility while exposing enough UI state for safe prompts and diagnostics.
- Host-key trust decisions are visible and auditable.
- ADR 0001 can state whether SSH should be process-backed, library-backed, or hybrid for the MVP.

**Evidence to capture:** connection commands, failure modes, redaction proof, host-key prompt screenshots/logs, and maintenance/security tradeoffs.

## Spike 4: SFTP Integration Strategy

**Question:** How should OpenXterm provide integrated file browsing and transfer without unsafe credential handling or fragile sync behavior?

**Candidates:**

1. SFTP subsystem through system `sftp`/OpenSSH process control.
2. Rust SSH/SFTP library integration.
3. Hybrid approach using OpenSSH connection settings plus library/process-backed file operations.

**Timebox:** 2 working days total.

**Prototype scope:**

- Connect to a controlled local/container SSH server.
- List directories, upload, download, rename, mkdir, delete, cancel a transfer, and handle conflicts.
- Simulate network interruption and permission-denied errors.
- Confirm progress reporting and redacted diagnostics.

**Success criteria:**

- A candidate can perform basic file operations with clear error messages and no plaintext secret storage.
- Transfer cancellation and conflict handling have a credible implementation path.
- ADR 0001 can choose or narrow the SFTP approach.

**Evidence to capture:** operation transcript, error cases, progress/cancellation notes, dependency/security review, and test harness plan.

## Spike 5: Packaging Feasibility

**Question:** Can the preferred stack produce installable Linux artifacts without an unreasonable dependency or bundle-size burden?

**Candidates:**

1. Source build plus tarball proof of concept.
2. AppImage.
3. Flatpak.
4. deb/rpm packages.

**Timebox:** 2 working days after a UI/terminal candidate is narrowed.

**Prototype scope:**

- Package the current minimal app plus selected UI/runtime dependencies.
- Run the artifact on a clean Linux container/VM or documented clean environment.
- Check binary/bundle size, runtime library requirements, desktop file/icon needs, update/signing path, and sandbox implications.

**Success criteria:**

- At least one artifact can be installed or run in a clean Linux environment.
- The selected stack has a credible path to AppImage or Flatpak plus future deb/rpm packages.
- Packaging constraints feed back into ADR 0001 before final acceptance.

**Evidence to capture:** build commands, artifact paths, install/run transcript, dependency list, bundle size, and known blockers.

## ADR 0001 Integration

When a spike completes, update ADR 0001 with:

```markdown
## Spike Results

| Spike | Date | Candidates tested | Result | Follow-up issues |
| --- | --- | --- | --- | --- |
| UI toolkit | YYYY-MM-DD | GTK4/libadwaita, Qt 6, Tauri | <summary> | #<issue> |
```

ADR 0001 should not be accepted until the UI toolkit, terminal strategy, SSH strategy, SFTP strategy, and packaging feasibility rows have enough evidence to justify the selected stack.

## Recommended Execution Order

1. UI toolkit feasibility.
2. Terminal rendering/widget strategy.
3. SSH integration strategy.
4. SFTP integration strategy.
5. Packaging feasibility for the leading stack candidate.
6. ADR 0001 decision update.
