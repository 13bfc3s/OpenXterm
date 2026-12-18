//! What a terminal pane offers once its process has ended.
//!
//! A finished session's tab stays open with a short menu printed
//! into it: Return closes the tab, R starts the session again, S saves what
//! it printed. The output stays readable and the next step is one key away.
//! Before this, a finished pane just sat there with a stray cursor, and the
//! only sign was a red line in the status bar.

/// What a key does in a pane whose process has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndAction {
    /// Close the pane's tab.
    Close,
    /// Start the same session again in the same place.
    Restart,
    /// Save the pane's text to a file.
    Save,
}

/// A key pressed in a finished pane, reduced to what matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndKey<'a> {
    Enter,
    Text(&'a str),
    Other,
}

/// The first key in `keys` that means something, if any. Every other key is
/// ignored: there is no process left to send it to.
pub fn end_action<'a>(keys: impl IntoIterator<Item = EndKey<'a>>) -> Option<EndAction> {
    keys.into_iter().find_map(|key| match key {
        EndKey::Enter => Some(EndAction::Close),
        EndKey::Text(text) => match text {
            "r" | "R" => Some(EndAction::Restart),
            "s" | "S" => Some(EndAction::Save),
            _ => None,
        },
        EndKey::Other => None,
    })
}

/// How a pane's process ended, read for the program that ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// A session or command that ended; a nonzero code is kept to show.
    Stopped(Option<u32>),
    /// A comparison (`diff`, `cmp`) that ran to the end: whether the inputs
    /// differ. Their exit status 1 is the answer "they differ", not a failure.
    Compared { differ: bool },
}

/// What `exit_code` means for `program` (the argv[0] the pane started).
/// Only a comparison's 0 and 1 are read as results; its 2 and above are
/// trouble, as for anything else.
pub fn ending(program: &str, exit_code: Option<u32>) -> Ending {
    let name = program.rsplit('/').next().unwrap_or(program);
    match (name, exit_code) {
        ("diff" | "cmp", Some(code @ (0 | 1))) => Ending::Compared { differ: code == 1 },
        _ => Ending::Stopped(exit_code),
    }
}

/// The status-bar line for a pane titled `title` that ended this way.
pub fn ending_status(title: &str, ending: Ending) -> String {
    match ending {
        Ending::Compared { differ: true } => format!("'{title}': the files differ"),
        Ending::Compared { differ: false } => format!("'{title}': no differences"),
        Ending::Stopped(_) => format!("'{title}' session stopped"),
    }
}

/// The notice written into a pane when its process ends. It goes to the
/// screen only, never to the pty, and finishes by hiding the cursor, since
/// nothing typed there reaches a program any more.
///
/// A nonzero exit code is worth showing: it is how a dropped connection
/// (ssh's 255) looks different from a shell that was told to exit. A
/// comparison says what it found instead.
pub fn session_end_banner(ending: Ending) -> String {
    let headline = match ending {
        Ending::Stopped(Some(code)) if code != 0 => {
            format!("\x1b[1mSession stopped\x1b[0m (exit code {code})")
        }
        Ending::Stopped(_) => "\x1b[1mSession stopped\x1b[0m".to_string(),
        Ending::Compared { differ: true } => {
            "\x1b[1mComparison finished\x1b[0m: the files differ".to_string()
        }
        Ending::Compared { differ: false } => {
            "\x1b[1mComparison finished\x1b[0m: no differences".to_string()
        }
    };
    let again = match ending {
        Ending::Compared { .. } => "run the comparison again",
        Ending::Stopped(_) => "restart the session",
    };
    format!(
        "\x1b[0m\r\n\r\n{headline}\r\n\
         \x20   - Press \x1b[1m<Return>\x1b[0m to close this tab\r\n\
         \x20   - Press \x1b[1mR\x1b[0m to {again}\r\n\
         \x20   - Press \x1b[1mS\x1b[0m to save the terminal output to a file\r\n\
         \x1b[?25l"
    )
}
