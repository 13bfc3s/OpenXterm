# Development Getting Started

OpenXterm has started with a minimal Rust application skeleton. The broader UI, terminal, SSH, SFTP, and packaging stack still needs to be finalized through ADRs and technical spikes.

## Prerequisites

- Rust toolchain with `cargo` and `rustc`, version 1.88 or newer (`rust-version`
  in `Cargo.toml`; CI checks the build with exactly 1.88). `rustup` installs the
  pinned stable toolchain from `rust-toolchain.toml` automatically.
- Git.
- The GUI runtime libraries. Every backend is `dlopen`ed rather than linked, so
  the toolchain does not bring them and `cargo build` succeeds without them —
  but a window cannot open, and `cargo test` fails in `packaging_deb` because
  the Debian package derives its `Depends` by asking `dpkg` which package ships
  each library, and refuses to guess a name it cannot resolve. On Debian and
  Ubuntu:

  ```bash
  sudo apt-get install --no-install-recommends \
    libegl1 libgl1 libx11-6 libx11-xcb1 \
    libwayland-client0 libwayland-egl1 libxkbcommon0
  ```

- For the terminal compatibility suite (`tests/terminal_apps.rs`), the programs
  it drives through a pty: `vim`, `nano`, `less` and `tmux`. Each test says so
  and skips when one is missing, unless `OPENXTERM_REQUIRE_COMPAT_TOOLS=1` is
  set — which CI does, so the gate cannot quietly become a no-op.

## Current Setup

1. Clone the repository.
2. Read `docs/product/roadmap.md`.
3. Read `docs/product/mvp-scope.md`.
4. Read `docs/architecture/adr/0001-application-stack.md`.
5. Pick up issues from Milestone 0 or Milestone 1.

## Build

```bash
cargo build
```

## Run

```bash
cargo run -- --help
cargo run -- --version
```

## Test

```bash
cargo test
```

## Package

```bash
packaging/tarball/build.sh
```

The first packaging proof of concept creates `dist/openxterm-<version>-linux-x86_64.tar.gz`. See `packaging/README.md` for install and verification commands.

## Format and Lint

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
```

The repository pins required Rust quality-tool components in `rust-toolchain.toml`.

## Before Coding

- Record major technical decisions as ADRs.
- Add tests with any implementation work.
- Keep security-sensitive behavior documented.
- Prefer small PRs.
