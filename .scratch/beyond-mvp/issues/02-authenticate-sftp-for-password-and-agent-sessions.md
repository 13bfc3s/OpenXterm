# Authenticate SFTP for password and agent sessions

Status: resolved

Phase: 1 · Priority: P0 (blocking) · Effort: M

Resolved: CHANGELOG, "Password-authenticated sessions can browse and transfer files"

## Problem

File browsing and transfer are entirely non-functional for any session that is
not key-based. Three independent causes, all confirmed by hand:

1. **Batch mode disables the auth methods.** `batch_args()` inserts `-b -`
   (`src/sftp.rs:71-80`), which makes OpenSSH run its ssh child with
   `BatchMode=yes`. That disables password and keyboard-interactive auth
   outright.
2. **The askpass wiring never reaches the batch spawn.** The only
   `.env()`/`.envs()`/`env_clear` calls in the whole of `src/` are
   `src/embedded_terminal.rs:99` and `:101` — the interactive PTY path.
   `src/sftp.rs:135` and `:185` spawn bare, so no `SSH_ASKPASS` and no
   `OPENXTERM_ASKPASS_REF` reach them.
3. **The connection plan ignores the auth method.**
   `SftpConnectionPlan::from_profile` (`src/sftp.rs:17-57`) branches only on
   `AuthMethod::IdentityFile` (:29-34). `Password` and `Agent` contribute no
   auth-related argv at all.

With piped stdin and no controlling TTY these invocations cannot authenticate,
so remote home resolution, every directory listing, and every queued transfer
fail for a password-auth session.

## What to do

- Pass the session environment to the batch spawn. Factor the env construction
  out of `session_env` (`src/native_window.rs:2072-2090`) so both the PTY path
  and the batch runner use one builder.
- Handle `AuthMethod::Password` and `AuthMethod::Agent` in
  `SftpConnectionPlan::from_profile`.
- Stop forcing `BatchMode` where interactive auth is required. `-b -` is being
  used for scripted command input; that is separable from `BatchMode=yes`
  (`-o BatchMode=no` alongside `-b -`, or drive the subsystem without `-b`).
  Verify which combination actually lets askpass run.

Depends on nothing. Ticket `03` covers the case where the keyring has no entry;
this ticket only has to make a *stored* credential work over SFTP.

## Done when

- A password-auth session can list a remote directory and complete an upload and
  a download.
- An agent-auth session can do the same.
- A test asserts the batch spawn receives the askpass environment.
