use std::path::Path;
use std::process::{Child, Command};

/// The default workstation layout, as text.
///
/// The only thing the application reads from this module's layout half is
/// [`WorkstationLayout::summary`], which `native_window::section_detail_text`
/// renders for the Local Terminal section. The nested tab/pane types below are
/// private because nothing outside needs to walk them -- an earlier zenity
/// launcher did, and it is gone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkstationLayout {
    sidebar_title: String,
    tabs: Vec<WorkspaceTab>,
    status: String,
}

impl WorkstationLayout {
    pub fn default_local_terminal() -> Self {
        Self {
            sidebar_title: "Sessions".to_string(),
            tabs: vec![WorkspaceTab::local_terminal()],
            status: "Ready".to_string(),
        }
    }

    pub fn summary(&self) -> String {
        let mut lines = vec![format!("sidebar: {}", self.sidebar_title)];
        for tab in &self.tabs {
            lines.push(format!("tab: {}", tab.title));
            for pane in &tab.panes {
                lines.push(format!("pane: {}", pane.kind.label()));
                lines.push(format!("command: {}", pane.command));
            }
        }
        lines.push(format!("status: {}", self.status));
        lines.join("\n")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct WorkspaceTab {
    title: String,
    panes: Vec<WorkspacePane>,
}

impl WorkspaceTab {
    fn local_terminal() -> Self {
        Self {
            title: "Local Terminal".to_string(),
            panes: vec![WorkspacePane::local_terminal()],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct WorkspacePane {
    kind: PaneKind,
    command: String,
}

impl WorkspacePane {
    fn local_terminal() -> Self {
        Self {
            kind: PaneKind::LocalTerminal,
            command: default_shell_command(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PaneKind {
    LocalTerminal,
}

impl PaneKind {
    fn label(self) -> &'static str {
        match self {
            Self::LocalTerminal => "Local Terminal",
        }
    }
}

/// How a terminal emulator accepts the command to run inside it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecStyle {
    /// `program -e cmd arg...` (xterm, konsole, alacritty, x-terminal-emulator)
    DashE,
    /// `program -x cmd arg...` (xfce4-terminal)
    DashX,
    /// `program -- cmd arg...` (gnome-terminal)
    DoubleDash,
    /// `program cmd arg...` (kitty, foot)
    Trailing,
}

impl ExecStyle {
    fn separator(self) -> Option<&'static str> {
        match self {
            Self::DashE => Some("-e"),
            Self::DashX => Some("-x"),
            Self::DoubleDash => Some("--"),
            Self::Trailing => None,
        }
    }
}

/// A terminal emulator binary paired with the exec style it expects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminalEmulator {
    program: String,
    style: ExecStyle,
}

/// Emulators probed on `$PATH`, in preference order.
const KNOWN_EMULATORS: [(&str, ExecStyle); 8] = [
    ("x-terminal-emulator", ExecStyle::DashE),
    ("gnome-terminal", ExecStyle::DoubleDash),
    ("konsole", ExecStyle::DashE),
    ("xfce4-terminal", ExecStyle::DashX),
    ("kitty", ExecStyle::Trailing),
    ("alacritty", ExecStyle::DashE),
    ("foot", ExecStyle::Trailing),
    ("xterm", ExecStyle::DashE),
];

impl TerminalEmulator {
    pub fn new(program: impl Into<String>, style: ExecStyle) -> Self {
        Self {
            program: program.into(),
            style,
        }
    }

    /// Exec style for a known emulator binary name, if recognized.
    pub fn known_style(program: &str) -> Option<ExecStyle> {
        let name = Path::new(program)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(program);
        KNOWN_EMULATORS
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, style)| *style)
    }

    /// Pick a terminal emulator: `$OPENXTERM_TERMINAL` or `$TERMINAL` if
    /// set, otherwise the first known emulator found on `$PATH`, falling
    /// back to `x-terminal-emulator`.
    pub fn detect() -> Self {
        for var in ["OPENXTERM_TERMINAL", "TERMINAL"] {
            if let Ok(program) = std::env::var(var) {
                if !program.trim().is_empty() {
                    let style = Self::known_style(&program).unwrap_or(ExecStyle::DashE);
                    return Self::new(program, style);
                }
            }
        }
        for (program, style) in KNOWN_EMULATORS {
            if is_on_path(program) {
                return Self::new(program, style);
            }
        }
        Self::new("x-terminal-emulator", ExecStyle::DashE)
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn style(&self) -> ExecStyle {
        self.style
    }

    /// Build a launch plan that runs `command_argv` inside this emulator,
    /// passing each argument separately (no shell string interpolation).
    pub fn plan_for(&self, command_argv: &[String]) -> ExternalTerminalPlan {
        let mut args = Vec::with_capacity(command_argv.len() + 1);
        if let Some(separator) = self.style.separator() {
            args.push(separator.to_string());
        }
        args.extend(command_argv.iter().cloned());
        ExternalTerminalPlan {
            program: self.program.clone(),
            args,
        }
    }
}

fn is_on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(program).is_file())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExternalTerminalPlan {
    program: String,
    args: Vec<String>,
}

impl ExternalTerminalPlan {
    pub fn local_shell(shell: impl Into<String>) -> Self {
        TerminalEmulator::detect().plan_for(&[shell.into()])
    }

    pub fn default_local_shell() -> Self {
        Self::local_shell(default_shell_command())
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    pub fn describe(&self) -> String {
        std::iter::once(self.program.as_str())
            .chain(self.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn spawn(&self) -> std::io::Result<Child> {
        Command::new(&self.program).args(&self.args).spawn()
    }
}

fn default_shell_command() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
}
