# Declare and check a minimum Rust version

Status: resolved

Phase: 5 · Priority: P3 · Effort: S · Triaged from the deferred backlog, 2026-12-17

## Problem

`Cargo.toml` has no `rust-version`, and `rust-toolchain.toml` follows the
floating `stable` channel. Anyone building from source with an older
toolchain gets a compile error instead of a clear message, and nothing notices
when the code starts needing a newer compiler.

## What to do

- Find the lowest toolchain that builds the crate (`cargo msrv` or by
  bisecting releases) and set `rust-version`.
- A CI step that builds with exactly that toolchain.
- Say it in `docs/development/getting-started.md`.

## Done when

- `rust-version` is set, CI builds with it, and the docs name it.

## Resolution

2026-12-17. `rust-version = "1.88"`, the newest any dependency declares
(`image`, `suppaftp`; read from `cargo metadata`). `cargo +1.88 check
--all-targets --locked` passes, so the crate's own code adds nothing newer. A
new CI job, "Minimum Rust version (1.88)", runs that check.
`docs/development/getting-started.md` names the version. The toolchain pin stays
`stable` for day-to-day work; the MSRV job is what holds the floor.
