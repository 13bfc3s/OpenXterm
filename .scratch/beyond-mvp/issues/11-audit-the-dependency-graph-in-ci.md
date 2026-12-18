# Audit the dependency graph in CI

Status: resolved

Phase: 2 · Priority: P0 (security) · Effort: S

Resolved: `security.yml`'s Dependency audit job, `.github/dependabot.yml`, and every action pinned to a commit digest - asserted by `every_external_action_is_pinned_to_a_commit_digest`

## Problem

468 crates are locked and none is checked for known vulnerabilities. A grep of
the whole repo for `cargo-audit`, `cargo audit`, `cargo-deny`, `deny.toml`,
`dependabot`, `renovate`, `osv-scanner` or `audit-check` returns zero hits.
`.github/` contains no `dependabot.yml`. `security.yml` defines exactly one job,
gitleaks.

This is an application that handles SSH sessions, credentials and keyring
material. Its own threat model asks for exactly this:
`docs/security/threat-model.md:136` ("Keep dependency update and audit checks in
CI before stable releases") and `:158` ("Dependency auditing is added before
third-party terminal/SSH/UI dependencies are adopted"). The dependencies are
already adopted.

## What to do

- Add `cargo-deny` (advisories + licences + bans) or `cargo-audit` to
  `security.yml`.
- Add a `dependabot.yml` for cargo and for github-actions.
- Pin the actions to full SHAs. `ci.yml:28-29`, `security.yml:19,22` and
  `release-artifacts.yml:26-27,90-95` all use moving tags, and the release job
  runs with `contents: write`. `historical-verification.yml:32,34,54` pins full
  SHAs, so the pattern is already established in the repo.
- Add a build cache. The suite currently runs two full `--release` builds nested
  inside `cargo test` (`tests/packaging_tarball.rs:18-22`,
  `tests/packaging_deb.rs:20-24`); with no cache that dominates pipeline cost.
  Consider moving those behind `#[ignore]` since `release-artifacts.yml` builds
  the packages independently anyway.

## Done when

- A known-vulnerable dependency fails CI.
- Actions are pinned by digest in every workflow that gates or publishes.

## Comments

- 2026-08-22: Partly delivered. `security.yml` gained a `cargo audit` job, and
  `.github/dependabot.yml` now proposes weekly cargo and github-actions updates
  (eframe and egui grouped, since a lone bump of one does not build).
  cargo-audit is built in the job rather than pulled from an action, so a
  pipeline that publishes releases gains no new third-party workflow
  dependency. Unmaintained and yanked crates report but do not fail: the graph
  is 468 crates deep through eframe and wgpu, and a gate nobody can green gets
  switched off.

- 2026-08-22 (later): The two remaining items are done. Both were blocked only
  by how I was resolving digests.

  **Pinning.** Every external action is now pinned to a verified 40-character
  commit digest. The GitHub REST API is not the way to get these — the session
  proxy refuses repository-scoped API access to public external repos — but
  unauthenticated `git ls-remote` works fine and is the better source anyway,
  because it shows the tag/commit relationship directly:

  ```
  actions/checkout          v4  lightweight  11d5960a326750d5838078e36cf38b85af677262
  actions/upload-artifact   v4  lightweight  ea165f8d65b6e75b540449e92b4886f43607fa02
  actions/download-artifact v4  lightweight  d3f86a106a0bac45b974a628896c90dbdf5c8093
  actions/cache             v4  lightweight  0057852bfaa89a56745cba8c7296529d2fc39830
  gitleaks/gitleaks-action  v2  ANNOTATED    ff98106e4c7b2bc287b24eaf42907196329070c7
  dtolnay/rust-toolchain    stable is a BRANCH  4360b52568e2003a75bf9bc1d59f33a8e3fc893c
  ```

  Two traps in that table:

  - **`gitleaks-action`'s `v2` is an annotated tag.** `refs/tags/v2` is
    `dcedce43c6f43de0b836d1fe38946645c9c638dc`, which is a *tag object*, not a
    commit. The commit is only reachable through `refs/tags/v2^{}`. Pinning the
    tag object would not have worked. The `actions/*` v4 tags are lightweight,
    so for those the tag SHA is the commit — confirmed by the absence of any
    peeled ref.
  - **`dtolnay/rust-toolchain@stable` is a branch, not a tag.** The ref name was
    carrying the meaning "install stable", so pinning it by digest would have
    silently made that implicit. Every usage now passes `toolchain: stable`
    explicitly. Note `historical-verification.yml` has pinned an older stable
    commit (`4cda84d5…`) for some time and still works, which is reassuring
    about a force-push orphaning a pinned digest.

  **Caching.** `actions/cache` rather than `Swatinem/rust-cache`, for the same
  reason cargo-audit is compiled in-job: it adds no new third-party dependency
  to a pipeline that publishes releases with `contents: write`. ci.yml caches
  the registry index, registry cache, git db and `target`, keyed on `Cargo.lock`
  plus `rust-toolchain.toml`. `registry/src` is deliberately excluded — it is
  re-extracted from `registry/cache` and only inflates the archive. The audit job
  caches the compiled `cargo-audit` binary, which is what made that job cost
  minutes per run.

  A test now enforces this: `every_external_action_is_pinned_to_a_commit_digest`
  scans all workflow files and fails on anything that is not a 40-hex pin or a
  local `./.github/workflows/` reference. Verified by unpinning one action and
  watching it fail with the file and line.

    Deliberately not done: moving the two nested `--release` builds behind
  `#[ignore]`. `release-artifacts.yml` runs the packaging *scripts*, not those
  tests, so ignoring them would remove the only thing that exercises them and
  reduce coverage to buy build time. It needs a matching `--ignored` step in
  the release jobs first.

- 2026-08-27: The gate paid for itself on its first real run — `cargo audit`
  failed with **3 vulnerabilities**, all pre-existing and all fixed by a
  lockfile update, with no version requirement touched:

  - `webbrowser` 1.2.1 → 1.2.4, RUSTSEC-2026-0257 (argument injection). On Unix
    the URL was substituted into the `BROWSER` template *before* the string was
    tokenized, so a URL retaining spaces became extra browser arguments — the
    advisory demonstrates `--remote-debugging-port` and `--proxy-server` against
    Chromium. This is the crate every link OpenXterm opens goes through
    (`egui`'s `open_url` → `webbrowser::open`). It needed a non-`http(s)` URL and
    a `%s` in `BROWSER` to exploit, and the terminal's link following only
    accepts `http(s)`, so it was not reachable through that path — but it is the
    right kind of bug to not sit on.
  - `quick-xml` 0.39.4 → 0.41.0, RUSTSEC-2026-0194 and -0195 (quadratic
    duplicate-attribute scanning, and unbounded namespace-declaration
    allocation; both 7.5). Reached through `wayland-scanner`, which parses the
    Wayland protocol XML *at build time* from files shipped inside the crate, so
    it never sees untrusted input here. It moved anyway: `wayland-scanner`
    0.31.11 relaxed its `quick-xml` bound, so `cargo update -p wayland-scanner`
    was the whole fix.

  Reproduced both ways before pushing: `cargo audit` exits 1 on the old lockfile
  naming exactly those three, and 0 on the new one with only the six
  informational warnings the job already tolerates. Build, clippy `-D warnings`
  and all 669 tests pass on the new lock.

  Worth noting for whoever reads the job next: the six remaining warnings
  (`derivative`, `instant`, `paste`, `serial`, `ttf-parser` unmaintained,
  `event-listener` unsound) are all under `eframe`/`winit` and cannot be moved
  without a GUI stack upgrade. `cargo audit` does not fail on informational
  advisories by default, which is the only reason this gate is greenable — worth
  remembering before anyone adds `--deny warnings`.

