# Triage Labels

The skills speak in terms of five canonical triage roles. This file maps those roles to the actual label strings used in this repo's issue tracker.

| Label in mattpocock/skills | Label in our tracker | Meaning                                  |
| -------------------------- | -------------------- | ---------------------------------------- |
| `needs-triage`             | `needs-triage`       | Maintainer needs to evaluate this issue  |
| `needs-info`               | `needs-info`         | Waiting on reporter for more information |
| `ready-for-agent`          | `ready-for-agent`    | Fully specified, ready for an AFK agent  |
| `ready-for-human`          | `ready-for-human`    | Requires human implementation            |
| `wontfix`                  | `wontfix`            | Will not be actioned                     |
| _(none upstream)_          | `resolved`           | Delivered; the ticket records what did it |

When a skill mentions a role (e.g. "apply the AFK-ready triage label"), use the corresponding label string from this table.

This repo tracks issues as markdown files (see `issue-tracker.md`), so a "label"
is the value of the `Status:` line at the top of the ticket file — one role per
ticket, written exactly as the right-hand column spells it:

```markdown
Status: ready-for-agent
```

## Why there is a sixth

The five upstream roles describe how a ticket enters work, not how it leaves it,
so a delivered ticket had nowhere to go and kept whichever role it was filed
under. By 2026-09-10 nineteen of twenty-three tickets read `ready-for-agent`
while the work had shipped months earlier - a tracker that told the next agent
to redo finished work.

`resolved` is this repo's terminal state. It is not one of the five, so no skill
will hand a `resolved` ticket to an agent, which is the point. Pair it with a
`Resolved:` line naming the evidence - a changelog entry, a file, a workflow
job, a test - so the claim can be checked rather than trusted:

```markdown
Status: resolved

Resolved: `src/terminal_ui.rs` is deleted; the parallel model is gone
```

A ticket that is done *except* for something outside the repo's control is not
`resolved`. Move it to the role that names who is blocked - usually
`ready-for-human` - and say so on a `Standing:` line. Ticket `14` is the worked
example: the signing step exists and cannot function while the repository is
private.
