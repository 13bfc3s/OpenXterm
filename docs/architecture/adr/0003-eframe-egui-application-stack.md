# ADR 0003: eframe/egui Application Stack

Status: Accepted — supersedes ADR 0001

Date: 2026-09-01

## Context

ADR 0001 records a GTK4/libadwaita shell with a VTE-backed terminal widget. This
repository does not build that program and contains no trace of ever having done
so. This ADR replaces that record with the stack the code actually is.

### What the code says

`Cargo.toml` declares ten runtime dependencies: `eframe 0.28`, `portable-pty
0.8`, `vte 0.13`, `egui-phosphor 0.6`, `arboard 3`, `keyring 3`, `rustix 1`,
`unicode-width 0.1`, `serde 1`, `serde_json 1`.

There is no GTK anywhere in the dependency graph — no `gtk4`, `gtk`, `glib`,
`gio`, `gdk`, `pango`, `cairo`, `atk` or `libadwaita`, and no `-sys` crate for
any of them. Two names survive a naive grep of `Cargo.lock`, and neither is what
it looks like:

- **`vte 0.13.1`** is Alacritty's pure-Rust ANSI parser. Its entire dependency
  set is `arrayvec`, `utf8parse` and `vte_generate_state_changes`. It is a state
  machine that hands parsed actions to a `Perform` implementation. It is not
  GNOME VTE, which is a C library and a GTK widget. ADR 0001 chose the latter;
  the code uses the former, and the two share only a name.
- **`sctk-adwaita 0.8.3`** draws Wayland client-side window decorations and is
  pulled in by `winit`. Its relationship to libadwaita is the borrowed name and
  nothing else.

Every GUI backend is `dlopen`ed rather than linked. `packaging/deb/build.sh`
enumerates the seven sonames the program needs at runtime — `libEGL.so.1`,
`libGL.so.1`, `libX11.so.6`, `libX11-xcb.so.1`, `libwayland-client.so.0`,
`libwayland-egl.so.1`, `libxkbcommon.so.0` — and resolves each to a package by
asking `dpkg-query -S` rather than guessing. The renderer is glow/OpenGL:
`eframe::glow::Context` appears in the `on_exit` signature in
`src/native_window.rs`, and `wgpu` is not enabled.

### What is built on it

- **The screen model is ours.** `src/term_screen.rs` implements `vte::Perform`
  over an in-house grid of styled cells plus scrollback: alternate screen,
  DECSTBM regions, origin mode, mouse reporting modes, cursor styles, SGR colors
  including the colon subparameter form, wide-character continuation cells, and
  OSC handling bounded where `vte` itself is not.
- **The renderer is ours.** `src/term_render.rs` converts styled cells into
  `egui::text::LayoutJob`.
- **The PTY layer is a thin wrapper** over `portable-pty`.
- **The transport is OpenSSH subprocesses, not a library.** `src/ssh.rs`,
  `src/sftp.rs`, `src/launchers.rs` and `src/control_master.rs` build structured
  argv; nothing constructs a shell string.
- **The compatibility harness exists because the screen model is ours.**
  `tests/terminal_apps.rs` drives `vim`, `nano`, `less` and `tmux` through a real
  pty and compares screen state.

`src/` is 30,217 lines, covered by 685 `#[test]` functions.

### Why this ADR is retrospective, and what it cannot say

**This ADR does not recover the decision that produced this stack, because that
decision was never recorded and cannot now be reconstructed.** Three independent
facts establish it:

1. There is no maintainer memory to consult. The repository owner states they
   wrote none of this code and do not know why the stack moved off GTK4/VTE, or
   whether eframe/egui was ever regarded as settled.
2. The deciding commits are not reachable.
   `git rev-parse --is-shallow-repository` returns `true`, and the oldest
   reachable commit is `4e461ae` (2026-07-16), already titled for PR #128. ADR
   0001 is dated 2026-07-01. The window in which the stack changed is grafted
   away.
3. Nothing wrote it down at the time.
   `docs/architecture/spikes/application-stack-spike-plan.md` directs spike
   findings into an evaluation section of ADR 0001. ADR 0001 has no such
   section, and the revising ADR its own final consequence required was never
   created.

What follows is therefore a record of the stack as built, plus a statement of
what that stack observably buys and costs. Where this ADR discusses trade-offs it
describes the position the code is in today, measurable from the repository — not
the reasoning of whoever put it there. That distinction is load-bearing: a
plausible invented rationale would be worse than an admitted gap, because the
next reader would have no way to tell one from the other.

## Decision

OpenXterm's implementation stack is:

1. **Core language:** Rust, edition 2021. Unchanged from ADR 0001.
2. **Desktop UI:** `eframe`/`egui` (0.28 when this was decided, 0.36 since
   2027-01-01) — an immediate-mode GUI drawn through the
   glow (OpenGL) renderer on `glutin` and `winit`, with the X11 and Wayland
   backends `dlopen`ed at runtime. Icons from `egui-phosphor`; clipboard from
   `arboard` and, on Wayland, `smithay-clipboard` through `egui-winit`.
3. **Terminal strategy:** a hand-written emulator. `vte` parses bytes into
   actions; `src/term_screen.rs` is the screen model; `src/term_render.rs` lays
   cells out for egui; `portable-pty` owns the pty. There is no third-party
   terminal widget and no abstraction hiding one.
4. **SSH strategy:** process-backed OpenSSH for interactive sessions, invoked
   with structured argv, with connection multiplexing through
   `src/control_master.rs`. **This is ADR 0001's decision, unchanged.**
5. **SFTP strategy:** process-backed OpenSSH `sftp` in batch mode, behind the
   `SftpBatchRunner` and `SftpListingProvider` traits. **This is also ADR 0001's
   decision:** it said start process-backed and preserve the abstraction, and
   that is what exists — the traits are what the tests substitute against.
6. **Configuration and secrets:** JSON under the XDG config directory written
   through atomic private-mode helpers; secrets in the platform keyring.
7. **Packaging:** tarball and Debian package, both built and verified by CI.
   `packaging/appimage/`, `packaging/flatpak/` and `packaging/rpm/` are empty
   directories.

Decisions 4 and 5 are carried forward from ADR 0001 intact. **What this ADR
actually supersedes is decisions 2, 3 and 6 of ADR 0001, and it records that
decision 7 diverged.** Saying "ADR 0001 was wrong" would be inaccurate: over half
of it describes the program that exists.

### Settled, or provisional?

**Decisions 2 and 3 are settled.** The maintainer could not make this call, so it
is made here on the evidence and stated plainly so it can be argued with.

The reasoning is that "provisional" is only meaningful if reversal is a live
option, and it is not. ADR 0001 kept the terminal behind an abstraction precisely
so a backend could be swapped; that abstraction no longer exists, because the
screen model *is* the product. Replacing egui means rewriting every drawing site
in a 15,000-line shell; replacing the hand-written emulator with VTE means
discarding `term_screen.rs`, `term_render.rs`, the compatibility harness that
proves them, and the mouse, clipboard and OSC behaviour built on them. Neither is
a swap. Leaving them marked provisional would imply an option the code no longer
offers, and would keep four development documents hedging against a spike that
will not happen.

Concrete conditions that would justify a new ADR, rather than a standing
invitation to reconsider:

- The compatibility harness cannot be made to pass for a class of terminal
  application that the product needs, and the gap is in the screen model rather
  than in a fixable defect.
- Accessibility becomes a requirement that egui's AccessKit integration cannot
  meet. This is the weakest point of the current stack: ADR 0001 valued GTK's
  accessibility path, and an immediate-mode GUI is a genuinely harder place to
  deliver one.
- The egui version in use stops being maintained and no migration path exists.
- A packaging or platform requirement (Flatpak portals, a Wayland-only target)
  proves incompatible with `dlopen`ed GL and an OpenSSH subprocess model.

**Decision 7 is the part of ADR 0001 still genuinely open.** It named Flatpak the
preferred first polished package; three of its four named formats are empty
directories. That is unfinished work, and it is a packaging question rather than
a stack question — no ADR is needed to finish it.

## Options Compared

Recorded for what the position costs, not as a decision being taken now. ADR 0001
compared the same options prospectively; this compares them against what the code
demonstrates.

### UI Toolkit

| Option | What it buys | What it costs | Status |
| --- | --- | --- | --- |
| `eframe`/`egui` (built) | One binary whose only linked libraries are libc, libgcc_s and libm; no GTK version matrix; full control of layout and theming, which the custom terminal renderer needs; immediate-mode code that is simple to reason about per frame. | No native desktop widget vocabulary — every control is drawn. Accessibility comes from AccessKit rather than the platform. GUI libraries are `dlopen`ed, so `--version` succeeds on a machine where the window cannot open, and no smoke test built on it can prove otherwise. The UI shell became the repo's rate limiter. | **In use. Settled.** |
| Rust + GTK4/libadwaita (ADR 0001) | Native GNOME integration, mature accessibility, a Flatpak-friendly story, and VTE for free. | A large C dependency chain to package; embedding a custom renderer is harder; GNOME visual language on non-GNOME desktops. | **Superseded.** Never built. |
| Rust + Qt 6, Tauri/webview, C++/Qt, Go | As recorded in ADR 0001. | As recorded in ADR 0001. | Rejected there; nothing since changes that. |

### Terminal Backend

| Option | What it buys | What it costs | Status |
| --- | --- | --- | --- |
| `vte` parser + hand-written screen and renderer (built) | Complete control of the screen model, which is what makes the behaviour testable without a display and benchmarkable in MB/s; no GTK dependency; terminal features can be added without waiting on a widget. | The full compatibility burden — escape sequences, Unicode width, input modes, scrollback, performance — is ours. ADR 0001 called this out as the main risk of exactly this option. | **In use. Settled.** |
| VTE-backed widget (ADR 0001) | Mature, battle-tested emulation; compatibility is someone else's problem. | Ties the UI to GTK; the widget constrains what the terminal can do. | **Superseded.** |

Worth recording precisely: what was built is the option ADR 0001 listed as "Rust
parser/renderer components — Research later after VTE baseline". It was
evaluated and deferred, not overlooked. The compatibility risk ADR 0001 attached
to it is real and was answered by `tests/terminal_apps.rs`, which drives real
programs through a real pty — the test approach ADR 0001 asked for, applied to a
different backend.

## Consequences

- ADR 0001 is `Superseded by ADR 0003`. Its decision text is left intact: it
  records what was decided on 2026-07-01, which remains true of that date.
- `docs/architecture/system-overview.md` describes the real architecture instead
  of an unresolved stack choice.
- `docs/architecture/module-boundaries.md` states both the intended boundaries
  and the places the code violates them, rather than describing separation that
  does not exist.
- The four documents that opened by declaring themselves provisional pending
  stack selection — `testing.md`, `release-process.md`, `benchmarking.md`,
  `performance-budgets.md` — no longer do.
- `docs/architecture/spikes/application-stack-spike-plan.md` is kept as a record
  of a plan that was never executed, with a note saying so. Deleting it would
  remove the evidence for point 3 above.
- Accessibility is the acknowledged weak point and has no owner. It is named in
  the revisit conditions rather than left implicit.
- The `dlopen`ed GUI libraries mean the Debian package's `Depends` must stay
  derived rather than written, and any GUI smoke test needs a real display.

## Follow-up Work

- Decide the packaging story ADR 0001 left open: Flatpak, AppImage and RPM are
  empty directories.
- Give accessibility an owner and a target, or record that it is out of scope for
  now. Today it is neither.
- Declare an MSRV and check it in CI; the toolchain is currently a floating
  channel.
