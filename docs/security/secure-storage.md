# Secure Storage

OpenXterm must separate non-secret configuration from secrets. The default rule is simple: if disclosure would give access to a remote system, decrypt data, impersonate a user, bypass a trust prompt, or materially increase blast radius, it is a secret and must not be stored in app config.

## Storage Classes

| Storage class | Examples | Allowed location | Notes |
| --- | --- | --- | --- |
| Public/default settings | Theme, font, terminal profile defaults, UI layout, feature flags | App config/database | Safe to export. |
| Session metadata | Session names, tags, folders, hostnames, ports, usernames, default local paths, proxy labels | App config/database | Not secret, but privacy-sensitive; export with user review. |
| Trust metadata | Known-host aliases, fingerprint algorithm/value, first-seen timestamp, last-confirmed timestamp | Dedicated known-host store or app database | Must be inspectable; changed trust state requires explicit user action. |
| Secret references | Keyring service/account IDs, SSH key file path, agent identity labels | App config/database | Reference only; never include raw secret value. |
| Secret values | Passwords, tokens, private-key passphrases, OAuth refresh tokens, recovery codes, future cloud credentials | Platform keyring, SSH agent, or external secret provider | No plaintext app-config fallback. |
| Ephemeral secrets | One-time passwords, sudo prompts, pasted passwords, temporary auth challenge responses | Process memory only | Clear as soon as practical; never persist or include in diagnostics. |

## Non-Secret Configuration

This data may live in SQLite or another structured local store:

- Session names.
- Hosts and ports.
- Usernames.
- Tags, folders, favorites, and sort order.
- Terminal profile settings.
- Theme settings.
- Non-secret SSH options such as compression, keepalive, and preferred authentication method.
- Paths to key files, as long as passphrases and key material are not copied into the database.

Non-secret does not mean non-private. Exports and diagnostics must make clear that metadata can reveal infrastructure and workflow details.

## Secret Data

Secrets must use the platform keyring where possible, such as libsecret/GNOME Keyring or KWallet-compatible storage. The application database should store references, not raw secret values.

Examples:

- Passwords.
- API tokens.
- Private-key passphrases.
- OAuth refresh tokens.
- Future cloud credentials.
- Encrypted export passphrases.
- Any credential typed into a prompt and marked reusable.

OpenXterm must not create a plaintext fallback when the platform keyring is unavailable. Instead it should:

1. Explain that the keyring is locked, missing, or unsupported.
2. Offer to continue with an ephemeral in-memory secret for the current session where safe.
3. Offer setup documentation for supported keyrings.
4. Refuse to save reusable secrets until secure storage is available.

## Keyring Reference Model

A stored secret reference should include only lookup metadata:

- Secret kind, for example `ssh-password`, `ssh-key-passphrase`, or `api-token`.
- Stable session or account ID.
- Display label safe for UI, for example `alice@example.com`.
- Keyring service namespace, for example `org.openxterm.OpenXterm`.
- Created/updated timestamps.

The referenced keyring entry should contain the raw secret and minimal attributes required for lookup. Keyring labels must not contain passwords, tokens, or private key contents.

## File Permissions and Local Stores

- App config/database files should be created with user-only permissions where the platform supports it.
- Backups and exports must be secret-free unless an encrypted export format has been explicitly designed and reviewed.
- Logs and diagnostics must go through the redaction layer before persistence.
- Temporary files for transfers, previews, or diagnostics must avoid predictable names and must be deleted when no longer needed.

## Export Policy

Session export must exclude secrets by default. A normal export may include:

- Session names and folders.
- Hosts, ports, usernames, and tags.
- Terminal profile/theme choices.
- Non-secret connection options.
- Secret reference labels that help the user relink credentials after import.

A normal export must not include:

- Passwords.
- Tokens.
- Private-key passphrases.
- Raw private keys.
- Encrypted blobs whose review story is unclear.
- Terminal scrollback or clipboard contents unless the user separately opts in.

Any encrypted export format must be designed before implementation and reviewed for key derivation, authenticated encryption, metadata leakage, recovery story, and compatibility with future versions.

## Implementation Requirements

- New config fields must be classified as `public`, `metadata`, `secret-reference`, or `secret-value` during review.
- Serialization tests must prove app config does not include secret values.
- Diagnostic tests must prove secret values are redacted from errors, logs, and issue-report output.
- Keyring adapters must have fake-backend tests for create, read, update, delete, locked, missing, and denied states.
- UI flows must distinguish between saving a reusable secret and using an ephemeral one-time secret.
- Import must never silently bind an imported session to an existing secret with a matching label; the user must confirm relinking.
- Deleting a session should offer to remove associated keyring secrets when OpenXterm owns those entries.
