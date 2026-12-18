---
type: object
cluster: release
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/updater.rs
description: "Updating from the source the binary was built from: detect install kind, check, reinstall, restart"
---

# self-update

Updating from the source the binary was built from: detect install kind, check, reinstall, restart.

## Why this shape

An install from `cargo install --git` updates by re-running that command; others use the release installer.

## Shape

- `InstallKind`: `src/updater.rs:27`
- `detect`: `src/self_update.rs:29`
- flow: `src/controllers/update_flow.rs:24`
- window state: `src/native_window/update_state.rs:18`

## Connected to

- **joins:** [packaging](packaging.md)

## If you change this

- **Hits:** `tests/updater.rs`, `tests/update_flow.rs`, `tests/release_install.rs`, `--check-update` / `--update` in `src/main.rs`.
- **Does not hit:** The release pipeline itself.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_update.rs` | update window |

## See

- Source: `src/updater.rs`
