# Give back unused rows before scrolling content into history on resize

Status: resolved

Resolved: `src/term_screen.rs` `TermScreen::resize` prefers a blank trailing
row below the cursor; four cases in `tests/term_screen.rs`, from
`shrinking_gives_back_unused_rows_before_it_scrolls_content_into_history`.

Effort: S · Reports: 2, 5

## Why

`TermScreen::resize` shrank by removing rows from index `0` and pushing them to
scrollback, unconditionally:

```rust
while self.grid.len() > rows {
    let removed = self.grid.remove(0);
    self.push_scrollback(removed);
    self.cursor_row = self.cursor_row.saturating_sub(1);
}
```

A shell at a prompt with an empty screen below it has its content on row 0 and
blank rows under it. Shrinking pushed the **prompt** into history to make room
for blank rows nothing was using; the shell then redrew the prompt at the
cursor on `SIGWINCH`. Two prompts, one of them history — which is what the
report describes as "repeat the same line".

It is not a split bug. It fires on a window resize with no split open. Splits
made it conspicuous because they resize far more often: once per frame of a
divider drag, and once hard when a tab is bound into a pane and every pane in
the strip's row re-measures with it.

## What

Shrink from the bottom while the bottom row is blank *and* below the cursor;
fall back to the old top-eviction once it is not. Growing still appends blank
rows, so an idle screen round-trips exactly.

## Scope discipline

No reflow, and nothing pulled back out of scrollback. Pulling a line back would
re-record it into on-disk history the next time it scrolled out.
