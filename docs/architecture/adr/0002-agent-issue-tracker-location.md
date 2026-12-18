# ADR 0002: Agent Issue Tracker Location

Status: Proposed

Date: 2026-08-18

## Context

The engineering skills vendored under `.claude/skills/` read and write an issue
tracker. `docs/agents/issue-tracker.md` places it in `.scratch/`, one directory
per feature, with a `spec.md` and one file per ticket under `issues/`. That file
also records the current arrangement: `.scratch/` is committed to the repository
rather than listed in `.gitignore`.

That choice was made on a single ground. Agent sessions run in throwaway
containers, so an ignored tracker is destroyed the moment a container is
reclaimed. Every ticket and spec would be lost between sessions. Committing is
the only mechanism that carries tracker state forward.

The cost side was never weighed. OpenXterm is a public repository, so committing
the tracker publishes half-formed specs, superseded designs, and abandoned
tickets. It publishes them permanently: deleting a file does not remove it from
git history, and rewriting published history breaks every clone and fork. A
tracker is also the natural place for an agent to paste a stack trace, a
hostname, or a config fragment while diagnosing something — material that is
fine in a private tracker and not fine in a public one.

This is the cheapest moment to decide. `.scratch/` currently contains no tracked
files; the directory does not exist. Nothing has accumulated, so any option here
is still free to take. That stops being true as soon as the first feature is
tracked.

## Decision

Keep `.scratch/` committed, subject to four constraints:

1. **Treat every file in `.scratch/` as published the moment it is written.**
   No credentials, no private key material, no customer or employee data, no
   real hostnames or internal network addresses, no verbatim logs that might
   carry any of the above. Sanitize before pasting, exactly as
   `docs/architecture/adr/0001-application-stack.md` requires of SSH
   diagnostics.
2. **Keep tickets terse and factual.** A ticket states what to do and how to
   know it is done. Speculation, dead ends, and thinking-out-loud belong in the
   session, not in a committed file.
3. **Graduate anything durable.** When a spec settles into a real decision it
   becomes an ADR here; when it settles into behavior it becomes documentation
   under `docs/`. `.scratch/` holds work in flight, not the record.
4. **Delete tickets when they close.** The tracker reflects open work. Closed
   and abandoned tickets are removed rather than accumulated, accepting that
   they remain reachable in history.

The reversal path stays open: adding `.scratch/` to `.gitignore` restores the
private-tracker behavior at the cost of cross-session persistence. Files already
committed would remain in history.

## Options Compared

| Option | Strengths | Risks | Decision |
| --- | --- | --- | --- |
| Committed `.scratch/` | Survives container reclamation, which is the only thing that makes an agent tracker usable here; reviewed in PRs like any other repo content; no external service or credential needed; works offline and in restricted-network sessions. | Publishes in-progress and abandoned work permanently; invites accidental disclosure of diagnostic material; adds churn to the repo's diff history. | **Accepted, with the constraints above.** |
| Gitignored `.scratch/` | Nothing is published; matches the usual meaning of a scratch directory. | Loses every ticket when a session's container is reclaimed, which defeats the tracker entirely. The skills would read an empty directory at the start of each session. | Rejected. This is the case the current arrangement exists to avoid. |
| GitHub Issues as the agent tracker | Already the surface for outside reports; persistent without committing anything; supports real labels rather than a `Status:` line; keeps working notes out of the source history. | Requires API access from every agent session, which not all sessions have; the skills' local-markdown conventions would need rewriting; a spec plus numbered tickets maps awkwardly onto issue bodies; issue noise becomes visible to anyone watching the repo. | Not now. Worth revisiting if `.scratch/` churn becomes a problem in review. |
| Separate private repo or orphan branch | Persistent and unpublished; keeps the main history clean. | A second checkout or a branch dance in every session; the tracker stops being reviewable alongside the change it describes; more moving parts than the problem justifies. | Rejected as disproportionate. |

## Consequences

- `.scratch/` is repo content. It is reviewed in pull requests, and a reviewer
  may reject a ticket for the same reasons they would reject a document.
- Contributors will encounter working material that is deliberately rougher than
  the rest of `docs/`. `CONTRIBUTING.md` says so, and describes `.scratch/` as
  working material rather than published documentation.
- Anything written to `.scratch/` is public and stays public. The constraints
  above are the only real protection, because the usual remedy — deleting the
  file — does not undo publication.
- If the churn or the exposure proves worse than the persistence is worth,
  supersede this ADR rather than quietly gitignoring the directory.

## Follow-up Work

- Revisit once the first few features have been tracked, with real files to
  judge rather than a hypothetical.
- If `.scratch/` diffs become noisy in review, consider a `.gitattributes` entry
  marking it as non-diffable in pull requests before reopening the location
  question.
