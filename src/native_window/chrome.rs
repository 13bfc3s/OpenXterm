//! Window sections and the ribbon.

pub(super) const SECTIONS: [&str; 8] = [
    "Local Terminal",
    "SSH Sessions",
    "SFTP Browser",
    "Secure Credentials",
    "Port Forwarding",
    "Network Tools",
    "X11 / Remote GUI",
    "Settings",
];

/// What a function-ribbon button does when clicked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RibbonAction {
    /// Open the new-session wizard.
    SessionWizard,
    /// Open a local terminal tab.
    LocalTerminal,
    /// Open the SFTP browser, which has its own window rather than being a
    /// pop-over inside this one.
    SftpWindow,
    /// Open one of [`SECTIONS`] as a pop-over.
    Section(&'static str),
}

/// The workstation-style function ribbon, in the order it is drawn: label, hover
/// text, and what the button does. The toolbar renders this table and
/// [`NativeWorkstationModel::toolbar_actions`] reads its labels, so the two
/// cannot disagree -- previously the toolbar was hand-built and the label list
/// was a separate constant that nothing checked.
///
/// The icon is not in the table: it is a `ph::` constant chosen at the draw
/// site, which is the one part of a ribbon button that is purely presentational.
pub(super) const RIBBON: [(&str, &str, RibbonAction); 6] = [
    (
        "Session",
        "Create a session: pick a type, then fill in its settings",
        RibbonAction::SessionWizard,
    ),
    (
        "Local",
        "Open a local terminal (Ctrl+Shift+T)",
        RibbonAction::LocalTerminal,
    ),
    (
        "SFTP",
        "Browse and transfer files over SFTP (opens its own window)",
        RibbonAction::SftpWindow,
    ),
    (
        "Tools",
        "Network tools: ping, DNS, traceroute, whois, port check",
        RibbonAction::Section("Network Tools"),
    ),
    (
        "Tunneling",
        "Port forwarding and SSH tunnels",
        RibbonAction::Section("Port Forwarding"),
    ),
    (
        "Settings",
        "Interface and terminal settings",
        RibbonAction::Section("Settings"),
    ),
];
