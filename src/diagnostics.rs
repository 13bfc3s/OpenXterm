use std::fmt::{Debug, Display, Formatter};

#[derive(Clone, Eq, PartialEq)]
pub struct Redacted(String);

impl Redacted {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Debug for Redacted {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

impl Display for Redacted {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    Authentication,
    Configuration,
    FileTransfer,
    Network,
    Ssh,
    Storage,
    Terminal,
}

#[derive(Debug, Eq, PartialEq)]
pub struct AppError {
    kind: ErrorKind,
    user_message: String,
    diagnostic: String,
}

impl AppError {
    pub fn new(kind: ErrorKind, user_message: impl Into<String>) -> Self {
        let user_message = user_message.into();

        Self {
            kind,
            diagnostic: user_message.clone(),
            user_message,
        }
    }

    pub fn with_diagnostic(mut self, diagnostic: impl Into<String>) -> Self {
        self.diagnostic = diagnostic.into();
        self
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn user_message(&self) -> &str {
        &self.user_message
    }

    pub fn diagnostic(&self) -> &str {
        &self.diagnostic
    }
}

impl Display for AppError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.user_message)
    }
}

impl std::error::Error for AppError {}

pub trait ResultExt<T> {
    fn context(self, kind: ErrorKind, user_message: impl Into<String>) -> Result<T, AppError>;
}

impl<T, E> ResultExt<T> for Result<T, E>
where
    E: std::error::Error,
{
    fn context(self, kind: ErrorKind, user_message: impl Into<String>) -> Result<T, AppError> {
        self.map_err(|error| AppError::new(kind, user_message).with_diagnostic(error.to_string()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiagnosticTarget(String);

impl DiagnosticTarget {
    pub fn new(value: impl Into<String>) -> Result<Self, DiagnosticPlanError> {
        let value = value.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(DiagnosticPlanError::MissingTarget);
        }
        if !is_safe_target(trimmed) {
            return Err(DiagnosticPlanError::UnsafeTarget);
        }

        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_safe_target(value: &str) -> bool {
    if value
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return false;
    }
    if value.chars().any(|ch| {
        matches!(
            ch,
            ';' | '&' | '|' | '`' | '$' | '<' | '>' | '\\' | '/' | '\'' | '"'
        )
    }) {
        return false;
    }
    if value.contains('-')
        && value
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-')
    {
        return false;
    }

    value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ':'))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkDiagnosticPlan {
    argv: Vec<String>,
}

impl NetworkDiagnosticPlan {
    pub fn ping(target: DiagnosticTarget, count: u8) -> Result<Self, DiagnosticPlanError> {
        if count == 0 || count > 10 {
            return Err(DiagnosticPlanError::UnsafeBound);
        }

        Ok(Self::new([
            "ping",
            "-c",
            &count.to_string(),
            "-W",
            "2",
            target.as_str(),
        ]))
    }

    pub fn dns_lookup(target: DiagnosticTarget) -> Result<Self, DiagnosticPlanError> {
        Ok(Self::new(["getent", "ahosts", target.as_str()]))
    }

    pub fn trace_route(target: DiagnosticTarget) -> Result<Self, DiagnosticPlanError> {
        Ok(Self::new(["tracepath", "-m", "20", target.as_str()]))
    }

    pub fn whois(target: DiagnosticTarget) -> Result<Self, DiagnosticPlanError> {
        Ok(Self::new(["whois", target.as_str()]))
    }

    pub fn tcp_port_check(
        target: DiagnosticTarget,
        port: u16,
    ) -> Result<Self, DiagnosticPlanError> {
        if port == 0 {
            return Err(DiagnosticPlanError::InvalidPort);
        }

        Ok(Self::new([
            "nc",
            "-vz",
            "-w",
            "3",
            target.as_str(),
            &port.to_string(),
        ]))
    }

    pub fn tcp_port_range_check(
        _target: DiagnosticTarget,
        _start_port: u16,
        _end_port: u16,
    ) -> Result<Self, DiagnosticPlanError> {
        Err(DiagnosticPlanError::UnsafePortRange)
    }

    pub fn argv(&self) -> &[String] {
        &self.argv
    }

    fn new<const N: usize>(argv: [&str; N]) -> Self {
        Self {
            argv: argv.iter().map(|value| value.to_string()).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticPlanError {
    MissingTarget,
    InvalidPort,
    UnsafeBound,
    UnsafeTarget,
    UnsafePortRange,
}
