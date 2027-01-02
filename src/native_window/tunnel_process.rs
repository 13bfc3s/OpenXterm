//! Running port-forward processes and paste/pane frames.

use super::*;

/// What one frame of a terminal pane reported back to its tab.
pub(super) struct PaneFrame {
    pub(super) clicked: bool,
    pub(super) hovered: bool,
    /// The status-bar line for a pane whose process exited this frame.
    pub(super) exit_status: Option<String>,
    pub(super) wheel_zoom: Option<f32>,
    /// A link the user clicked.
    pub(super) link: Option<String>,
    /// Clipboard text from a mouse paste, still to be checked and sent.
    pub(super) mouse_paste: Option<String>,
    /// What a key pressed in a finished pane asked for.
    pub(super) end_action: Option<crate::controllers::session_end::EndAction>,
    /// While searching: the current match and how many there are.
    pub(super) search: Option<(usize, usize)>,
}

/// A paste held back for the user to confirm, and where it was going.
pub(super) struct PendingPaste {
    pub(super) targets: Vec<TerminalId>,
    pub(super) text: String,
    pub(super) review: crate::controllers::paste_guard::PasteReview,
    /// "Don't ask again", as ticked in the dialog so far.
    pub(super) stop_asking: bool,
}

/// Under a port-forwards field: the first line that does not parse, or a
/// warning for each forward other computers could use.
pub(super) fn show_forward_feedback(ui: &mut eframe::egui::Ui, text: &str, session: &str) {
    use eframe::egui::{Color32, Label, RichText};
    match crate::controllers::port_forwards::parse_forward_lines(text) {
        Ok(forwards) => {
            for forward in &forwards {
                if let Some(warning) =
                    crate::controllers::port_forwards::exposure_warning(forward, session)
                {
                    ui.add(
                        Label::new(
                            RichText::new(format!("\u{26a0} {warning}"))
                                .color(Color32::from_rgb(220, 170, 60)),
                        )
                        .wrap(),
                    );
                }
            }
        }
        Err(error) => {
            ui.add(Label::new(RichText::new(error).color(Color32::from_rgb(220, 90, 90))).wrap());
        }
    }
}

/// What a button on a tunnel card asks for, held while an exposed tunnel
/// waits for confirmation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TunnelAction {
    Start,
    Restart,
    Connect,
}

impl TunnelAction {
    pub(super) fn confirm_label(self) -> &'static str {
        match self {
            Self::Start => "Start anyway",
            Self::Restart => "Restart anyway",
            Self::Connect => "Open anyway",
        }
    }
}

/// One forward as the tunnel window shows it: `-L 0.0.0.0:8080 → db:5432`.
pub(super) fn forward_text(forward: &PortForward) -> String {
    let bind = forward.bind_host();
    let listen = if bind.contains(':') && !bind.starts_with('[') {
        format!("[{bind}]:{}", forward.bind_port())
    } else {
        format!("{bind}:{}", forward.bind_port())
    };
    match forward.kind() {
        PortForwardKind::Dynamic => format!("-D {listen}  (SOCKS proxy)"),
        kind => format!(
            "{} {listen} \u{2192} {}:{}",
            if kind == PortForwardKind::Local {
                "-L"
            } else {
                "-R"
            },
            forward.destination_host().unwrap_or_default(),
            forward.destination_port().unwrap_or_default()
        ),
    }
}

/// How many of a tunnel's last stderr lines are kept to explain its exit:
/// `ssh` puts the cause a line or two before its final complaint.
pub(super) const TUNNEL_STDERR_LINES: usize = 8;

pub(super) struct TunnelProcess {
    pub(super) child: std::process::Child,
    /// What it was started with, to tell when the session has changed since.
    pub(super) argv: Vec<String>,
    /// The last few lines `ssh` wrote to stderr.
    pub(super) last_stderr: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>,
}

impl TunnelProcess {
    pub(super) fn spawn(argv: &[String], envs: &[(String, String)]) -> std::io::Result<Self> {
        use std::io::BufRead;
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| std::io::Error::other("empty tunnel command"))?;
        let mut command = std::process::Command::new(program);
        command
            .args(args)
            .envs(envs.iter().map(|(key, value)| (key, value)))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        // Quitting kills tunnels in `on_exit`, but a SIGTERM, a logout or a
        // crash never gets there, and a tunnel `ssh` has no terminal whose
        // hangup would end it: it would keep forwarding with nothing left to
        // show or stop it. The kernel ends it with us instead. If OpenXterm
        // died before the request took effect, the child is already orphaned
        // and goes at once.
        //
        // Only Linux can do this. Elsewhere such a tunnel stays (ADR 0005).
        #[cfg(target_os = "linux")]
        // SAFETY: the closure runs between fork and exec and only makes two
        // async-signal-safe system calls; it allocates and locks nothing.
        unsafe {
            use std::os::unix::process::CommandExt;
            let parent = rustix::process::getpid();
            command.pre_exec(move || {
                rustix::process::set_parent_process_death_signal(Some(
                    rustix::process::Signal::TERM,
                ))?;
                if rustix::process::getppid() != Some(parent) {
                    return Err(std::io::Error::other("OpenXterm exited"));
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let last_stderr =
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            let sink = std::sync::Arc::clone(&last_stderr);
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(stderr)
                    .lines()
                    .map_while(Result::ok)
                {
                    let line = line.trim().to_string();
                    if !line.is_empty() {
                        if let Ok(mut last) = sink.lock() {
                            if last.len() == TUNNEL_STDERR_LINES {
                                last.pop_front();
                            }
                            last.push_back(line);
                        }
                    }
                }
            });
        }
        Ok(Self {
            child,
            argv: argv.to_vec(),
            last_stderr,
        })
    }

    /// Why `ssh` stopped, from what it said last.
    pub(super) fn last_error(&self) -> Option<String> {
        let lines: Vec<String> = self.last_stderr.lock().ok()?.iter().cloned().collect();
        crate::controllers::tunnel_supervisor::ssh_failure_reason(&lines)
    }

    pub(super) fn kill(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
