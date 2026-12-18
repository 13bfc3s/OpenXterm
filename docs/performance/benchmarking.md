# Benchmarking

Benchmarking protects OpenXterm's goal of being fast. The parser and screen
model are ours (see [ADR 0003](../architecture/adr/0003-eframe-egui-application-stack.md)),
so their throughput is ours to measure: `benches/term_feed.rs` feeds bytes
through the same `TerminalBuffer` the application uses and reports MB/s.

## What is measured

`examples/perf_budgets.rs` holds every budget with its threshold: startup,
parser throughput, screen layout, scrollback memory, keypress and search,
and the remote workflows (listing parse, copy planning, paste planning). The
numbers and how to run them are in
[performance-budgets.md](performance-budgets.md); the release check runs it.
`benches/term_feed.rs` (`cargo bench`) is the finer parser benchmark for
working on the parser itself.
