---
type: process
status: verified
verified: 2026-12-17 @ 8608798
description: "The app checks for a newer build and reinstalls and restarts into it"
consumes: [../objects/release/self-update.md]
produces: []
---

# self-update-run

The app checks for a newer build and reinstalls and restarts into it.

## Input → Movement → Output

Input is the install kind and current version. A check runs at launch, the user confirms, the installer runs. Output is a restart into the new binary.

## Why this shape

The installed binary is replaced under a running process, so the restart `exec`s the new path.

## Steps

1. Launch check: `src/native_window/app_update.rs:12`
2. Detect install: `src/self_update.rs:29`
3. Reinstall: `src/self_update.rs:124`
4. Restart: `src/native_window/app_update.rs:270`

## If you change this

- **Hits:** Ticket 23 (non-checkout installs).
- **Does not hit:** Release signing.

## See

- Objects: [self-update](../objects/release/self-update.md)
