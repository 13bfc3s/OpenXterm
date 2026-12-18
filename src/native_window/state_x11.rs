//! "Test X11 forwarding" runs: which sessions are being tested, and the
//! worker channel their verdicts arrive on.

pub(super) struct X11Tests {
    /// Sessions with a test running, so a second click doesn't start another.
    pub(super) running: std::collections::HashSet<String>,
    pub(super) sender: std::sync::mpsc::Sender<(String, crate::controllers::x11_probe::X11Verdict)>,
    pub(super) results:
        std::sync::mpsc::Receiver<(String, crate::controllers::x11_probe::X11Verdict)>,
}

impl Default for X11Tests {
    fn default() -> Self {
        let (sender, results) = std::sync::mpsc::channel();
        Self {
            running: Default::default(),
            sender,
            results,
        }
    }
}
