# Testing Strategy

The stack is settled (see [ADR 0003](../architecture/adr/0003-eframe-egui-application-stack.md)),
so this describes how the project is tested, not how it might be.

The load-bearing choice: because the terminal screen model is hand-written
rather than a third-party widget, compatibility is proven by driving real
programs through a real pty and comparing screen state — not by feeding the
parser escape sequences we chose ourselves. An earlier suite did the latter and
stayed green through real defects.

## Current Test and Quality Commands

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked
```

The same gates run before every push through `tools/git-hooks/pre-push`, and
CI can run on a maintainer's own machine instead of GitHub's hosted runners;
see [self-hosted runner](self-hosted-runner.md).

SSH, SFTP and tunnels also have a live suite against a real server, skipped by
default; see [live SSH tests](live-ssh-tests.md).

## Required Test Categories

- Unit tests for data models, config, validation, and protocol adapters.
- Integration tests for local PTY behavior.
- SSH integration tests against controlled test servers/containers.
- SFTP integration tests for file operations and errors.
- UI smoke tests where feasible.
- Security checks for secret scanning and dependency audits.
- Performance benchmarks for terminal rendering and startup.

## Terminal Compatibility Test Plan

The terminal emulator is a core product risk. Compatibility tests must exercise behavior through a real pseudo-terminal whenever possible, then compare screen state, exit status, scrollback, and user-visible diagnostics instead of implementation details.

### Compatibility Fixtures

Maintain repeatable fixtures for:

- PTY lifecycle: spawn, resize, close, child exit propagation, signal delivery, and UTF-8 locale setup.
- Screen state capture: cursor position, alternate screen, scroll regions, wraps, tabs, erase commands, and style attributes.
- Input synthesis: printable text, control keys, bracketed paste, mouse events, function keys, modifier keys, and IME/unicode input.
- Golden recordings: deterministic command transcripts for common applications, stored without secrets or machine-specific paths.
- Environment matrix: at minimum `TERM=xterm-256color`, `TERM=xterm`, and the project-specific terminfo entry once one exists.

### Common Application Cases

Run smoke and interaction tests for these applications before declaring the terminal core stable:

| Application | Required coverage |
| --- | --- |
| `vim` | Open file, enter insert mode, type unicode text, save, split window, use search highlighting, verify alternate screen restore. |
| `nano` | Open file, edit, save, exit via control-key shortcuts, verify shortcut bar rendering. |
| `htop` | Render full-screen colored UI, handle resize, handle function keys, verify no runaway CPU while idle. |
| `tmux` | Start session, split panes, switch panes, detach/attach, verify nested alternate screen and truecolor passthrough. |
| `less` | Page through long file, search, horizontal scroll for long lines, quit, verify scrollback/alternate-screen behavior. |
| `ssh` | Connect to controlled local/container SSH server, handle known-host prompt, password/key auth prompts, remote command output, and clean disconnect. |
| `git` | Render colored `git diff`, page `git log` through the configured pager, run interactive add/patch flow where available. |

Additional regression candidates: shell prompts with OSC title changes, `readline` history/search, `fzf`, `man`, `sudo` prompts, REPLs, ncurses dialogs, and commands that emit OSC 8 hyperlinks.

### Escape Sequence Coverage

Track coverage for these sequence families:

- ECMA-48 basics: cursor movement, erase, insert/delete character/line, tab stops, scroll margins, device status reports.
- SGR text attributes: bold, dim, italic, underline variants, inverse, strike, 8/16/256 color, truecolor, reset combinations.
- Alternate screen and private modes: cursor visibility, application cursor/keypad modes, bracketed paste, mouse tracking modes.
- OSC sequences: window title, current directory hints, hyperlinks, palette changes when supported, and safe rejection of unsupported commands.
- Character sets and width: combining marks, emoji, CJK wide characters, ambiguous-width policy, zero-width joiners, invalid UTF-8 replacement.

### Stress and Scrollback Tests

Documented stress commands must be runnable locally and in CI containers when dependencies are available:

```bash
# Large deterministic output: verifies throughput, wrapping, scrollback indexing, and memory growth.
seq 1 200000

# Long lines: verifies horizontal measurement, wrapping boundaries, and copy/select behavior.
python3 - <<'PY'
for i in range(2000):
    print(f"{i:04d} " + ("0123456789abcdef" * 512))
PY

# Mixed unicode width and combining characters: verifies cell width and cursor position accounting.
python3 - <<'PY'
samples = ["ASCII", "cafe\u0301", "漢字かな", "emoji 👩‍💻🚀", "box ┌─┬─┐"]
for i in range(20000):
    print(f"{i:05d} " + " | ".join(samples))
PY

# ANSI style churn: verifies parser throughput and attribute reset correctness.
python3 - <<'PY'
colors = range(16, 232)
for row in range(5000):
    print("".join(f"\x1b[38;5;{c}m{c:03d}\x1b[0m " for c in colors))
PY

# Shell pipeline burst: verifies backpressure and UI responsiveness during sustained output.
yes "OpenXterm scrollback stress" | head -n 500000
```

Stress runs should assert that the UI remains responsive, memory stays within the active performance budget, output order is preserved, and scrollback search/copy still works after generation completes.

### Acceptance Gates

Before a terminal-core milestone is considered complete:

1. Each compatibility fixture has at least one automated regression test or a documented manual fallback with exact commands.
2. The common application table has smoke coverage in either CI containers or a documented local harness.
3. Stress commands have measured baseline runtime and peak memory on the reference development machine.
4. Failures produce redacted diagnostics suitable for issue reports.
5. Any unsupported escape sequence family is explicitly listed in release notes or milestone limitations.

## Principle

Every code feature should have tests. Every security-sensitive feature should have a security checklist.
