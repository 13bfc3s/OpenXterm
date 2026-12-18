---
type: object
cluster: sessions
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: src/sessions.rs
description: "A saved session: host, user, auth method, kind, forwards, X11, tags"
---

# session-profile

A saved session: host, user, auth method, kind, forwards, X11, tags. Code name `SessionProfile`.

## Why this shape

Secrets are held as a `CredentialRef`, never a value, so the session file can be exported and shared.

## Shape

- `SessionProfile`: `src/sessions.rs:301`
- `SessionKind`: `src/sessions.rs:38`
- `CredentialRef`: `src/sessions.rs:18`
- editor form: `src/native_window/session_form.rs:7`

## Connected to

- **owned-by:** [session-store](session-store.md)
- **joins:** [credentials](credentials.md), [tunnels](tunnels.md), [host-keys](host-keys.md)
- **looks-like-but-is-not:** a terminal tab: one profile can open many tabs

## If you change this

- **Hits:** session file format, MobaXterm import/export, ssh_config import, the wizard, `tests/sessions.rs`, `tests/session_profile.rs`.
- **Does not hit:** The keyring: only the reference string changes.

## Surfaces

| Surface | Role |
|---|---|
| `src/native_window/app_session_wizard.rs` | writes |
| `src/native_window/app_sessions_sidebar.rs` | reads |

## See

- Source: `src/sessions.rs`
