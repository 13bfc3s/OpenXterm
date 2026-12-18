# How to walk this map

Read [AGENTS.md](AGENTS.md) first. Open one cluster index, then one card. Never load all of `objects/`.

## Universes

| Universe | Meaning here |
|---|---|
| **live** | In force. Every card is live unless it says otherwise. |
| **leftover** | Still present, not the main path. None carded yet. |
| **ghost** | Named, not wired. `docs/architecture/data-model.md` is a pre-stack planning draft: do not implement against its field lists; cite `src/sessions.rs` instead. |

## Rules

- Code beats comments and docs. If a card and the code disagree, regenerate the card.
- One home per fact: architecture rules live in `docs/architecture/`; cards link there.
- `status: verified` carries the date and commit the citations were resolved at.

## Contracts

| Folder | Reads | Writes | Check |
|---|---|---|---|
| `objects/` | `src/`, `tests/`, `docs/architecture/` | one card per noun | `_tools/cards.py` resolves every citation |
| `processes/` | object cards, `src/` | one card per real flow | same |
| `effects/` | object and process cards, `.scratch/` | the change-impact index | `_tools/links.py` passes |

Schema: [_meta/schema.md](_meta/schema.md).
