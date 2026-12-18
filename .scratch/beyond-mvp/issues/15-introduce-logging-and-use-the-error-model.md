# Introduce logging and use the error model

Status: resolved

Phase: 3 · Priority: P1 · Effort: M

Resolved: CHANGELOG, "Errors stay on screen until you dismiss them, and are written to a log" (`openxterm.log`, size-capped, secrets never reach it)

## Problem

There is no logging. `Cargo.toml` has no `log` or `tracing` dependency (the
`tracing` entries in `Cargo.lock` are transitive deps of eframe/wgpu; a grep for
`tracing::` or `log::` in `src/` returns zero hits). The only output in the whole
application is four `eprintln!` calls in `src/main.rs` (`:23`, `:70`, `:71`,
`:83`).

Meanwhile `docs/architecture/error-handling.md` mandates structured fields,
user-safe messages with sanitized diagnostic context, and process errors carrying
enough context to debug argv and path issues. None of that can happen: there is
nowhere for a diagnostic to go. A user reporting an SSH or SFTP failure has
nothing to attach but a one-line status-bar string.

The error model to do it already exists and is used correctly elsewhere —
`AppError`, `ErrorKind` and the `Redacted` wrapper in `src/diagnostics.rs`, used
in `credentials.rs`, `sftp.rs` and `ssh.rs`. The shell discards it:
`native_window.rs` carries 57 `Result<_, String>` signatures and a single
`last_error: Option<String>` (`:6711`) written from ~40 sites and cleared from
~10. A transfer failure arriving on a background thread overwrites a host-key
warning the user has not read; the next successful action clears it entirely.
There is no history, no severity, and no dismissal.

## What to do

- Add a logger with a file sink and levels, and route it through `Redacted` so
  secrets cannot reach the log.
- Carry `AppError` to the shell boundary instead of flattening to `String`, so
  kind and diagnostic context survive to the layer that formats the message.
- Replace the single `last_error` slot with something that can hold more than one
  entry and carries severity.

## Done when

- A failed SSH or SFTP operation produces a log entry with argv context and no
  secret material.
- Two failures in quick succession are both visible.

## Comments

- 2026-08-25: Done, with one part deliberately left for the extraction phase.

  **`src/logging.rs`** is a diagnostics log with levels, structured `key=value`
  fields, a size cap and one generation of rollover. Written in-house rather
  than on `tracing-subscriber`: the crate depends on ten things deliberately,
  and what was needed is a level, some fields, a file and a cap. `tracing` and
  `log` are already in the lock graph as transitive dependencies of eframe and
  wgpu, but neither is a sink without pulling in a subscriber tree.

  Two properties that are tested rather than assumed:

  - **A field cannot forge a record.** Diagnostics quote remote paths and argv
    the user does not control, so a newline in one would otherwise produce a
    second log line. Values are escaped and quoted.
  - **A `Redacted` value stays redacted.** It reaches the log through `Display`,
    which is `[REDACTED]`, so the requirement in the error-handling doc holds by
    construction rather than by remembering.

  Timestamps are epoch milliseconds. That avoids a calendar dependency and
  hand-rolled date arithmetic, and it is unambiguous about time zones in a way a
  local timestamp in a bug report never is.

  **`src/notices.rs`** replaces `last_error: Option<String>`. The field is gone,
  which is what made the migration safe — removing it turned all ~110 sites into
  compile errors, so the compiler enumerated the work instead of a grep. 93
  now go through `notices.error/warn/info` or `acknowledge_all`.

  The design point is that a success *acknowledges* rather than deletes. The
  thirty-odd sites that assigned `None` meant "the old message is stale", which
  is true of what should be shown and not a reason to destroy what happened. So
  history survives, severity is carried rather than inferred, and an immediate
  repeat collapses with a count — the SFTP follower polls every 400ms and a
  failing poll should read as one problem.

  **Every notice reaches the log**, wired inside `Notices::push` rather than at
  the call sites. Ninety-three call sites is ninety-three chances to forget.
  Repeats are recorded only on powers of two, so a poll failing for an hour
  leaves a handful of lines instead of rolling away the context that explains
  it.

  **Not done: converting the shell's 57 `Result<_, String>` signatures.** That
  is a large mechanical change and it belongs with the module extraction in
  Phase 4. What is done instead is `logging::flatten`, which records the
  `AppError` and returns only its user-facing half — so the flattening point is
  now the logging point and the kind and diagnostic survive even though the UI
  sees only the safe message. Applied at the two sites that were discarding an
  `AppError` outright; it is the pattern the rest should adopt as they are
  touched.
