# Security Boundaries

OpenXterm must make trust boundaries explicit.

## Local Trust Boundary

Local terminal sessions execute commands as the current user. The app must not require elevated privileges for normal use.

## Remote Trust Boundary

SSH sessions connect to remote machines that may be untrusted or compromised. Remote output, filenames, terminal escape sequences, and file metadata must be treated as untrusted input.

## Secret Boundary

Passwords, passphrases, tokens, and private-key material must not be stored in plaintext application config. Prefer platform keyrings and references to secrets.

## Command Boundary

Session launch and helper tools must avoid unsafe string concatenation. Prefer structured process invocation APIs with explicit argv arrays.

## Clipboard Boundary

Clipboard operations can leak secrets. Consider warnings or configurable protections around remote clipboard and terminal selection behavior.

## Plugin Boundary

A plugin system is not part of the MVP. If added later, it requires a sandboxing and permission model before implementation.
