---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/credentials.rs
description: "Secrets in the desktop keyring behind a `CredentialStore` trait; `askpass` is the prompt window ssh calls"
---

# credentials

Secrets in the desktop keyring behind a `CredentialStore` trait; `askpass` is the prompt window ssh calls.

## Why this shape

A trait with an in-memory store keeps tests away from the user's real keyring.

## Shape

- `CredentialStore`: `src/credentials.rs:32`
- `KeyringCredentialStore`: `src/credentials.rs:173`
- askpass prompt: `src/askpass.rs:45`

## Connected to

- **joins:** [session-profile](session-profile.md) via `CredentialRef`

## If you change this

- **Hits:** `tests/credentials.rs`, `docs/security/secure-storage.md`.
- **Does not hit:** The session file: it holds only references.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_events.rs` | `store_credential` / `delete_credential` |

## See

- Source: `src/credentials.rs`
