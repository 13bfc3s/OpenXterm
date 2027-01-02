//! OpenXterm's performance budgets, measured. Run in release mode:
//!
//! ```text
//! cargo run --release --example perf_budgets
//! ```
//!
//! Each line is a measurement against its budget; the run exits non-zero if
//! any is over. Budgets have headroom over what a 2020s desktop measures, so
//! a failure means a real regression, not a noisy machine. Everything is
//! synthetic and local: no network, no display, nothing installed. See
//! docs/performance/performance-budgets.md.

use std::hint::black_box;
use std::time::{Duration, Instant};

use openxterm::term_screen::{TerminalBuffer, DEFAULT_SCROLLBACK, MAX_SCROLLBACK};

struct Budget {
    name: &'static str,
    measured: f64,
    limit: f64,
    unit: &'static str,
    /// A floor (throughput) rather than a ceiling (time, memory).
    at_least: bool,
}

impl Budget {
    fn passes(&self) -> bool {
        if self.at_least {
            self.measured >= self.limit
        } else {
            self.measured <= self.limit
        }
    }
}

/// The median of `rounds` timings of `work`, after one warm-up.
fn median(rounds: usize, mut work: impl FnMut()) -> Duration {
    work();
    let mut times: Vec<Duration> = (0..rounds)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[rounds / 2]
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn shell_output() -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..20_000 {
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

/// A screen's worth of what real output mixes: colour, accents, CJK, emoji.
fn mixed_screen(cols: usize, rows: usize) -> TerminalBuffer {
    let mut buffer = TerminalBuffer::new(cols, rows);
    let pieces = [
        "\x1b[32mok\x1b[0m ",
        "café ",
        "中文字 ",
        "\x1b[1;31merror:\x1b[0m ",
        "👍 ",
        "e\u{301}t\u{e9} ",
        "─┼─ ",
        "path/to/file.rs:42 ",
    ];
    for row in 0..rows {
        let mut line = String::new();
        let mut index = row;
        while line.chars().count() < cols - 20 {
            line.push_str(pieces[index % pieces.len()]);
            index += 1;
        }
        buffer.feed(line.as_bytes());
        if row + 1 < rows {
            buffer.feed(b"\r\n");
        }
    }
    buffer
}

fn ls_listing(entries: usize) -> String {
    let mut listing = String::from("drwxr-xr-x    2 u g 4096 Jan  1 00:00 /data/.\n");
    for i in 0..entries {
        let (mode, kind) = if i % 10 == 0 {
            ("drwxr-xr-x", "dir")
        } else {
            ("-rw-r--r--", "file")
        };
        listing.push_str(&format!(
            "{mode}    1 user group {:>8} Mar {:>2} 12:{:02} /data/{kind}-{i:05}.txt\n",
            i * 37,
            1 + i % 28,
            i % 60
        ));
    }
    listing
}

#[cfg(unix)]
fn page_size() -> i64 {
    // SAFETY: a question to the C library, with no memory involved.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as i64 }
}

/// The budgets are read from `/proc`, so this runs on Linux only.
#[cfg(not(unix))]
fn page_size() -> i64 {
    4096
}

/// This process's resident memory, from /proc/self/statm.
fn resident_mib() -> f64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: f64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|pages| pages.parse().ok())
        .unwrap_or(0.0);
    let page = page_size() as f64;
    pages * page / (1024.0 * 1024.0)
}

fn main() {
    let mut budgets: Vec<Budget> = Vec::new();

    // Startup: everything before the first frame, against an empty config
    // directory so the measurement is the app's, not this machine's
    // settings.
    let config = std::env::temp_dir().join(format!("openxterm-perf-{}", std::process::id()));
    std::fs::create_dir_all(&config).expect("temp config");
    // Still single-threaded here, so nothing else reads the environment.
    std::env::set_var("XDG_CONFIG_HOME", &config);
    std::env::set_var("XDG_STATE_HOME", &config);
    std::env::set_var("XDG_DATA_HOME", &config);
    let start = Instant::now();
    let prefs = openxterm::ui_prefs::UiPrefs::load();
    let model = openxterm::native_window::NativeWorkstationModel::default();
    let ctx = eframe::egui::Context::default();
    openxterm::terminal_fonts::install_terminal_fonts(&ctx);
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let startup = start.elapsed();
    black_box((&prefs, &model));
    let _ = std::fs::remove_dir_all(&config);
    budgets.push(Budget {
        name: "startup: prefs, sessions, fonts, first frame",
        measured: ms(startup),
        limit: 150.0,
        unit: "ms",
        at_least: false,
    });

    // Terminal output throughput.
    let output = shell_output();
    let mut buffer = TerminalBuffer::new(120, 40);
    let feed = median(5, || buffer.feed(black_box(&output)));
    budgets.push(Budget {
        name: "parser: coloured shell output",
        measured: output.len() as f64 / 1_000_000.0 / feed.as_secs_f64(),
        limit: 30.0,
        unit: "MB/s",
        at_least: true,
    });

    // Rendering: lay out a full 200x50 screen of mixed text on the cell
    // grid, as one frame does. Cold is a screen of all-new lines; warm is a
    // redraw of an unchanged one.
    let screen = mixed_screen(200, 50);
    let lines = screen.screen().styled_lines();
    let font = eframe::egui::FontId::monospace(14.0);
    let theme = &openxterm::term_render::builtin_themes()[0];
    let frame = |ctx: &eframe::egui::Context| {
        let scale = ctx.pixels_per_point();
        ctx.fonts_mut(|fonts| {
            let advance = fonts.glyph_width(&font, 'm');
            let cell_width = openxterm::native_window::terminal_cell_width(advance, scale);
            let fonts = std::cell::RefCell::new(fonts);
            let widths =
                std::cell::RefCell::new(openxterm::term_render::DrawnWidths::new(font.clone()));
            for line in &lines {
                let job = openxterm::term_render::line_layout_on_grid(
                    line,
                    font.clone(),
                    theme,
                    Some(&openxterm::term_render::CellGrid {
                        cell_width,
                        advance: &|text| widths.borrow_mut().of(&mut fonts.borrow_mut(), text),
                    }),
                );
                black_box(fonts.borrow_mut().layout_job(job));
            }
        })
    };
    let start = Instant::now();
    frame(&ctx);
    let cold = start.elapsed();
    let warm = median(21, || frame(&ctx));
    budgets.push(Budget {
        name: "render: 200x50 mixed screen, first layout",
        measured: ms(cold),
        limit: 20.0,
        unit: "ms",
        at_least: false,
    });
    budgets.push(Budget {
        name: "render: 200x50 mixed screen, redraw",
        measured: ms(warm),
        limit: 4.0,
        unit: "ms",
        at_least: false,
    });

    // Memory: a full scrollback, at the default and at the largest setting.
    let cell = std::mem::size_of::<openxterm::term_screen::Cell>();
    let cols = 200;
    let rows = 50;
    let default_mib = (cell * cols * (DEFAULT_SCROLLBACK + rows)) as f64 / (1024.0 * 1024.0);
    let max_mib = (cell * cols * (MAX_SCROLLBACK + rows)) as f64 / (1024.0 * 1024.0);
    budgets.push(Budget {
        name: "memory: 200-col pane, default scrollback, worst case",
        measured: default_mib,
        limit: 16.0,
        unit: "MiB",
        at_least: false,
    });
    budgets.push(Budget {
        name: "memory: 200-col pane, largest scrollback, worst case",
        measured: max_mib,
        limit: 768.0,
        unit: "MiB",
        at_least: false,
    });

    // Interaction: a keypress echoed back onto the grid, and a search of a
    // full default scrollback.
    let mut echo = TerminalBuffer::new(200, 50);
    let keypress = median(1001, || {
        let bytes = openxterm::embedded_terminal::key_to_bytes(
            eframe::egui::Key::A,
            eframe::egui::Modifiers::NONE,
        )
        .unwrap_or_else(|| b"a".to_vec());
        echo.feed(black_box(&bytes));
    });
    budgets.push(Budget {
        name: "interaction: keypress to grid",
        measured: keypress.as_secs_f64() * 1_000_000.0,
        limit: 20.0,
        unit: "us",
        at_least: false,
    });
    let mut full = TerminalBuffer::new(200, 50);
    full.feed(&output);
    let all = full.screen().styled_lines();
    let search = median(11, || {
        black_box(
            all.iter()
                .filter(|line| openxterm::term_screen::search_text(line).contains("file-1999"))
                .count(),
        );
    });
    budgets.push(Budget {
        name: "interaction: search a full scrollback",
        measured: ms(search),
        limit: 20.0,
        unit: "ms",
        at_least: false,
    });

    // Remote workflows: reading a large listing, walking a tree for a copy,
    // planning it, and planning a paste.
    let listing = ls_listing(10_000);
    let directory = openxterm::sftp::RemotePath::new("/data").expect("path");
    let parse = median(11, || {
        black_box(
            openxterm::sftp::parse_sftp_long_listing(directory.clone(), &listing).expect("listing"),
        );
    });
    budgets.push(Budget {
        name: "remote: parse a 10,000-entry listing",
        measured: ms(parse),
        limit: 60.0,
        unit: "ms",
        at_least: false,
    });
    let tree_listing = ls_listing(4_999);
    let plan = median(11, || {
        let tree = openxterm::sftp::walk_remote_tree(
            &directory,
            |dir| {
                if dir.as_str() == "/data" {
                    openxterm::sftp::parse_sftp_long_listing(directory.clone(), &tree_listing)
                        .map_err(std::io::Error::other)
                } else {
                    Ok(Vec::new())
                }
            },
            &|| false,
        )
        .expect("walk")
        .expect("not cancelled");
        black_box(
            openxterm::sftp::copy_tree_plan(
                directory.clone(),
                openxterm::sftp::RemotePath::new("/data copy").expect("path"),
                tree,
            )
            .expect("plan"),
        );
    });
    budgets.push(Budget {
        name: "remote: walk and plan a 5,000-entry folder copy",
        measured: ms(plan),
        limit: 60.0,
        unit: "ms",
        at_least: false,
    });
    let clipboard = openxterm::controllers::remote_clipboard::RemoteClipboard {
        session: "s".to_string(),
        entries: (0..1_000)
            .map(|i| openxterm::controllers::remote_clipboard::ClipEntry {
                path: format!("/src/file-{i}.txt"),
                directory: false,
            })
            .collect(),
        cut: false,
    };
    let taken: Vec<String> = (0..1_000).map(|i| format!("file-{i}.txt")).collect();
    let taken_refs: Vec<&str> = taken.iter().map(String::as_str).collect();
    let paste = median(11, || {
        black_box(openxterm::controllers::remote_clipboard::plan_paste(
            &clipboard,
            "/dst",
            &taken_refs,
        ));
    });
    budgets.push(Budget {
        name: "remote: plan pasting 1,000 files onto clashes",
        measured: ms(paste),
        limit: 30.0,
        unit: "ms",
        at_least: false,
    });

    // Resilience: what untrusted output can cost. Measured as the process's
    // resident memory before and after, so it covers every allocation the
    // screen model makes, not an estimate.
    //
    // A sustained flood: 256 MiB of output through one default pane, the
    // kind a runaway `cat` of a log produces. Scrollback caps what is kept;
    // the budget is that nothing else grows with it.
    let flood_line: Vec<u8> = {
        let mut line = Vec::new();
        for i in 0..4 {
            line.extend_from_slice(format!("\x1b[3{}m{:0>48}\x1b[0m ", i + 1, i).as_bytes());
        }
        line.extend_from_slice(b"\r\n");
        line
    };
    let mut flood_chunk = Vec::with_capacity(1 << 20);
    while flood_chunk.len() + flood_line.len() <= 1 << 20 {
        flood_chunk.extend_from_slice(&flood_line);
    }
    let before = resident_mib();
    let mut flooded = TerminalBuffer::new(200, 50);
    let started = Instant::now();
    for _ in 0..256 {
        flooded.feed(black_box(&flood_chunk));
    }
    let flood_seconds = started.elapsed().as_secs_f64();
    let flood_growth = resident_mib() - before;
    drop(flooded);
    budgets.push(Budget {
        name: "resilience: memory after a 256 MiB output flood",
        measured: flood_growth,
        limit: 48.0,
        unit: "MiB",
        at_least: false,
    });
    budgets.push(Budget {
        name: "resilience: 256 MiB output flood throughput",
        measured: 256.0 / flood_seconds,
        limit: 30.0,
        unit: "MB/s",
        at_least: true,
    });

    // An escape storm: 64 MiB of nothing but SGR, cursor moves, line
    // erases and scroll-region changes, which is what a hostile or broken
    // program can emit instead of text.
    let storm_unit = b"\x1b[38;2;12;34;56;48;5;200;1;3;4m\x1b[12;40H\x1b[K\x1b[3;20r\x1b[?25l\x1b[?25h\x1b[r\x1b[0m\x1b[H";
    let mut storm = Vec::with_capacity(1 << 20);
    while storm.len() + storm_unit.len() <= 1 << 20 {
        storm.extend_from_slice(storm_unit);
    }
    let mut stormed = TerminalBuffer::new(200, 50);
    let storm_time = median(3, || {
        for _ in 0..64 {
            stormed.feed(black_box(&storm));
        }
    });
    budgets.push(Budget {
        name: "resilience: escape-sequence storm throughput",
        measured: 64.0 / storm_time.as_secs_f64(),
        limit: 30.0,
        unit: "MB/s",
        at_least: true,
    });

    // Erase-display is the one sequence whose cost is the screen, not its
    // own length: four bytes clear every cell. The terminal's reader feeds
    // the screen 4 KiB at a time under its lock, so the longest the window
    // can wait on a hostile stream is one 4 KiB read of nothing but `ESC[2J`.
    // Measured on a normal pane and on a 400x100 one (a 4K display).
    for (cols, rows, name, limit) in [
        (
            200,
            50,
            "resilience: 4 KiB erase storm, 200x50 (UI wait)",
            33.0,
        ),
        (
            400,
            100,
            "resilience: 4 KiB erase storm, 400x100 (UI wait)",
            100.0,
        ),
    ] {
        let erases: Vec<u8> = b"\x1b[2J".repeat(4096 / 4);
        let mut pane = TerminalBuffer::new(cols, rows);
        let hold = median(11, || pane.feed(black_box(&erases)));
        budgets.push(Budget {
            name,
            measured: ms(hold),
            limit,
            unit: "ms",
            at_least: false,
        });
    }

    // Many background tabs: 50 panes, each with a screenful of output, as
    // a workstation left with a day's sessions open.
    let before = resident_mib();
    let mut panes: Vec<TerminalBuffer> = (0..50)
        .map(|_| {
            let mut pane = TerminalBuffer::new(200, 50);
            pane.feed(&shell_output()[..64 * 1024]);
            pane
        })
        .collect();
    let panes_growth = resident_mib() - before;
    black_box(&mut panes);
    drop(panes);
    budgets.push(Budget {
        name: "resilience: 50 background panes with output",
        measured: panes_growth,
        limit: 128.0,
        unit: "MiB",
        at_least: false,
    });

    let mut failed = false;
    println!("{:<52} {:>12} {:>14}", "budget", "measured", "limit");
    for budget in &budgets {
        let verdict = if budget.passes() { "ok" } else { "OVER" };
        failed |= !budget.passes();
        println!(
            "{:<52} {:>9.2} {:<3}{}{:>10.2} {:<4} {verdict}",
            budget.name,
            budget.measured,
            budget.unit,
            if budget.at_least { " >= " } else { " <= " },
            budget.limit,
            budget.unit,
        );
    }
    if failed {
        std::process::exit(1);
    }
}
