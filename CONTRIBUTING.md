# Contributing to OpenXterm

OpenXterm is currently in project-definition and architecture-selection mode.

## How to Contribute Now

- Improve product requirements and documentation.
- Help evaluate Linux UI/toolkit options.
- Help evaluate terminal and SSH/SFTP strategies.
- File focused issues with clear use cases.

## Pull Request Guidelines

- Keep PRs small and focused.
- Link related issues.
- Include tests for code changes once implementation begins.
- Update docs when behavior changes.
- Do not introduce plaintext secret storage.
- Record major technical choices as ADRs.

## Development Setup

See `docs/development/getting-started.md`.

## Agent Tooling

Much of this repo's markdown is instructions for AI coding agents rather than
documentation for people. If you are contributing by hand, you can ignore all of
it — none of it changes how a human contributes, and the guidelines above apply
whether a change was written by a person or an agent.

- `CLAUDE.md` — the entry point an agent reads first. It points at the files
  below and records where this repo's conventions override a skill's defaults.
- `.claude/skills/` — engineering skills vendored from
  [mattpocock/skills](https://github.com/mattpocock/skills), with
  `skills-lock.json` recording each skill's upstream path and content hash.
  Please don't hand-edit these: they are refreshed in place by
  `npx skills update`, which reports local edits as drift. Adjust agent
  behavior in `CLAUDE.md` or `docs/agents/` instead.
- `docs/agents/` — this repo's overrides for those skills: where issues are
  tracked, the triage vocabulary, and which directory holds ADRs.
- `.scratch/` — the agent-facing issue tracker, holding specs and tickets as
  committed markdown. It is working material, not published documentation.
  GitHub Issues remain the place to report problems from outside the project.
