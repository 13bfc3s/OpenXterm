---
type: object
cluster: shell
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/controllers/mod.rs
description: "Decision modules, one file each, callable from a plain `#[test]`: no egui, no IO, one `tests/<name>.rs` each"
---

# controllers

Decision modules, one file each, callable from a plain `#[test]`: no egui, no IO, one `tests/<name>.rs` each.

## Why this shape

The shell was the repo's rate limiter; pulling decisions out is what makes them reviewable and fast to test.

## Shape

- module list: `src/controllers/mod.rs:1`
- the four rules: `docs/architecture/controllers.md:117`

## Connected to

- **owned-by:** nothing: the shell imports `openxterm::controllers::<name>` directly, never `pub use`

## If you change this

- **Hits:** The matching `tests/<name>.rs`.
- **Does not hit:** egui drawing.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/` | calls |

## See

- Source: `src/controllers/mod.rs`
