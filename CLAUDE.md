# OpenXterm

Linux-native terminal and remote-access suite, written in Rust on `eframe`/`egui`.

Read `map/AGENTS.md` for the code map (what each thing is, what a change hits,
open work), `docs/README.md` for the documentation index, and
`docs/development/getting-started.md` before building or running.

## Where new logic goes

`src/native_window/` is the `egui` shell and it is the repo's rate limiter.
Do not add decision logic to it.

- **Decisions go in `src/controllers/`** — anything that can be called from a
  plain `#[test]` with no display, no network and no temp directory. Read
  `docs/architecture/controllers.md` for the four rules and add a test file
  per module. `native_window` must not `pub use` from `controllers`: import
  `openxterm::controllers::<name>` directly, tests included.
- **Process construction goes in an adapter** — `src/ssh.rs`, `src/sftp.rs`,
  `src/launchers.rs`. Never build an argv in the shell. Grouping every spawn
  by what it spawns is what makes it auditable as a set.
- **State goes in its concern's group.** `NativeWorkstationApp` holds nine
  core fields; everything else is a `state_<concern>.rs` struct (ADR 0004).
  Add a field to the group it serves, or a new group file. Never a loose field.
- **Drawing stays in the shell.** Anything taking `&mut egui::Ui` belongs
  there; the data it draws is what moves out.

## Agent skills

### Issue tracker

Issues and specs live as markdown files under `.scratch/`, committed to the repo.
See `docs/agents/issue-tracker.md`.

### Triage labels

The five canonical roles, written as a `Status:` line on each ticket file.
See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one root `CONTEXT.md` (created lazily), with ADRs in this repo's
existing `docs/architecture/adr/`. See `docs/agents/domain.md`.

### Overrides

Some vendored skills carry upstream defaults that do not match this repo. Where a
skill's own text conflicts with this file or `docs/agents/`, this file wins.

- **ADRs go in `docs/architecture/adr/`. Never create `docs/adr/`.**
  `.claude/skills/domain-modeling/SKILL.md`,
  `.claude/skills/domain-modeling/ADR-FORMAT.md`, and
  `.claude/skills/improve-codebase-architecture/SKILL.md` all name `docs/adr/`,
  and two of them tell you to create it lazily when the first ADR is needed. Do
  not. `docs/architecture/adr/` already exists — continue its numbering and match
  the headings of `0001-application-stack.md`.
- **`/code-review` means Claude Code's built-in skill.** The vendored one was
  removed to end a name collision, so the descriptions in
  `.claude/skills/ask-matt/SKILL.md` (a "two-axis review (Standards + Spec)") and
  `.claude/skills/tdd/SKILL.md` no longer describe what runs. The built-in
  reviews a diff for correctness bugs and cleanups. `/implement` and `/tdd` still
  hand off to it correctly.

Do not edit files under `.claude/skills/` to correct these. They are vendored at
the hashes in `skills-lock.json`, and local edits surface as drift the next time
someone runs `npx skills update`.
