# Put broadcast beside split, and let it be seen

Status: resolved

Resolved: the *Enable Broadcast* checkbox sits with the split controls in the
toolbar (`src/native_window.rs`); a broadcasting split wears a
`BROADCAST_WARNING_COLOR` frame.

Effort: S · Reports: 3, 7

## Why

Broadcast was an icon button five controls along from **Split**, past *Copy
screen*, *Maximize*, *Close pane*, *Options* and *Snippets*. It is used
*with* Split — a broadcast is a split tab with the sessions bound into it — so
it belongs beside it.

Its on state was `Button::selected(true)`: a pressed-looking icon. For a mode
where every keystroke reaches every bound pane, that is not enough. The report
says so directly.

## What

- A full checkbox, *Enable Broadcast*, immediately after the orientation and
  (+)/(−) controls, on split tabs only.
- The split itself wears an amber frame while broadcasting, in the same color
  as the target count, so the state survives a toolbar too narrow to show it.
- The target count and *Targets* menu follow the checkbox.
