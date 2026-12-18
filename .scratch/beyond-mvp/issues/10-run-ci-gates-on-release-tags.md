# Run CI gates on release tags

Status: resolved

Phase: 2 · Priority: P0 · Effort: S

Resolved: `release-artifacts.yml`'s `gates` job, which calls `ci.yml` as a reusable workflow so `publish-release` depends on it; exercised for real by the v0.1.0 tag

## Problem

A version tag can publish a release with no tests, lint or format checks having
run on it.

`.github/workflows/ci.yml:3-6` triggers on `pull_request` and
`push: branches: [main]`. A branches filter does not match `refs/tags/*`, so
pushing `v0.1.0` runs nothing in `ci.yml`. The only workflow that fires on a tag
is `release-artifacts.yml:16-18`, and its two build jobs run
`packaging/tarball/build.sh` and `packaging/deb/build.sh` — never `cargo test`,
`clippy` or `fmt`. `publish-release` only `needs: [linux-tarball, linux-deb]`.

`docs/development/release-process.md:9` states "CI green on release commit" as a
requirement. Nothing enforces it.

## What to do

- Add a `tags: ["v*"]` trigger to `ci.yml`.
- Make `publish-release` depend on the quality gates, not only on the two build
  jobs.
- While here: add `timeout-minutes` and `concurrency: cancel-in-progress` to the
  rust job. `historical-verification.yml:19,42` already does both, so the
  omission is inconsistent rather than deliberate.

## Done when

- Pushing a tag runs fmt, clippy, build and test.
- A red gate blocks the release from publishing.
