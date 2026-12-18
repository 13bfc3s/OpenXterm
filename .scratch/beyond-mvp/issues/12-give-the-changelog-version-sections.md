# Give the changelog version sections

Status: resolved

Phase: 3 · Priority: P1 · Effort: S

Resolved: `tools/release-notes.sh` plus the `## 0.1.0` section; v0.1.0's published notes were extracted by it

## Problem

Release notes generation is structurally broken. `release-artifacts.yml:99`
extracts notes with an awk range that starts at `## Unreleased` and clears at the
next `## ` heading. `CHANGELOG.md` contains exactly one `## ` heading —
`## Unreleased` at line 5 — and 53,921 bytes of prose beneath it. The flag never
clears.

So every tagged release will ship the entire changelog as its notes, and no
release will ever record what actually shipped in that version. Nothing moves
entries out of Unreleased at release time.

## What to do

- Add versioned sections and move the current Unreleased content under the
  version it ships in.
- Add a release step that promotes `## Unreleased` to `## <version>` and opens a
  fresh Unreleased, or document it as a manual pre-tag step.
- Assert the extraction produces something bounded, so this cannot regress
  silently.

## Done when

- Extracting notes for a tag yields only that version's entries.
- The changelog has at least two `## ` headings, so the awk range terminates.

## Comments

- 2026-08-25: Done. The extraction moved out of the workflow into
  `tools/release-notes.sh`, which extracts by *version* rather than by
  "Unreleased" and exits non-zero when that section is missing or empty. So a
  tag cannot publish notes that do not describe it — the changelog becomes a
  release gate rather than a thing you hope someone updated.

  `CHANGELOG.md` now has two headings: an empty `## Unreleased` and `## 0.1.0`
  carrying everything accumulated so far. That is accurate — `Cargo.toml` says
  0.1.0 and no tag exists, so all of it is what 0.1.0 ships.

  The workflow passes the notes with `--notes-file` rather than `--notes`. A
  release body running to tens of kilobytes does not belong on a command line.

  Seven tests drive the real script, including the defect itself (a changelog
  with a single heading now extracts only that section rather than running to
  end of file), the missing- and empty-section failures, and that `## 1.2.0`
  does not match `## 1.2.0-rc1`. One test asserts the repo's *current* version
  is releasable, so `Cargo.toml` and the changelog cannot drift apart
  unnoticed.

  Worth knowing for whoever cuts 0.1.0: its notes are ~53 KB, because that is
  genuinely how much went into it. Well inside GitHub's 125,000-character
  release body limit, but a human reading it will want the summary that is not
  there yet. That is a content question, not a mechanism one.
