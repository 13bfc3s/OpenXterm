# Error Handling and Logging Foundation

OpenXterm handles SSH sessions, SFTP transfers, terminal output, credentials, paths, and remote host state. Diagnostics must help developers debug failures without leaking secrets or confusing users.

## Principles

- User-facing errors must be short, actionable, and safe to display.
- Diagnostic context may contain technical details, but must not contain passwords, tokens, passphrases, private key material, or other secrets.
- Secret-bearing values must be wrapped in `Redacted` before they can reach formatting, logging, or errors.
- Error categories should map to product layers so UI and logs can route failures consistently.
- Future logging should use structured fields and avoid interpolating raw user/session data directly into log messages.

## Error Categories

The initial `ErrorKind` categories are:

- `Authentication`: login, SSH auth, key/passphrase, and agent failures.
- `Configuration`: invalid settings, missing config, malformed profiles.
- `FileTransfer`: SFTP/SCP browsing, upload, download, remote file operations.
- `Network`: DNS, reachability, port checks, tunnel setup, connection errors.
- `Ssh`: SSH process/session orchestration, host-key flows, jump hosts, forwarding.
- `Storage`: local database, migrations, session store, keyring references.
- `Terminal`: PTY/session startup, terminal compatibility, scrollback/rendering integration.

## User Message vs Diagnostic Context

`AppError` separates:

- `user_message`: safe text that may be shown directly in the UI.
- `diagnostic`: technical context for logs/debugging.

`Display` for `AppError` returns only the user-facing message. This prevents accidental exposure of implementation details in common formatting paths.

## Secret Redaction

`Redacted` stores a sensitive value but implements `Display` and `Debug` as `[REDACTED]`. Code may explicitly call `expose()` only at the boundary where the raw secret is required, such as passing a password to a secure credential API.

Tests in `tests/diagnostics.rs` assert that redacted values never reveal their content through standard formatting.

## Logging Requirements Before SSH/SFTP Work

Before implementing real SSH/SFTP flows:

1. Any password, passphrase, token, or private-key content must use `Redacted` or an equivalent secret wrapper.
2. Logs must use user-safe messages plus sanitized diagnostic context.
3. Host-key warnings must not be downgraded to generic connection errors.
4. Process execution errors must include enough context to debug argv/path issues without logging secrets.
5. File-transfer errors must include safe path context and avoid logging secret-bearing connection strings.
