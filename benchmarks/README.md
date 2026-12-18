# Benchmarks

Performance must be measured and protected (guiding principle #3).

## Terminal parser throughput

`cargo bench` runs `benches/term_feed.rs`, which feeds two synthetic
workloads through the `vte`-driven screen model:

- `shell-output`: colored prompt + `ls`-style lines with CRLF scrolling
  through scrollback.
- `fullscreen-redraw`: alternate-screen full-frame redraws with cursor
  addressing and 256-color SGR, like a TUI app repainting.

It reports MB/s for each. There is no pass/fail threshold yet; record
numbers in PRs that touch `term_screen.rs` so regressions are visible.
