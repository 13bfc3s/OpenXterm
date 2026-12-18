# Fall back to an interactive password prompt

Status: resolved

Phase: 1 · Priority: P0 (blocking) · Effort: M

Resolved: CHANGELOG, "A password prompt appears when the keyring cannot answer"

## Problem

Password sessions are a dead end whenever the keyring cannot answer.
`session_env` (`src/native_window.rs:2072-2090`) sets `SSH_ASKPASS`,
`OPENXTERM_ASKPASS_REF` and `SSH_ASKPASS_REQUIRE=force` for every password
session carrying a credential reference. `=force` makes OpenSSH bypass the TTY
entirely, so there is no prompt to fall back to. `run_askpass`
(`src/main.rs:9-11`, `:76-86`) either prints the secret or calls
`std::process::exit(1)` — there is no interactive path.

So if the keyring entry is missing, locked, or was deleted, authentication fails
with nowhere for the user to type. There is also no way to save a session as
"prompt me every time", which the MVP requires: *"Password prompt support
without plaintext storage"* (`docs/product/mvp-scope.md`, SSH and Remote
Sessions).

## What to do

- When the askpass helper finds no stored secret, prompt the user rather than
  exiting non-zero.
- Allow a password session to be saved with no stored credential at all, so
  prompting is the normal path rather than an error recovery.
- Keep the secret out of argv and out of any file. It should travel from the
  prompt to the helper's stdout and nowhere else.
- Do not weaken `SSH_ASKPASS_REQUIRE=force` — forcing askpass is what keeps the
  password off the PTY. The fix is to make the helper interactive, not to let
  OpenSSH prompt.

## Done when

- A password session with no keyring entry prompts and connects.
- Cancelling the prompt fails the connection cleanly with a message that says
  what happened.
- Nothing writes the secret to disk, argv, or the log.

## Decided: the helper opens its own window

Settled 2026-08-22. The helper draws its own minimal eframe window with a masked
field, as `ssh-askpass` and its GTK and KDE variants do. No IPC, no socket to
authenticate, nothing to get wrong when the workstation is not running, and it
works for every `ssh` and `sftp` OpenXterm spawns rather than only those started
from the GUI. The cost is a second window that will not match the main app's
chrome, which was judged acceptable.

Rejected: round-tripping to the main process over a unix socket (one coherent
UI, but needs an auth handshake so no other local process can ask for secrets,
and fails when the app is not running); and dropping
`SSH_ASKPASS_REQUIRE=force` so ssh prompts on the pty (almost no code, but puts
the password on the pty, which is the thing forcing askpass prevents).

## Comments

- 2026-08-22: Done. `src/askpass.rs` opens the helper's own small window with a
  masked field; Enter or **Unlock** submits, Escape or **Cancel** rejects.

  The resolution order is keyring first, window only when the keyring has no
  answer — a reference that was never stored, was deleted, or sits behind a
  locked keyring all now fall through to the prompt instead of exiting 1. A
  password session saved with a reference but nothing stored under it is the "ask
  me every time" case, and it is the normal one: the session form generates a
  keyring reference for every password session (`default_keyring_reference`,
  `src/native_window.rs:147`) and `validate` requires one
  (`MissingCredentialReference`, `src/sessions.rs:582-587`), so a profile with no
  reference at all cannot be saved through the UI. `askpass_env` still emits the
  handshake with an *empty* `OPENXTERM_ASKPASS_REF` when a profile carries no
  reference, which keeps a programmatically built one working, but that is a
  defensive path rather than the product behaviour. The variable still has to be
  present either way, because its presence is what puts the binary into askpass
  mode, and without the handshake OpenSSH falls back to the pty — the thing `SSH_ASKPASS_REQUIRE=force` exists to stop.
  So force stays.

  Two properties worth naming:

  - **Cancelling fails the authentication.** An empty box is treated as a
    cancellation for the same reason. See the 2026-08-27 correction below for
    what cancelling actually costs — this line was too optimistic.
  - **The non-secret guard now covers the interactive path.** OpenSSH routes
    host-key confirmations through askpass too, so a helper that opened a
    password box for "Are you sure you want to continue connecting?" would be a
    way to accept an unknown host by reflex. `prompt_requests_a_secret` is
    checked before anything else, on both paths, and a test asserts a host-key
    confirmation never reaches the prompter.

  The secret's whole path is window → stdout, which is the pipe OpenSSH reads.
  Never a file, never argv, never a log.

  The fallback is injectable (`askpass_resolve` takes the prompter), so all of
  the above is tested without a display. What is *not* covered by a test is the
  window itself — drawing it needs a display this container does not have. The
  no-display path is handled: `run_simple_native` returning an error prints a
  message on stderr, which OpenSSH shows the user, rather than answering empty.

- 2026-08-27: Correction, from manual testing. **Cancelling the prompt does send
  an empty password**, and it cost three attempts against the server's limit
  before disconnecting. The claim above that it "does not send an empty
  password" was wrong.

  OpenSSH gives an askpass helper no way to signal cancellation. `readpass.c`
  turns a helper that fails into an empty string:

  ```text
  if ((ret = ssh_askpass(askpass, prompt, askpass_hint)) == NULL)
          if (!(flags & RP_ALLOW_EOF))
                  return xstrdup("");
  ```

  and `userauth_passwd` (`sshconnect2.c`) calls `read_passphrase(prompt, 0)`
  without `RP_ALLOW_EOF`. Exiting non-zero, exiting zero, and writing nothing are
  therefore indistinguishable from ssh's side: all three become an empty password
  sent to the server. There is no exit status and no output that avoids the
  attempt.

  What can be limited is how many times it happens. `-o
  NumberOfPasswordPrompts=1` is now on the argv for password sessions in
  `src/ssh.rs` and `src/sftp.rs`, so cancelling costs one attempt and closes the
  connection instead of reopening the window twice more and spending three. The
  cost is that a typo cannot be retried in-session; reconnecting prompts again.

  The constraint is written into `src/askpass.rs`'s module docs, because the
  obvious "fix" — exiting zero so the helper looks successful — sends the same
  empty password and additionally loses the stderr diagnostic.
