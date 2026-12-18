# Bound concurrent transfers, and retry on the live path

Status: resolved

Phase: 5 · Priority: P2 · Effort: M · Triaged from the deferred backlog, 2026-12-17

## Problem

`execute_sftp_operation_with_total` (`src/native_window/app_remote_browser.rs`)
spawns a thread, and with it an sftp process and an SSH session, for every
transfer the moment it is asked for. Dragging fifty files starts fifty. The
model's `TransferQueue` has `start_next` and a `RetryPolicy`, but the live
worker path uses neither, so a transient failure is final.

## What to do

- A scheduling decision in `src/controllers/` (what may start now, given what is
  running, per host and overall), with tests; the shell starts only what it
  allows and starts the next one when a job ends.
- A sensible default (for example three per host) and a preference for it.
- Retry a failed transfer once or twice when the failure is transient
  (connection lost), never when it is a conflict or a permission error.

## Done when

- Fifty queued files run a bounded number at a time, and the rest show as
  queued.
- A transfer that loses its connection is retried; one refused for permission
  is not.

## Resolution

2026-12-17. `controllers::transfer_slots` holds the decisions, tested in
`tests/transfer_slots.rs` (6 tests): per-session slots, which plans take one,
which failures are transient, and when a retry is safe.

- **Limit:** an upload or download takes one of its session's slots before
  it starts (default 3; Settings > General > Remote files pane, 1–8). Until it
  gets one it shows as queued (`TransferEvent::Started { queued: true }`, then
  `Running`). It waits on a condvar, still cancellable, and gives the slot back
  through a drop guard however it ends. Renames, deletes and new folders take
  no slot.
- **Retry:** a failure that is the connection's (reset, closed, timed out,
  broken pipe, SIGPIPE) is tried again after 2 s and then 5 s, but only for a
  transfer that overwrites or resumes its destination. One that refuses an
  existing file would refuse its own partial file. Permission, not-found,
  full-disk and host-key failures are never retried. Each retry is logged.

Not exercised against a live server: the slot wait and the retry loop live in
the shell's worker, which the live tests do not drive.
