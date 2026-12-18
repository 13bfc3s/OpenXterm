---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/session_store.rs
description: "Loads and atomically saves the session profiles file"
---

# session-store

Loads and atomically saves the session profiles file.

## Why this shape

Writes go through `secure_storage` (owner-only, atomic replace) so a crash never leaves a half-written file.

## Shape

- `SessionStore`: `src/session_store.rs:79`
- `default_sessions_path`: `src/session_store.rs:55`

## Connected to

- **owns:** [session-profile](session-profile.md)
- **joins:** `src/secure_storage.rs`

## If you change this

- **Hits:** `tests/session_store.rs`; anything reading the sessions file on disk.
- **Does not hit:** `prefs.json` or `workspace.json` ([ui-prefs](../shell/ui-prefs.md), [workspace-state](../shell/workspace-state.md)).

## Surfaces

| Surface | Role |
|---|---|
| [native-workstation-model](../shell/native-workstation-model.md) | holds it |

## See

- Source: `src/session_store.rs`
