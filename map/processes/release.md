---
type: process
status: verified
verified: 2026-12-17 @ 8608798
description: "A version bump becomes signed, published artifacts"
consumes: [../objects/release/packaging.md]
produces: []
---

# release

A version bump becomes signed, published artifacts.

## Input → Movement → Output

Input is a merged version-bump PR. The owner pushes a signed tag, CI builds artifacts, the owner signs them. Output is a GitHub release.

## Why this shape

Signing uses the owner's GPG key, so it cannot be automated in CI.

## Steps

1. Rehearse: `tools/rehearse-release.sh:1`
2. CI builds on tag: `.github/workflows/release-artifacts.yml:9`
3. Sign: `tools/sign-release.sh:1`

## If you change this

- **Hits:** CHANGELOG sections (`tools/release-notes.sh`).
- **Does not hit:** App code.

## See

- Objects: [packaging](../objects/release/packaging.md)
