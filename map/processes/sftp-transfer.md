---
type: process
status: verified
verified: 2026-12-17 @ 8608798
description: "A drag, upload or download becomes a queued, progress-reported transfer"
consumes: [../objects/files/sftp.md, ../objects/files/transfer-queue.md]
produces: [../objects/files/transfer-queue.md]
---

# sftp-transfer

A drag, upload or download becomes a queued, progress-reported transfer.

## Input → Movement → Output

Input is a user action on a listing. An operation is planned and queued, then run in the background. Output is progress events and a finished or failed transfer.

## Why this shape

Planning is separate from execution so conflicts are decided before anything is overwritten.

## Steps

1. Plan the operation: `src/native_window/remote_ops.rs:957`
2. Execute with totals: `src/native_window/app_remote_browser.rs:905`
3. Process events: `src/native_window/app_events.rs:119`

## If you change this

- **Hits:** Transfer panel, dual pane, drag-out.
- **Does not hit:** Remote edit uploads (own flow in `app_remote_edit.rs`).

## See

- Objects: [sftp](../objects/files/sftp.md), [transfer-queue](../objects/files/transfer-queue.md)
