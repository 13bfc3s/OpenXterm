# Schema: closed node types

| type | Folder | Required frontmatter |
|---|---|---|
| `object` | `objects/<cluster>/` | `cluster`, `universe`, `status`, `verified`, `entity`, `description` |
| `process` | `processes/` | `status`, `verified`, `description`, `consumes`, `produces` |

Clusters: `terminal`, `sessions`, `files`, `shell`, `release`. Statuses: `stub`, `verified`, `stale`. Universes: `live`, `leftover`, `ghost`.
