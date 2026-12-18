---
type: object
cluster: release
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/logging.rs
description: "The diagnostics log and the error model (`AppError`, `Redacted`)"
---

# logging-diagnostics

The diagnostics log and the error model (`AppError`, `Redacted`).

## Why this shape

`Redacted` keeps secrets out of logs by type, not by discipline.

## Shape

- `Log`: `src/logging.rs:103`
- `AppError`: `src/diagnostics.rs:40`
- `Redacted`: `src/diagnostics.rs:4`

## Connected to

- **joins:** everything that reports errors

## If you change this

- **Hits:** `tests/logging.rs`, `tests/diagnostics.rs`.
- **Does not hit:** Terminal history.

## Surfaces

| Surface | Role |
|---|---|
| settings > logging | user |

## See

- Source: `src/logging.rs`
