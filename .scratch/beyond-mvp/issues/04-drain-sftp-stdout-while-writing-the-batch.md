# Drain sftp stdout while writing the batch

Status: resolved

Phase: 1 · Priority: P0 (data loss) · Effort: M

Resolved: CHANGELOG, "Large SFTP transfers no longer hang" - output is drained while the batch is written

## Problem

Large transfers can deadlock the worker permanently, with Cancel unable to break
it.

`run_batch_cancellable_with_progress` writes the entire batch to the child's
stdin first — `stdin.write_all(batch.as_bytes())?` at `src/sftp.rs:145-149` —
and only then enters the cancel-polling loop (`:151-172`). stdout is read
exclusively inside the `Some(status)` arm (`:154-158`), i.e. after the child has
already exited, so the pipe is never drained while the child is running.

`sftp` in batch mode echoes every command it reads and prints a line per file
transferred. Once the 64 KB stdout pipe fills, the child stops reading stdin and
both sides block: the parent inside `write_all`, before the polling loop is
reached. The Cancel button polls a flag the parent never gets back to.

Any batch large enough to make sftp emit more than one pipe buffer of output
hangs. That is a normal directory upload, not an edge case.

## What to do

- Read stdout (and stderr) concurrently with the stdin write. A reader thread
  per stream is the least invasive shape given the code is already
  thread-per-transfer.
- Keep the progress parsing working off the streamed output rather than the
  post-exit buffer.
- Make cancellation effective during the write, not only after it.

## Done when

- A batch producing well over 64 KB of sftp output completes.
- Cancel interrupts a transfer while it is mid-write.
- A test drives the runner with a child that emits more than one pipe buffer
  before exiting. `src/sftp.rs:932` already has an in-crate test module and a
  `/bin/sh` stand-in pattern to build on.
