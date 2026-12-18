# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- **`CONTEXT.md`** at the repo root — the glossary of OpenXterm's shared language. It does not exist yet; see below.
- **`docs/architecture/adr/`** — read ADRs that touch the area you're about to work in.

> OpenXterm keeps its ADRs in `docs/architecture/adr/`, not the `docs/adr/` the
> skills default to. Existing decisions live there (`0001-application-stack.md`
> onward) and new ones belong there too — do not start a second ADR directory.
> Match the numbering and headings of the ADRs already in that folder.

Broader design documentation lives under `docs/` (`architecture/`, `design/`,
`product/`, `security/`, `performance/`, `development/`), indexed by
`docs/README.md`. Read the relevant one before proposing changes in its area.

If any of these files don't exist, **proceed silently**. Don't flag their absence; don't suggest creating them upfront. The `/domain-modeling` skill (reached via `/grill-with-docs` and `/improve-codebase-architecture`) creates them lazily when terms or decisions actually get resolved.

## File structure

OpenXterm is a single-context repo — one crate, one glossary:

```
/
├── CONTEXT.md                         ← created lazily by /domain-modeling
├── docs/
│   ├── README.md                      ← index of all documentation
│   └── architecture/adr/              ← architecture decision records
│       └── 0001-application-stack.md
└── src/
```

If OpenXterm ever splits into a Cargo workspace, revisit this file: the skills
support a multi-context layout (a root `CONTEXT-MAP.md` pointing at one
`CONTEXT.md` per context, with context-scoped ADR folders).

## Use the glossary's vocabulary

When your output names a domain concept (in an issue title, a refactor proposal, a hypothesis, a test name), use the term as defined in `CONTEXT.md`. Don't drift to synonyms the glossary explicitly avoids.

If the concept you need isn't in the glossary yet, that's a signal — either you're inventing language the project doesn't use (reconsider) or there's a real gap (note it for `/domain-modeling`).

## Flag ADR conflicts

If your output contradicts an existing ADR, surface it explicitly rather than silently overriding:

> _Contradicts ADR-0001 (application stack) — but worth reopening because…_
