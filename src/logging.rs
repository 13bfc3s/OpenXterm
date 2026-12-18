//! The application diagnostics log.
//!
//! `docs/architecture/error-handling.md` requires user-safe messages plus
//! sanitized diagnostic context, structured fields, and enough detail to debug
//! an argv or path problem without logging secrets. None of it could happen
//! before: there was no log at all. The only output the application produced
//! was four `eprintln!` calls in `main.rs`, so a user reporting a failed SSH or
//! SFTP operation had nothing to attach but one line of status-bar text.
//!
//! Note this is the *diagnostics* log, not the session history that
//! **Settings > Logging** controls. That one records what a remote host printed;
//! this one records what OpenXterm did.
//!
//! Written in-house rather than on `tracing-subscriber` or `env_logger`. The
//! crate depends on ten things, deliberately, and what is needed here is a
//! level, some fields, a file, and a size cap. `tracing` and `log` are already
//! in the lock graph as transitive dependencies of eframe and wgpu, but neither
//! is usable as a sink without pulling in a subscriber tree.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::diagnostics::{AppError, ErrorKind};

/// How much a record matters. Ordered, so a threshold can filter.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
        }
    }
}

/// The default cap before the log rolls over. Small enough to attach to a bug
/// report, large enough to hold a session's worth of failures.
pub const DEFAULT_MAX_BYTES: u64 = 1_024 * 1_024;

/// Render one record as a single line.
///
/// Timestamps are milliseconds since the Unix epoch. That avoids a calendar
/// dependency and hand-rolled date arithmetic, and `date -d @<seconds>` turns
/// it back into something human. It is also unambiguous about time zones, which
/// a local timestamp in a bug report never is.
///
/// Every field value is escaped, and quoted when it contains a space, a quote
/// or an `=`. That is not cosmetic: a diagnostic carrying a newline could
/// otherwise forge a second log line, and diagnostics quote remote paths and
/// argv the user does not control.
pub fn format_record(
    millis: u128,
    level: Level,
    kind: Option<ErrorKind>,
    message: &str,
    fields: &[(&str, &str)],
) -> String {
    let mut line = String::with_capacity(96);
    let _ = write!(line, "{millis} {}", level.label());
    if let Some(kind) = kind {
        let _ = write!(line, " kind={kind:?}");
    }
    let _ = write!(line, " msg={}", quote_value(message));
    for (key, value) in fields {
        let _ = write!(line, " {key}={}", quote_value(value));
    }
    line
}

fn quote_value(value: &str) -> String {
    let escaped: String = value
        .chars()
        .flat_map(|character| match character {
            '\n' => "\\n".chars().collect::<Vec<_>>(),
            '\r' => "\\r".chars().collect(),
            '\t' => "\\t".chars().collect(),
            '"' => "\\\"".chars().collect(),
            '\\' => "\\\\".chars().collect(),
            other => vec![other],
        })
        .collect();
    if escaped.is_empty() || escaped.contains(' ') || escaped.contains('=') {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// An append-only log file with a size cap.
#[derive(Debug)]
pub struct Log {
    path: PathBuf,
    max_bytes: u64,
    threshold: Level,
}

impl Log {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            max_bytes: DEFAULT_MAX_BYTES,
            threshold: Level::Info,
        }
    }

    pub fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    pub fn with_threshold(mut self, threshold: Level) -> Self {
        self.threshold = threshold;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append a record. Failures are swallowed on purpose: a log that cannot
    /// be written must not take down the operation it was describing, and there
    /// is nowhere better to report it to.
    pub fn write(
        &self,
        level: Level,
        kind: Option<ErrorKind>,
        message: &str,
        fields: &[(&str, &str)],
    ) {
        if level > self.threshold {
            return;
        }
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_millis())
            .unwrap_or_default();
        let line = format_record(millis, level, kind, message, fields);
        let _ = self.append(&line);
    }

    fn append(&self, line: &str) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        self.roll_if_oversized()?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(file, "{line}")
    }

    /// One generation of history is kept. Two files of a bounded size is a
    /// predictable amount of disk for something nobody is watching.
    fn roll_if_oversized(&self) -> std::io::Result<()> {
        let Ok(metadata) = std::fs::metadata(&self.path) else {
            return Ok(());
        };
        if metadata.len() < self.max_bytes {
            return Ok(());
        }
        let previous = self.path.with_extension("log.1");
        let _ = std::fs::remove_file(&previous);
        std::fs::rename(&self.path, &previous)
    }
}

/// Where the log lives, following the same resolution order as the session
/// store: `$OPENXTERM_CONFIG_DIR`, `$XDG_STATE_HOME/openxterm`, then
/// `$HOME/.local/state/openxterm`.
///
/// State rather than config, because a log is neither configuration nor cache:
/// losing it is fine, but it should survive until someone reads it.
pub fn default_log_path() -> Option<PathBuf> {
    const FILE: &str = "openxterm.log";
    if let Some(dir) = std::env::var_os("OPENXTERM_CONFIG_DIR") {
        return Some(PathBuf::from(dir).join(FILE));
    }
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("openxterm").join(FILE));
        }
    }
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("openxterm")
            .join(FILE),
    )
}

static LOG: OnceLock<Option<Mutex<Log>>> = OnceLock::new();

/// Install the process-wide log. Later calls are ignored, so a test or the
/// askpass helper cannot fight the workstation over the sink.
pub fn install(log: Log) {
    let _ = LOG.set(Some(Mutex::new(log)));
}

/// Install the log at [`default_log_path`], if there is one.
pub fn install_default() {
    let _ = LOG.set(default_log_path().map(|path| Mutex::new(Log::new(path))));
}

fn with_log(action: impl FnOnce(&Log)) {
    if let Some(Some(lock)) = LOG.get() {
        if let Ok(log) = lock.lock() {
            action(&log);
        }
    }
}

/// Record a message with structured fields.
pub fn record(level: Level, kind: Option<ErrorKind>, message: &str, fields: &[(&str, &str)]) {
    with_log(|log| log.write(level, kind, message, fields));
}

/// Record an [`AppError`], keeping its user-facing message and its diagnostic
/// context as separate fields.
///
/// This is the reason the shell should carry `AppError` rather than flattening
/// to `String` at the boundary: the kind and the diagnostic are exactly what a
/// log is for, and a `String` has thrown both away.
pub fn record_error(error: &AppError, fields: &[(&str, &str)]) {
    let diagnostic = error.diagnostic();
    let mut all: Vec<(&str, &str)> = Vec::with_capacity(fields.len() + 1);
    all.extend_from_slice(fields);
    if !diagnostic.is_empty() {
        all.push(("diagnostic", diagnostic));
    }
    record(Level::Error, Some(error.kind()), error.user_message(), &all);
}

/// Record an [`AppError`] and return only its user-facing half.
///
/// The shell carries `Result<_, String>` in 57 places, so an `AppError` arriving
/// at that boundary loses its kind and its diagnostic — the two things a log
/// exists to keep. Converting all 57 signatures is a large mechanical change
/// that belongs with the module extraction; until then, making the flattening
/// point also the logging point means the diagnostic survives even though the
/// UI only ever sees the safe message.
///
/// Written for `.map_err(logging::flatten)`.
pub fn flatten(error: AppError) -> String {
    record_error(&error, &[]);
    error.user_message().to_string()
}

/// Record a failure that only has a message, which is most of the shell today.
pub fn record_failure(message: &str, fields: &[(&str, &str)]) {
    record(Level::Error, None, message, fields);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_carries_its_level_kind_message_and_fields() {
        let line = format_record(
            1_724_000_000_000,
            Level::Error,
            Some(ErrorKind::Ssh),
            "could not start the session",
            &[("session", "prod"), ("program", "ssh")],
        );
        assert_eq!(
            line,
            "1724000000000 ERROR kind=Ssh msg=\"could not start the session\" \
             session=prod program=ssh"
        );
    }

    /// A diagnostic can contain a remote path or an argv the user did not
    /// choose. Without escaping, a newline in one would forge a second record.
    #[test]
    fn a_field_cannot_forge_a_second_record() {
        let line = format_record(
            1,
            Level::Error,
            None,
            "listing failed",
            &[("path", "/srv/a\n1724000000001 ERROR msg=forged")],
        );
        assert_eq!(line.lines().count(), 1, "one record, one line: {line}");
        assert!(
            line.contains("\\n"),
            "the newline should be escaped: {line}"
        );
        // The forged text is still present — it has to be, it is the value.
        // What matters is that it sits inside a quoted field, so nothing
        // reading the log a line at a time sees a second record.
        let quoted = line
            .split_once("path=\"")
            .map(|(_, rest)| rest)
            .unwrap_or_else(|| panic!("the field should be quoted: {line}"));
        assert!(
            quoted.contains("ERROR msg=forged") && quoted.ends_with('"'),
            "the forged text belongs inside a closed quoted value: {line}"
        );
    }

    #[test]
    fn an_empty_field_is_still_parseable() {
        let line = format_record(1, Level::Info, None, "", &[("path", "")]);
        assert!(line.contains("msg=\"\""), "{line}");
        assert!(line.contains("path=\"\""), "{line}");
    }

    #[test]
    fn a_level_below_the_threshold_is_not_written() {
        let dir = std::env::temp_dir().join(format!("openxterm-log-{}", std::process::id()));
        let path = dir.join("threshold.log");
        let _ = std::fs::remove_file(&path);
        let log = Log::new(&path).with_threshold(Level::Warn);

        log.write(Level::Debug, None, "chatter", &[]);
        assert!(
            !path.exists() || std::fs::read_to_string(&path).unwrap().is_empty(),
            "debug should be filtered out at a warn threshold"
        );

        log.write(Level::Error, None, "a real failure", &[]);
        let written = std::fs::read_to_string(&path).expect("the error should be written");
        assert!(written.contains("a real failure"), "{written}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_rolls_instead_of_growing_without_bound() {
        let dir = std::env::temp_dir().join(format!("openxterm-roll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("roll.log");
        let log = Log::new(&path).with_max_bytes(200);

        for index in 0..40 {
            log.write(Level::Info, None, "padding padding padding", &[("n", "x")]);
            assert!(index < 40);
        }

        let current = std::fs::metadata(&path)
            .expect("the current log exists")
            .len();
        assert!(
            current < 400,
            "the live log should have rolled rather than grown, got {current} bytes"
        );
        assert!(
            path.with_extension("log.1").exists(),
            "one generation of history should be kept"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A secret wrapped in `Redacted` cannot reach the log through `Display`,
    /// which is the property the error-handling doc requires.
    #[test]
    fn a_redacted_value_stays_redacted_in_a_field() {
        use crate::diagnostics::Redacted;

        let secret = Redacted::new("hunter2");
        let rendered = format!("{secret}");
        let line = format_record(
            1,
            Level::Error,
            None,
            "auth failed",
            &[("secret", &rendered)],
        );
        assert!(!line.contains("hunter2"), "{line}");
        assert!(line.contains("REDACTED"), "{line}");
    }
}
