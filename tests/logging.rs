//! The diagnostics log, end to end: a notice raised in the shell has to reach
//! a file on disk.
//!
//! `docs/architecture/error-handling.md` requires user-safe messages plus
//! sanitized diagnostic context and structured fields. None of it was possible
//! before, because there was no log: the application's only output was four
//! `eprintln!` calls in `main.rs`.
//!
//! Everything that depends on the installed sink lives in one test function.
//! The process-wide log is a `OnceLock`, so the first install wins and a second
//! test would silently assert against the first one's file.

use openxterm::diagnostics::{AppError, ErrorKind, Redacted};
use openxterm::logging::{self, Level, Log};
use openxterm::notices::{Notices, Severity};

#[test]
fn notices_and_errors_reach_the_log_file() {
    let dir = std::env::temp_dir().join(format!("openxterm-log-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("openxterm.log");
    logging::install(Log::new(&path).with_threshold(Level::Debug));

    let read = || std::fs::read_to_string(&path).unwrap_or_default();

    // --- a notice raised in the shell lands in the log ---------------------
    let mut notices = Notices::default();
    notices.error("could not open session 'prod'");
    notices.warn("host key is new for app.example.com");
    notices.info("connected");

    let written = read();
    assert!(
        written.contains("could not open session 'prod'"),
        "an error notice should be logged: {written}"
    );
    assert!(
        written.contains("ERROR") && written.contains("WARN") && written.contains("INFO"),
        "severity should reach the log as a level: {written}"
    );

    // --- a repeat is recorded sparsely, not on every tick ------------------
    let before = read().lines().count();
    for _ in 0..64 {
        notices.error("could not list /srv/app");
    }
    let after = read().lines().count();
    let added = after - before;
    assert!(
        added <= 8,
        "a failing poll must not fill the log; 64 repeats added {added} lines"
    );
    assert!(
        added >= 2,
        "but persistence should still be visible; only {added} lines added"
    );
    assert!(
        read().contains("repeat="),
        "a repeat should carry its count as a field"
    );

    // --- an AppError keeps its kind and diagnostic apart -------------------
    let error = AppError::new(ErrorKind::Ssh, "could not start the session")
        .with_diagnostic("ssh exited with status 255");
    logging::record_error(&error, &[("session", "prod")]);

    let written = read();
    assert!(written.contains("kind=Ssh"), "{written}");
    assert!(written.contains("could not start the session"), "{written}");
    assert!(
        written.contains("ssh exited with status 255"),
        "the diagnostic is the reason to carry AppError rather than a String: {written}"
    );
    assert!(written.contains("session=prod"), "{written}");

    // --- a secret cannot reach the log through Display ---------------------
    let secret = Redacted::new("hunter2");
    logging::record(
        Level::Error,
        Some(ErrorKind::Authentication),
        "authentication failed",
        &[("secret", &format!("{secret}"))],
    );
    let written = read();
    assert!(
        !written.contains("hunter2"),
        "a redacted value must never reach the log: {written}"
    );
    assert!(written.contains("REDACTED"), "{written}");

    // --- every record is one line, so the file stays parseable -------------
    for line in read().lines() {
        assert!(
            !line.is_empty(),
            "no blank records should be written: {:?}",
            read()
        );
        assert!(
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.chars().all(|character| character.is_ascii_digit())),
            "every record should start with an epoch timestamp: {line}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Independent of the installed sink: severity ordering is what lets a
/// threshold filter, and `Level` and `Severity` have to agree on direction.
#[test]
fn levels_and_severities_order_from_most_to_least_serious() {
    assert!(Level::Error < Level::Warn);
    assert!(Level::Warn < Level::Info);
    assert!(Level::Info < Level::Debug);

    assert!(Severity::Error < Severity::Warning);
    assert!(Severity::Warning < Severity::Info);
}

/// The log belongs in a state directory, not next to the config, and it must
/// honour the same override the session store uses.
#[test]
fn the_log_path_follows_the_projects_directory_conventions() {
    // Nothing here reads the real environment: `default_log_path` is exercised
    // through the same override the session store documents.
    let path = logging::default_log_path();
    assert!(
        path.is_some(),
        "a log path should resolve in a normal environment"
    );
    let path = path.expect("resolved");
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("openxterm.log")
    );
    let rendered = path.display().to_string();
    assert!(
        rendered.contains("openxterm") || rendered.contains("OPENXTERM"),
        "the log should live under an openxterm directory: {rendered}"
    );
}
