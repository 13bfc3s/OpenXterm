---
type: object
cluster: release
universe: live
status: verified
verified: 2026-12-17 @ 8608798
entity: packaging/README.md
description: "Release artifacts (deb, rpm, tarball, AppImage, flatpak), install script, signing, and the scripts that build and check them"
---

# packaging

Release artifacts (deb, rpm, tarball, AppImage, flatpak), install script, signing, and the scripts that build and check them.

## Why this shape

Artifacts are verified by running them (`tools/install-smoke.sh`) and signed by the owner's key, not CI's.

## Shape

- install script: `packaging/install.sh:1`
- release check: `tools/release-check.sh:1`
- signing: `tools/sign-release.sh:1`
- release CI: `.github/workflows/release-artifacts.yml:1`

## Connected to

- **joins:** [self-update](self-update.md)

## If you change this

- **Hits:** `tests/packaging_*.rs`, `tests/install_script.rs`, `tests/sign_release.rs`, `docs/development/release-process.md`.
- **Does not hit:** App code.

## Surfaces

| Surface | Role |
|---|---|
| owner | signs tags and artifacts |

## See

- Source: `packaging/README.md`
