# Performance Budgets

Every budget here is measured, by one command, against a synthetic workload
that needs no network, display or installed tools:

```bash
cargo run --release --example perf_budgets
```

It prints each measurement beside its budget and exits non-zero if any is
over. `tools/release-check.sh` runs it (not in `--quick`), so a release cannot
pass with one exceeded. Budgets have several times' headroom over what a
current desktop measures (the column on the right), so a failure is a real
regression rather than a busy machine. Debug builds are not measured: their
numbers say nothing about what users run.

| Area | Budget | Measured (desktop, release) |
| --- | --- | --- |
| Startup: prefs, saved sessions, fonts and the first frame, with an empty config | ≤ 150 ms | 16 ms |
| Parser: coloured shell output through the screen model, UTF-8 repair included | ≥ 30 MB/s | 51 MB/s |
| Render: lay out a 200×50 screen of mixed text (colour, accents, CJK, emoji, box drawing), first time | ≤ 20 ms | 0.6 ms |
| Render: the same screen redrawn unchanged | ≤ 4 ms | 0.2 ms |
| Memory: one 200-column pane with the default scrollback (2,000 lines), worst case: every line full width | ≤ 16 MiB | 12.5 MiB |
| Memory: the same pane at the largest scrollback setting (100,000 lines), worst case | ≤ 768 MiB | 611 MiB |
| Interaction: a keypress encoded and its echo on the grid | ≤ 20 µs | < 0.1 µs |
| Interaction: search a full default scrollback | ≤ 20 ms | 1.5 ms |
| Remote: parse a 10,000-entry `ls -la` | ≤ 60 ms | 12 ms |
| Remote: walk a 5,000-entry folder and plan its server-side copy | ≤ 60 ms | 8 ms |
| Remote: plan pasting 1,000 files where every name is taken | ≤ 30 ms | 4 ms |
| Resilience: resident memory after 256 MiB of output through one default pane | ≤ 48 MiB | 12 MiB |
| Resilience: that flood's throughput | ≥ 30 MB/s | 78 MB/s |
| Resilience: a storm of SGR, cursor moves, line erases and scroll regions | ≥ 30 MB/s | 81 MB/s |
| Resilience: longest the window waits on one 4 KiB read of `ESC[2J`, 200×50 pane | ≤ 33 ms | 14 ms |
| Resilience: the same on a 400×100 pane (a 4K display) | ≤ 100 ms | 57 ms |
| Resilience: 50 background 200-column panes holding ~1,000 lines of shell output each | ≤ 128 MiB | 93 MiB |

Scrollback keeps each line without its trailing blank cells, so ordinary
output costs a fraction of the worst case: 50 panes of shell output take 93 MiB
where full-width rows would take 600. Lines that fill the width (a wide `ls`,
a log with long records) cost the full 32 bytes per cell, about 6 KiB per line
at 200 columns, which is what the two "worst case" rows budget. The largest
scrollback is the one costly setting at that rate: 100,000 full lines is over
half a gigabyte per pane. It is opt-in.

Erasing the display is the one sequence whose cost is the screen rather than
its own length: four bytes clear every cell. The reader feeds the screen 4 KiB
at a time under its lock, so a stream of nothing else keeps the window waiting
for at most one such read, budgeted above at two sizes.

Network time is not budgeted: SSH handshakes and transfer speed belong to the
link and the server, and the live suite (`tests/live_ssh.rs`) covers what the
app adds to them.

## Resilience of connections

Measured against a real server by the live suite (`tests/live_ssh.rs`, see
`docs/development/live-ssh-tests.md`). Each test also checks that no process
naming its connection is left behind.

| Event | What happens | Measured |
| --- | --- | --- |
| The shared connection died before a listing | the listing notices nothing answers on the socket and connects on its own | listed in 2.0 s |
| The shared connection killed mid-upload | the upload fails at once ("Connection lost" in the transfers panel); the next listing reconnects | failed after 2 ms |
| The network stalls (the peer stops answering, nothing closes) | Cancel returns at once; keepalive ends the shared connection after 45 s (15 s × 3), and the listing then completes over a fresh connection | cancelled in 1 ms; recovered after 62 s |

The stalled case is what keepalive is for. Without one, the default before
this was measured, a listing over a stalled network did not return at all: it
waits for TCP's own timeout, which is many minutes. The shared connection and
direct sftp runs now use `ServerAliveInterval=15` unless the session sets its
own keepalive (`SshCommand::BACKGROUND_KEEPALIVE_SECONDS`).

## Bounds on untrusted input

Output from a remote program and listings from a server are untrusted. These
limits stop either from exhausting the process; each is tested in
`tests/resource_bounds.rs`.

| Input | Bound |
| --- | --- |
| A line with no newline, at any length | wraps into scrollback, which keeps at most the scrollback setting (`MAX_SCROLLBACK` = 100,000 lines) |
| Combining marks on one character | `MAX_COMBINING_MARKS` = 3; further marks are dropped |
| One OSC string (title, working directory, clipboard), terminated or not | `MAX_OSC_BYTES` = 8 KiB reach the parser |
| An OSC 52 clipboard write | 512 decoded bytes, else refused |
| CSI parameters | the parser keeps at most 32 |
| One `sftp` run's output (a listing, a batch) | `MAX_SFTP_OUTPUT_BYTES` = 64 MiB per stream, else the run fails |
| A recursive delete | `MAX_DELETE_TREE_ENTRIES` = 5,000 entries, `MAX_DELETE_TREE_DEPTH` = 64 |
| A remote name holding a control character | left out of the listing; such a path can never be built into a command |
| On-disk session history | `MAX_HISTORY_BYTES` = 4 GiB or `MAX_HISTORY_LINES` = 5,000,000 |

## Requirement

A change that makes a budget slower says why in its PR and raises the budget
there, deliberately. A new performance-sensitive path adds its budget to
`examples/perf_budgets.rs` before it is optimized.
