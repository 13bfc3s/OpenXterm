---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/mobaxterm_import.rs
description: "Session import from MobaXterm and `~/.ssh/config`, and export back to MobaXterm format"
---

# session-interop

Session import from MobaXterm and `~/.ssh/config`, and export back to MobaXterm format.

## Why this shape

Import skips what it can't map and says so (`SkippedSession`) instead of guessing.

## Shape

- import: `src/mobaxterm_import.rs:112`
- export: `src/mobaxterm_export.rs:44`
- ssh_config: `src/ssh_config.rs:16`

## Connected to

- **joins:** [session-profile](session-profile.md)

## If you change this

- **Hits:** `tests/mobaxterm_import.rs`, `tests/mobaxterm_export.rs`, `tests/ssh_config.rs`.
- **Does not hit:** The live session store format.

## Surfaces

| Surface | Role |
|---|---|
| sessions sidebar menu | user |

## See

- Source: `src/mobaxterm_import.rs`
