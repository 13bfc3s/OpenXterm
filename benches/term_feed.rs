//! Terminal parser throughput benchmark: feeds synthetic shell-like and
//! full-screen-app-like output through the vte-driven screen model and
//! reports MB/s. Run with `cargo bench`.

use std::time::Instant;

use openxterm::term_screen::TerminalBuffer;

fn shell_workload() -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..2_000 {
        out.extend_from_slice(
            format!(
                "\x1b[1;32muser@host\x1b[0m:\x1b[1;34m/var/log\x1b[0m$ ls -l entry-{i}\r\n\
                 -rw-r--r-- 1 user user 4096 Jul 10 12:{:02} file-{i}.log\r\n",
                i % 60
            )
            .as_bytes(),
        );
    }
    out
}

fn fullscreen_workload() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x1b[?1049h\x1b[?25l");
    for frame in 0..200 {
        for row in 1..=40 {
            out.extend_from_slice(
                format!(
                    "\x1b[{row};1H\x1b[38;5;{}m{:80}\x1b[0m",
                    (frame + row) % 256,
                    format!("frame {frame} row {row} status")
                )
                .as_bytes(),
            );
        }
    }
    out.extend_from_slice(b"\x1b[?25h\x1b[?1049l");
    out
}

fn run(name: &str, workload: &[u8]) {
    let mut buffer = TerminalBuffer::new(120, 40);
    // Warm-up pass.
    buffer.feed(workload);

    const ROUNDS: usize = 5;
    let start = Instant::now();
    for _ in 0..ROUNDS {
        buffer.feed(workload);
    }
    let elapsed = start.elapsed();
    let total_bytes = workload.len() * ROUNDS;
    let mb_per_s = total_bytes as f64 / 1_000_000.0 / elapsed.as_secs_f64();
    println!(
        "{name}: {:.1} MB/s ({total_bytes} bytes in {:.1} ms)",
        mb_per_s,
        elapsed.as_secs_f64() * 1_000.0
    );
}

fn main() {
    run("shell-output", &shell_workload());
    run("fullscreen-redraw", &fullscreen_workload());
}
