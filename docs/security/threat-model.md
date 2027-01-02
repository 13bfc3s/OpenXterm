# Threat Model

OpenXterm combines a terminal emulator, remote access, file transfer, session management, and future packaging/update flows. The security goal is to make common workflows safe by default while keeping risky actions explicit and reviewable.

## Assets

| Asset | Why it matters | Required protection |
| --- | --- | --- |
| SSH private keys and passphrases | Provide direct access to remote systems. | Never store raw values in app config or logs; use SSH agent or platform keyring references. |
| Passwords, API tokens, and future cloud credentials | Reusable secrets for remote systems and integrations. | Platform keyring only; redacted diagnostics; opt-in deletion/export semantics. |
| Saved session metadata | Reveals infrastructure names, usernames, hosts, tags, and workflow patterns. | Local-file permissions, export review, and no accidental telemetry. |
| Known-host trust decisions | Prevents machine-in-the-middle attacks. | Clear fingerprints, explicit change warnings, inspectable history. |
| Local and remote file contents | May include source code, customer data, or secrets. | Path clarity, no automatic execution, safe overwrite/conflict handling. |
| Terminal screen, scrollback, and clipboard content | May contain credentials or copied commands. | Redaction in reports, clipboard controls gated, configurable scrollback retention. |
| Logs, crash reports, and diagnostics | Useful for support but likely to collect sensitive context. | Structured redaction before persistence or display. |
| Release artifacts and update metadata | Compromise affects every user. | CI-built artifacts, checksums, provenance/signing plan before public releases. |

## Trust Boundaries

| Boundary | Trusted side | Untrusted or less-trusted side | Required control |
| --- | --- | --- | --- |
| Local app process to app config/database | OpenXterm code and local user account | Files that can be copied, backed up, or read by other local processes with user permissions | Store only non-secrets; set restrictive permissions; validate schema migrations. |
| App process to platform keyring | OpenXterm keyring adapter | Desktop keyring implementation and unlock state | Store secret values by scoped service/account names; handle lock/unavailable states without plaintext fallback. |
| App process to SSH/SFTP child processes | Structured argv invocation | Session fields, user-supplied hostnames, proxy/jump settings | Never invoke through a shell; validate fields; display effective target before connecting. |
| Terminal parser to remote/local command output | Renderer state machine | Arbitrary escape sequences from commands and remote hosts | Bound parser resources; gate risky OSC features; test malformed sequences. |
| File-transfer UI to remote filesystem | User intent and local destination | Remote listings, symlinks, unusual names, and overwrite prompts | Canonical path display, conflict prompts, no automatic execution. |
| UI to clipboard | Explicit user action | Remote escape sequences and hidden terminal content | Disable remote clipboard writes by default or require consent; show copied source clearly. |
| Build/release pipeline to users | Maintainers and CI configuration | Dependencies, actions, artifact hosting, mirrors | Pin/review automation, scan secrets, publish checksums, document provenance. |
| Future plugins/extensions to core app | Minimal stable API | Third-party plugin code | Defer until sandbox, permissions, and secret-access rules are designed. |

## Threats and Mitigations

### Plaintext Secret Storage

Risk: credentials leak through config files, logs, backups, crash reports, or issue reports.

Mitigations:

- Store reusable secrets only in the platform keyring or external agents.
- Store database references, labels, and keyring lookup IDs instead of raw values.
- Keep exports secret-free by default.
- Route user-facing errors and diagnostics through the redaction layer.
- Add regression tests for redaction before adding new credential-bearing fields.

### Local State and Temporary-File Exposure

Risk: other local users read session metadata or terminal history, or attacker-controlled symlinks and predictable temporary paths redirect writes into unrelated files.

Mitigations:

- Create application state directories with mode `0700` and sensitive files with mode `0600` on Linux.
- Resolve every state-directory component through anchored `openat` descriptors with `O_NOFOLLOW|O_DIRECTORY`; descriptor-relative creation, permission changes, rename, and sync prevent ancestor-symlink redirection and check/use swaps.
- Replace state through unique, create-new sibling files followed by flush and descriptor-relative atomic rename; never open the destination symlink for writing.
- Preserve the previous valid file and remove the sibling if serialization, streaming, file sync, or rename fails before replacement commits; report parent-directory sync failures as unconfirmed durability after commit.
- Open append-only history with `O_NOFOLLOW`, and stream retention rewrites through the same atomic replacement boundary.
- Stage remote edits under a cryptographically unpredictable process-owned `0700` directory, restrict completed downloads to regular `0600` files before opening an editor, and remove copies after cancellation, failure, discard, or normal application exit.
- After an abnormal process crash, staged files remain inaccessible to group/other users under the operating system temporary directory and are left to that directory's normal boot/age cleanup policy.

### SSH Command Injection

Risk: malformed session fields execute unintended local commands.

Mitigations:

- Use structured `argv` process invocation; do not build shell command strings.
- Validate hosts, ports, usernames, jump-host definitions, local paths, and tunnel specifications.
- Display the effective connection target before first connection and when settings change.
- Add review checkpoints for every feature that spawns a process.

### Host-Key Confusion

Risk: users ignore or misunderstand host-key changes and accept a machine-in-the-middle attack.

Mitigations:

- Never silently accept changed host keys.
- Display fingerprint algorithm, fingerprint value, host, port, and previous trust state.
- Provide known-host inspection and removal tools.
- Log host-key decisions without logging passwords, private keys, or passphrases.

### Malicious Terminal Output

Risk: remote output abuses escape sequences, resource consumption, title changes, hyperlinks, clipboard controls, or parser edge cases.

Mitigations:

- Treat all terminal input as untrusted data.
- Bound parser memory and CPU work per input batch.
- Keep OSC 52 clipboard writes disabled by default. When explicitly enabled, accept bounded writes only from the visible active pane; discard background-pane writes and never answer clipboard-read queries.
- Gate file drops, notifications, and other side-effecting OSC features behind user consent.
- Maintain compatibility and stress tests in `docs/development/testing.md`.
- Fuzz or property-test parser components before exposing broad escape-sequence support.

### Remote File Operation Abuse

Risk: destructive remote actions, symlink/path confusion, or hidden filenames cause data loss or local compromise.

Mitigations:

- Show full local and remote paths for copy, move, delete, and overwrite actions.
- Require confirmation for recursive deletes and overwrites.
- Do not automatically execute downloaded files.
- Preserve file permissions conservatively and explain permission changes.
- Normalize display names while preserving exact remote paths for operations.

### Credential Disclosure Through UI Features

Risk: search, scrollback, screenshots, copy, session export, or diagnostics expose credentials that appeared in a terminal.

Mitigations:

- Make diagnostic export explicit and redacted.
- Provide clear controls for scrollback size and clearing history.
- Avoid automatic cloud sync or telemetry of terminal/session data.
- Warn when copying hidden or control-character-containing text.

### Credential Recovery From Process Memory

Risk: a password stays in freed memory after use, and ends up in a core dump, in swap, or with whoever can read the process.

Mitigations:

- Hold secrets in types that wipe themselves (`credentials::CredentialSecret`, `secret_entry::SecretEntry`).
- Overwrite every small block when it is freed (`wiping_alloc`), which covers copies made by the toolkit, the clipboard, the keyring and FTP clients.
- Never give the toolkit the text of a password field: it keeps earlier versions of a field for undo.

Not covered: a password while it is in use, the clipboard itself, and `ssh`, which handles its own.

### Disclosure Of Saved Shell Output

Risk: the recent output of persistent local shells, which can hold secrets, is read from the disk, a backup or a synced settings folder.

Mitigations:

- Encrypt every checkpoint with AES-256-GCM and a random nonce, bound to its shell (`recovery`). Without a key nothing is written; there is no unencrypted fallback.
- Keep the key only in the Secret Service keyring and in the memory of OpenXterm and the shells' owners. It goes to an owner through a pipe, never in arguments or the environment.
- Delete a checkpoint when its shell is closed or ends by itself, and encrypt the ones older versions left.

Not covered: a process running as the same user while the keyring is unlocked, and the output history of remote sessions, which is off by default and not encrypted.

### Unsafe Plugins

Risk: plugins access secrets, intercept terminal content, or execute arbitrary code.

Mitigations:

- Defer plugin execution until a permission model exists.
- Require explicit capabilities for terminal read/write, file access, network access, and secret access.
- Keep plugin crashes isolated from core session state.

### Compromised Release Artifacts

Risk: users install tampered builds.

Mitigations:

- Build release artifacts in CI from tagged commits.
- Publish checksums with releases.
- Add signing/provenance before recommending broad production use.
- Keep dependency update and audit checks in CI before stable releases.

## Security-Sensitive MVP Review Checkpoints

These checkpoints must be completed before implementing or merging each feature area:

| Feature area | Review checkpoint | Minimum evidence |
| --- | --- | --- |
| Session storage | Confirm schema contains no plaintext secret fields. | Schema review plus tests for secret-free serialization/export. |
| Platform keyring integration | Confirm lock/unavailable behavior never falls back to plaintext. | Unit/integration tests with a fake keyring and documented desktop-keyring manual test. |
| SSH connection launch | Confirm no shell interpolation and validate target fields. | Tests inspecting spawned argv or adapter calls; manual connection transcript with redacted diagnostics. |
| Known-host handling | Confirm changed keys require explicit user action. | Tests for new, matching, changed, and removed host-key states. |
| Tunnels/port forwarding | Confirm local bind addresses and remote targets are visible and validated. | Validation tests and UI review of effective tunnel summary. |
| SFTP/SCP file operations | Confirm overwrite/delete/path-confusion safeguards. | Integration tests against controlled server fixtures. |
| Terminal parser/rendering | Confirm malicious escape handling and resource bounds. | Parser tests, compatibility plan coverage, and stress results. |
| Clipboard and paste | Confirm side effects require user intent. | Tests for bracketed paste, remote clipboard attempts, and warning paths. |
| Diagnostics/crash reporting | Confirm secrets are redacted before persistence or display. | Redaction regression tests and sample issue-report output. |
| Packaging/releases | Confirm artifact integrity story is documented. | CI build logs, checksums, and release checklist updates. |

## Security Requirements Before MVP

- Secure storage design is documented and implemented without plaintext secret fallback.
- Dependency auditing is added before third-party terminal/SSH/UI dependencies are adopted.
- Secret scanning remains enabled for pull requests and `main`.
- Security policy is present and references supported reporting channels.
- SSH command construction is reviewed and covered by tests.
- Terminal escape-sequence handling has automated coverage for unsafe sequences.
- Diagnostics and issue-report helpers redact secret values by default.
- Release artifacts include integrity metadata before public downloads are promoted.
