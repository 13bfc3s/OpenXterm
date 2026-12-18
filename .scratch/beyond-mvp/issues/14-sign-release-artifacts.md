# Sign release artifacts

Status: resolved

Phase: 3 · Priority: P1 · Effort: M

Standing (2026-12-17): **origin is verifiable; workflow provenance waits on one owner decision.**

- Done: every release since v0.2.0 carries `SHA256SUMS.asc`, signed by the release key (`019C…6147`, expires 2028-10-28) with `tools/sign-release.sh`, and `install.sh` refuses a release without it. Checked against v0.2.2 on 2026-12-17: good signature, tarball checksum OK. The verification commands are now where users download: `docs/user/quick-start.md` for the deb, `packaging/README.md` and `docs/user/security.md`.
- Open: the "done when" asks for verification back to the *workflow*, not to a key holder. `actions/attest-build-provenance` is already in the release workflow and switches on by itself when the repository is public; GitHub refuses it for a user-owned private repository. Cosign keyless signing would work while private, but it writes the repository and workflow identity to Sigstore's public Rekor log, which publishes what the private repository hides. Either way it is the owner's call.

## Problem

Checksums are produced (`packaging/tarball/build.sh:44`,
`packaging/deb/build.sh:57`) and nothing else. A `.sha256` sitting beside its
tarball on the same release page proves nothing about origin: whoever can replace
one can replace both. There is no GPG signature, no cosign or sigstore step, and
no provenance attestation — `release-artifacts.yml:96-104` does nothing but
`gh release create`.

`docs/development/release-process.md:12` lists "Signed artifacts if feasible" and
SECURITY.md expects release artifacts to be verifiable before stable releases.

## What to do

- Add build provenance (`actions/attest-build-provenance` is the low-friction
  option and needs no key management), or cosign keyless signing.
- Document verification in `packaging/README.md` alongside the checksum step.

## Done when

- A published artifact can be verified back to the workflow that built it.
- The verification command is documented where users are told to download.

## Comments

- 2026-08-25: Done with `actions/attest-build-provenance`, pinned to
  `977bb373ede98d70efdf65b84cb5f73e068dcc2a`. That tag is **annotated** —
  `refs/tags/v3` names a tag object, and the commit only comes from
  `refs/tags/v3^{}`, the same trap `gitleaks-action` had in ticket `11`.

  Chosen over GPG because there is no key to hold, rotate or leak: Sigstore
  signs with a short-lived certificate issued against the release workflow's own
  OIDC identity. The publish job gains `id-token: write` and
  `attestations: write` for that.

  Verification is `gh attestation verify <artifact> --repo 13bfc3s/OpenXterm`,
  documented in `packaging/README.md` next to the checksum instructions — with
  the distinction spelled out, since it is the whole point: a checksum proves
  the download is intact, and says nothing about origin, because a `.sha256`
  beside its tarball on the same release page can be replaced by whoever
  replaced the tarball.

  Also rewrote `docs/development/release-process.md`. Its requirement list was
  prose that nothing enforced; it is now a table naming what enforces each
  requirement, the actual tagging steps, and an explicit list of what is *not*
  automated — the GUI is never smoke-tested, no release has ever been cut, three
  package formats do not exist, and installed users have no upgrade path.

  Not verifiable here: attestation only happens on a real tagged run in GitHub
  Actions. The workflow parses and the pinning guard passes, but the first real
  tag is what proves it.

## Resolution

2026-12-17, decided by the owner: closed with key signing only. Releases are
verified against the release key (`SHA256SUMS.asc`, checked by `install.sh` and
documented in `docs/user/quick-start.md`, `docs/user/security.md` and
`packaging/README.md`), not back to the workflow. The repository stays private,
and cosign keyless signing was declined because it would publish the
repository's identity to Sigstore's public log. The
`attest-build-provenance` step stays in the release workflow and turns on by
itself if the repository is ever made public.
