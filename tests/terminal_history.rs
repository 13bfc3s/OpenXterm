use std::path::PathBuf;

use openxterm::terminal_history::{history_file_name, read_history, HistoryLog, HistoryRetention};

/// A unique temp file path for one test, cleaned up on drop.
struct TempHistory {
    path: PathBuf,
}

impl TempHistory {
    fn new(tag: &str) -> Self {
        let directory = std::env::temp_dir()
            .join("openxterm-history-tests")
            .join(format!(
                "{}-{}-{tag}",
                std::process::id(),
                // A per-call counter keeps parallel tests from colliding.
                COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("history test directory");
        Self {
            path: directory.join("history.log"),
        }
    }
}

impl Drop for TempHistory {
    fn drop(&mut self) {
        if let Some(directory) = self.path.parent() {
            let _ = std::fs::remove_dir_all(directory);
        }
    }
}

static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[test]
fn history_file_name_is_safe_case_folded_and_stable() {
    // Case-folded and punctuation-collapsed, so a host maps to one file.
    assert_eq!(history_file_name("Example.COM"), "example_com.log");
    assert_eq!(history_file_name("10.0.0.5"), "10_0_0_5.log");
    assert_eq!(history_file_name("host"), history_file_name("HOST"));

    // A hostile host string can never escape the history directory.
    for host in ["../../etc/passwd", "a/b/c", "..", "/abs/path"] {
        let name = history_file_name(host);
        assert!(!name.contains('/'), "{host} -> {name} has a separator");
        assert!(!name.contains(".."), "{host} -> {name} has ..");
    }

    // Blank falls back to a fixed name; distinct hosts stay distinct.
    assert_eq!(history_file_name("   "), "host.log");
    assert_ne!(history_file_name("alpha"), history_file_name("beta"));
}

#[cfg(unix)]
#[test]
fn history_files_are_private_to_the_current_user() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempHistory::new("private");
    let log = HistoryLog::open(temp.path.clone(), HistoryRetention::Unlimited).expect("open");
    drop(log);

    assert_eq!(
        std::fs::metadata(&temp.path)
            .expect("history metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[test]
fn reopening_appends_to_the_same_file() {
    let temp = TempHistory::new("append");

    let mut log =
        HistoryLog::open(temp.path.clone(), HistoryRetention::Unlimited).expect("open history");
    log.append_lines(&["one".to_string(), "two".to_string()]);
    drop(log);

    // Reconnecting to the same host reuses the file and keeps appending.
    let mut log =
        HistoryLog::open(temp.path.clone(), HistoryRetention::Unlimited).expect("reopen history");
    log.append_lines(&["three".to_string()]);
    drop(log);

    assert_eq!(read_history(&temp.path), "one\ntwo\nthree\n");
}

#[test]
fn line_retention_keeps_only_the_newest_lines() {
    let temp = TempHistory::new("lines");
    std::fs::write(&temp.path, "a\nb\nc\nd\ne\n").expect("seed file");

    // Opening with a line cap trims the existing over-cap history at once.
    let log = HistoryLog::open(temp.path.clone(), HistoryRetention::Lines(2)).expect("open");
    drop(log);

    assert_eq!(read_history(&temp.path), "d\ne\n");
}

#[test]
fn byte_retention_keeps_the_newest_bytes_at_a_line_boundary() {
    let temp = TempHistory::new("bytes");
    // 15 bytes total; three five-byte lines.
    std::fs::write(&temp.path, "aaaa\nbbbb\ncccc\n").expect("seed file");

    // Keeping the last 6 bytes lands mid-line, so the tail is advanced to
    // the next line boundary: only the final whole line survives.
    let log = HistoryLog::open(temp.path.clone(), HistoryRetention::Bytes(6)).expect("open");
    drop(log);

    assert_eq!(read_history(&temp.path), "cccc\n");
}

#[test]
fn unlimited_retention_never_trims() {
    let temp = TempHistory::new("unlimited");
    let seeded = "line-a\nline-b\nline-c\n".repeat(100);
    std::fs::write(&temp.path, &seeded).expect("seed file");

    let mut log = HistoryLog::open(temp.path.clone(), HistoryRetention::Unlimited).expect("open");
    log.append_lines(&["tail".to_string()]);
    drop(log);

    assert_eq!(read_history(&temp.path), format!("{seeded}tail\n"));
}

#[test]
fn appending_past_the_cap_trims_back_to_it() {
    let temp = TempHistory::new("append-trim");
    let mut log = HistoryLog::open(temp.path.clone(), HistoryRetention::Lines(50)).expect("open");
    // Append well past the hysteresis threshold so a retention pass runs.
    let lines: Vec<String> = (0..5000).map(|index| format!("line-{index}")).collect();
    log.append_lines(&lines);
    drop(log);

    let stored = read_history(&temp.path);
    let rows: Vec<&str> = stored.lines().collect();
    assert_eq!(rows.len(), 50, "should trim back to the 50-line cap");
    assert_eq!(rows.last().copied(), Some("line-4999"));
    assert_eq!(rows.first().copied(), Some("line-4950"));
}

/// Run `script` in a terminal logging to `history`, and return the log once
/// the session's end marker is in it.
#[cfg(unix)]
fn log_of_session(history: &TempHistory, label: &str, script: &str) -> String {
    use openxterm::embedded_terminal::EmbeddedTerminal;
    use openxterm::terminal_history::HistoryTarget;

    let argv = vec!["/bin/sh".to_string(), "-c".to_string(), script.to_string()];
    let target = HistoryTarget {
        path: history.path.clone(),
        retention: HistoryRetention::Unlimited,
        label: label.to_string(),
    };
    let _terminal = EmbeddedTerminal::spawn_with_env(label, &argv, &[], 80, 24, Some(target))
        .expect("pty spawn should succeed");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let log = read_history(&history.path);
        if log.contains(&format!("=== {label} | ended ")) {
            return log;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no end marker in: {log:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn a_session_log_keeps_the_output_that_never_scrolled_between_its_markers() {
    let history = TempHistory::new("framed");
    let log = log_of_session(&history, "web", "printf 'first\\nsecond\\n'");
    let lines: Vec<&str> = log.lines().collect();
    assert!(lines[0].starts_with("=== web | connected "), "{log:?}");
    assert_eq!(&lines[1..3], &["first", "second"]);
    assert!(lines[3].starts_with("=== web | ended "), "{log:?}");
    assert_eq!(lines.len(), 4, "{log:?}");
}

#[cfg(unix)]
#[test]
fn a_session_ending_in_a_full_screen_app_logs_the_shell_screen_beneath_it() {
    let history = TempHistory::new("alternate");
    let log = log_of_session(
        &history,
        "web",
        "printf 'shell-line\\n\\033[?1049hfull-screen-only'",
    );
    assert!(log.contains("\nshell-line\n"), "{log:?}");
    assert!(!log.contains("full-screen-only"), "{log:?}");
}
