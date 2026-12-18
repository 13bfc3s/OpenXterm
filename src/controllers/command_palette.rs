//! The command palette and the menu bar: what commands exist in a given
//! context, how a query scores against them, and what the menus contain.
//!
//! Menu items fold into the same [`PaletteCommand`] dispatch the palette uses,
//! so a menu entry and its palette twin run identical behavior instead of two
//! copies that drift. Drawing the menus is the shell's job
//! (`native_window::menu_bar_ui`); deciding what is in them is this module's.

use crate::controllers::terminal_workspace::WorkstationShortcut;

/// What a command-palette entry does when chosen. `Shortcut` variants are
/// fed into the existing workstation-shortcut dispatch; the rest are
/// handled by the palette directly.
#[derive(Clone, Debug, PartialEq)]
pub enum PaletteCommand {
    Shortcut(WorkstationShortcut),
    OpenSection(&'static str),
    OpenSession(String),
    SendSnippet(String),
    ClearScrollback,
    /// Toggle multi-broadcast input to every terminal pane.
    ToggleBroadcast,
    /// Toggle the remote-session host status bar.
    ToggleHostStats,
    /// Open the update pop-over and check whether upstream has moved.
    CheckForUpdates,
    /// Save the focused pane's text to a file (Terminal > Save terminal
    /// text).
    SaveTerminalText,
    /// Send the focused pane's text to the print spooler.
    PrintTerminalText,
    /// Show the list of keyboard shortcuts.
    ShowShortcuts,
    /// Open the new-session wizard.
    NewSession,
    /// Reveal the quick-connect field and focus it (Ctrl+K).
    QuickConnect,
    /// Show one of the sidebar's views, opening the sidebar if it is closed.
    Sidebar(crate::ui_prefs::SidebarMode),
    /// Split into a ready-made layout, starting local shells in its panes.
    SplitInto(crate::controllers::split_layout::SplitPreset),
    /// Open an empty split tab, to fill pane by pane.
    EmptySplit,
    /// Show the About window: version, license, where the project lives.
    About,
    /// A Remote files toolbar button, run as if clicked, on the browser
    /// beside the active session.
    RemoteFiles(crate::controllers::remote_files_toolbar::ToolbarButton),
    /// Switch Remote files between Follow and Pinned.
    ToggleFollow,
    /// Edit the active tab's title in place, as the tab's menu does.
    RenameTab,
    /// Open another tab like the active one (same shell, session or SFTP).
    DuplicateTab,
    /// Close every tab but the active one.
    CloseOtherTabs,
    /// Open the active tab's saved session log.
    OpenSessionLog,
    /// Upload a file open for editing: (session, remote path).
    UploadEdits(String, String),
    /// Stop editing a file and remove its local copy: (session, remote path).
    FinishEditing(String, String),
}

/// A file open for editing, as the palette offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenEditEntry {
    pub session: String,
    pub remote_path: String,
    /// Saved in the editor and not uploaded yet.
    pub unsent: bool,
}

/// The Remote files actions the palette offers: every toolbar button that
/// can act now, the Follow/Pinned switch, and Upload edits / Done for each
/// file open for editing.
///
/// These had no keyboard path: the listing's own keys cover moving, opening,
/// renaming, deleting, copying and pasting, but Upload, Download, New folder,
/// Open terminal here, Follow and the open-edit buttons were buttons only,
/// and Tab from the listing hands the keyboard back to the terminal. Found
/// in the keyboard-only pass of #150. `toolbar` is `None` when no Remote
/// files browser is showing; `following` likewise.
pub fn remote_files_entries(
    toolbar: Option<&crate::controllers::remote_files_toolbar::Toolbar>,
    following: Option<bool>,
    edits: &[OpenEditEntry],
) -> Vec<PaletteEntry> {
    use crate::controllers::remote_files_toolbar::ToolbarButton;
    let mut entries = Vec::new();
    if let Some(toolbar) = toolbar {
        for button in ToolbarButton::ALL {
            // The listing's own keys already do these, and Home is a key
            // press away (Backspace to the top); keep the palette to what
            // the keys cannot reach.
            let keyboard_only_gap = matches!(
                button,
                ToolbarButton::Upload
                    | ToolbarButton::Download
                    | ToolbarButton::NewFolder
                    | ToolbarButton::Terminal
                    | ToolbarButton::Home
            );
            if keyboard_only_gap && button.enabled(toolbar) {
                entries.push(PaletteEntry::new(
                    format!("Remote files: {}", button.name()),
                    button.key().unwrap_or("Remote files"),
                    PaletteCommand::RemoteFiles(button),
                ));
            }
        }
    }
    if let Some(following) = following {
        let label = if following {
            "Remote files: Pin here (stop following the terminal)"
        } else {
            "Remote files: Follow the terminal's folder"
        };
        entries.push(PaletteEntry::new(
            label,
            "Remote files",
            PaletteCommand::ToggleFollow,
        ));
    }
    for edit in edits {
        let name = edit
            .remote_path
            .rsplit('/')
            .next()
            .unwrap_or(&edit.remote_path);
        let upload = if edit.unsent {
            format!("Upload edits \u{25cf}: {name}")
        } else {
            format!("Upload edits: {name}")
        };
        let hint = format!("{} \u{00b7} {}", edit.session, edit.remote_path);
        entries.push(PaletteEntry::new(
            upload,
            hint.clone(),
            PaletteCommand::UploadEdits(edit.session.clone(), edit.remote_path.clone()),
        ));
        entries.push(PaletteEntry::new(
            format!("Done editing: {name}"),
            hint,
            PaletteCommand::FinishEditing(edit.session.clone(), edit.remote_path.clone()),
        ));
    }
    entries
}

/// Every keyboard shortcut, as (keys, what it does), grouped in the order
/// the Help > Keyboard shortcuts window lists them. Kept beside the menus
/// that show the same chords, so a change to one is in view of the other.
pub fn keyboard_shortcuts() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Ctrl+Shift+T", "New local terminal"),
        ("Ctrl+Shift+W", "Close tab"),
        ("Ctrl+Tab / Ctrl+PageDown", "Next tab"),
        ("Ctrl+Shift+Tab / Ctrl+PageUp", "Previous tab"),
        ("Alt+1 \u{2026} Alt+9", "Go to tab 1-9"),
        ("Ctrl+Shift+PageUp / PageDown", "Move tab left / right"),
        ("Ctrl+Shift+D", "Split pane right"),
        ("Ctrl+Shift+E", "Split pane down"),
        ("Ctrl+Shift+Left / Right", "Previous / next pane"),
        ("Ctrl+Shift+Z", "Maximize or restore pane"),
        ("Ctrl+Shift+C", "Copy the selection"),
        ("Ctrl+Shift+V", "Paste the clipboard"),
        ("Right-click", "Paste the clipboard"),
        ("Middle-click", "Paste the selection"),
        ("Shift+right-click", "Pane menu"),
        ("Ctrl+Shift+F", "Find in scrollback"),
        (
            "Ctrl++ / Ctrl+- / Ctrl+0",
            "Terminal font larger / smaller / reset",
        ),
        ("Ctrl+wheel", "Terminal font size"),
        ("Ctrl+Shift+wheel", "Interface scale"),
        ("Ctrl+K", "Quick connect"),
        ("Ctrl+Shift+Q", "Quit OpenXterm"),
        (
            "Ctrl+Shift+M (or F10 outside a terminal)",
            "Open the menu bar",
        ),
        ("Ctrl+Shift+P", "Command palette"),
        ("Ctrl+Shift+B", "Show or hide the sidebar"),
        ("Ctrl+,", "Settings"),
        (
            "Ctrl+Shift+O",
            "Remote files: arrows, Enter, Backspace, F2, Delete, F5",
        ),
        ("F11", "Fullscreen"),
        (
            "Return / R / S",
            "In a stopped session: close / restart / save",
        ),
    ]
}

/// One row in the command palette: a searchable title, a right-aligned
/// hint (keybinding or category), and the action to run.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteEntry {
    pub title: String,
    pub hint: String,
    pub command: PaletteCommand,
}

impl PaletteEntry {
    fn new(title: impl Into<String>, hint: impl Into<String>, command: PaletteCommand) -> Self {
        Self {
            title: title.into(),
            hint: hint.into(),
            command,
        }
    }
}

/// Build the palette entries for the current context: global actions
/// always, terminal-only actions when a terminal tab is focused, then a
/// row per saved session and (in a terminal) per snippet. Pure so the
/// available-command set is unit-testable.
pub fn build_palette_entries(
    has_terminal: bool,
    sessions: &[String],
    snippets: &[String],
) -> Vec<PaletteEntry> {
    use WorkstationShortcut as S;
    let mut entries = vec![
        PaletteEntry::new(
            "New local terminal",
            "Ctrl+Shift+T",
            PaletteCommand::Shortcut(S::OpenLocalTerminal),
        ),
        PaletteEntry::new("New session\u{2026}", "session", PaletteCommand::NewSession),
        PaletteEntry::new("Quick connect", "Ctrl+K", PaletteCommand::QuickConnect),
        PaletteEntry::new(
            "Toggle sidebar",
            "Ctrl+Shift+B",
            PaletteCommand::Shortcut(S::ToggleSidebar),
        ),
        PaletteEntry::new(
            "Go to Sessions",
            "sidebar",
            PaletteCommand::Sidebar(crate::ui_prefs::SidebarMode::Sessions),
        ),
        PaletteEntry::new(
            "Go to Tools",
            "sidebar",
            PaletteCommand::Sidebar(crate::ui_prefs::SidebarMode::Tools),
        ),
        PaletteEntry::new(
            "Go to Snippets",
            "sidebar",
            PaletteCommand::Sidebar(crate::ui_prefs::SidebarMode::Snippets),
        ),
        PaletteEntry::new(
            "Go to Remote files",
            "Ctrl+Shift+O",
            PaletteCommand::Shortcut(S::FocusRemoteFiles),
        ),
        PaletteEntry::new(
            "Toggle fullscreen",
            "F11",
            PaletteCommand::Shortcut(S::ToggleFullscreen),
        ),
        PaletteEntry::new(
            "Increase terminal font",
            "Ctrl++",
            PaletteCommand::Shortcut(S::IncreaseTerminalFontSize),
        ),
        PaletteEntry::new(
            "Decrease terminal font",
            "Ctrl+-",
            PaletteCommand::Shortcut(S::DecreaseTerminalFontSize),
        ),
        PaletteEntry::new(
            "Reset terminal font",
            "Ctrl+0",
            PaletteCommand::Shortcut(S::ResetTerminalFontSize),
        ),
        PaletteEntry::new(
            "Toggle host status bar",
            "Remote sessions",
            PaletteCommand::ToggleHostStats,
        ),
        PaletteEntry::new(
            "Settings",
            "Ctrl+,",
            PaletteCommand::Shortcut(S::OpenSettings),
        ),
        // Any tab, not only a terminal's: Home and the SFTP workspace are
        // tabs too, and the menus offer these whatever is focused.
        PaletteEntry::new(
            "Next tab",
            "Ctrl+PageDown",
            PaletteCommand::Shortcut(S::NextTerminalTab),
        ),
        PaletteEntry::new(
            "Previous tab",
            "Ctrl+PageUp",
            PaletteCommand::Shortcut(S::PreviousTerminalTab),
        ),
        PaletteEntry::new("Keyboard shortcuts", "help", PaletteCommand::ShowShortcuts),
        PaletteEntry::new("Check for updates", "help", PaletteCommand::CheckForUpdates),
        PaletteEntry::new("About OpenXterm", "help", PaletteCommand::About),
        PaletteEntry::new(
            "Quit OpenXterm",
            "Ctrl+Shift+Q",
            PaletteCommand::Shortcut(S::Quit),
        ),
        PaletteEntry::new(
            "Split: empty layout",
            "pick sessions",
            PaletteCommand::EmptySplit,
        ),
    ];
    // Layouts work with or without a terminal showing: with none, every
    // pane starts a new local shell.
    entries.extend(crate::controllers::split_layout::SPLIT_PRESETS.iter().map(
        |(label, preset)| {
            PaletteEntry::new(
                format!("Split: {label}"),
                "local shells",
                PaletteCommand::SplitInto(*preset),
            )
        },
    ));
    if has_terminal {
        entries.extend([
            PaletteEntry::new(
                "Toggle multi-broadcast",
                "All panes",
                PaletteCommand::ToggleBroadcast,
            ),
            PaletteEntry::new(
                "Split pane right",
                "Ctrl+Shift+D",
                PaletteCommand::Shortcut(S::SplitActiveTerminalPane),
            ),
            PaletteEntry::new(
                "Split pane down",
                "Ctrl+Shift+E",
                PaletteCommand::Shortcut(S::SplitActiveTerminalPaneDown),
            ),
            PaletteEntry::new(
                "Maximize/restore pane",
                "Ctrl+Shift+Z",
                PaletteCommand::Shortcut(S::ToggleMaximizedPane),
            ),
            PaletteEntry::new(
                "Find in scrollback",
                "Ctrl+Shift+F",
                PaletteCommand::Shortcut(S::FocusTerminalSearch),
            ),
            PaletteEntry::new(
                "Clear scrollback",
                "terminal",
                PaletteCommand::ClearScrollback,
            ),
            PaletteEntry::new(
                "Save terminal text",
                "terminal",
                PaletteCommand::SaveTerminalText,
            ),
            PaletteEntry::new(
                "Print terminal text",
                "terminal",
                PaletteCommand::PrintTerminalText,
            ),
            PaletteEntry::new(
                "Close terminal tab",
                "Ctrl+Shift+W",
                PaletteCommand::Shortcut(S::CloseActiveTerminal),
            ),
            // The tab's right-click menu, for the keyboard (#150).
            PaletteEntry::new("Set tab title\u{2026}", "tab", PaletteCommand::RenameTab),
            PaletteEntry::new("Duplicate tab", "tab", PaletteCommand::DuplicateTab),
            PaletteEntry::new("Close other tabs", "tab", PaletteCommand::CloseOtherTabs),
            PaletteEntry::new("Open session log", "tab", PaletteCommand::OpenSessionLog),
            PaletteEntry::new(
                "Move tab left",
                "Ctrl+Shift+PageUp",
                PaletteCommand::Shortcut(S::MoveTerminalTabLeft),
            ),
            PaletteEntry::new(
                "Move tab right",
                "Ctrl+Shift+PageDown",
                PaletteCommand::Shortcut(S::MoveTerminalTabRight),
            ),
            PaletteEntry::new(
                "Next pane",
                "Ctrl+Shift+Right",
                PaletteCommand::Shortcut(S::NextTerminalPane),
            ),
            PaletteEntry::new(
                "Previous pane",
                "Ctrl+Shift+Left",
                PaletteCommand::Shortcut(S::PreviousTerminalPane),
            ),
        ]);
    }
    // Workspace sections, most useful first. Settings is above, as its own
    // action with its shortcut.
    for section in [
        "SSH Sessions",
        "SFTP Browser",
        "Network Tools",
        "Port Forwarding",
        "X11 / Remote GUI",
        "Secure Credentials",
    ] {
        // Named as the toolbar names it too, so typing the button's word
        // finds it: "tunnel" found nothing while the entry said only "Port
        // Forwarding" and the button "Tunneling".
        let title = match section {
            "Port Forwarding" => "Go to: Tunneling (Port Forwarding)".to_string(),
            _ => format!("Go to: {section}"),
        };
        entries.push(PaletteEntry::new(
            title,
            "workspace",
            PaletteCommand::OpenSection(section),
        ));
    }
    for name in sessions {
        entries.push(PaletteEntry::new(
            format!("Open session: {name}"),
            "session",
            PaletteCommand::OpenSession(name.clone()),
        ));
    }
    if has_terminal {
        for name in snippets {
            entries.push(PaletteEntry::new(
                format!("Send snippet: {name}"),
                "snippet",
                PaletteCommand::SendSnippet(name.clone()),
            ));
        }
    }
    entries
}

/// Fuzzy subsequence score for a palette query against a title
/// (case-insensitive). `None` when the query is not a subsequence; lower
/// scores are better. An empty query matches everything with score 0.
/// Earlier and more contiguous matches score lower.
pub fn palette_score(query: &str, title: &str) -> Option<i64> {
    if query.is_empty() {
        return Some(0);
    }
    let title: Vec<char> = title.to_lowercase().chars().collect();
    let mut score: i64 = 0;
    let mut pos = 0usize;
    let mut last_match: Option<usize> = None;
    for qc in query.to_lowercase().chars() {
        if qc.is_whitespace() {
            continue;
        }
        let found = title[pos..].iter().position(|tc| *tc == qc)?;
        let index = pos + found;
        // Penalize distance from the previous match (gaps) and reward the
        // very first character matching the query start.
        score += index as i64;
        if let Some(prev) = last_match {
            if index != prev + 1 {
                score += 4; // non-contiguous gap penalty
            }
        }
        last_match = Some(index);
        pos = index + 1;
    }
    Some(score)
}

/// Indices of `entries` whose title matches `query`, best match first
/// (ties keep original order).
pub fn filter_palette(entries: &[PaletteEntry], query: &str) -> Vec<usize> {
    let mut scored: Vec<(usize, i64)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| palette_score(query, &entry.title).map(|s| (index, s)))
        .collect();
    scored.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    scored.into_iter().map(|(index, _)| index).collect()
}

/// What a menu-bar item does when chosen. `Run` folds into the same
/// [`PaletteCommand`] dispatch the command palette uses, so a menu item
/// and its palette twin execute identical behavior rather than duplicated
/// logic; `OpenPalette` is UI chrome that reveals the palette overlay.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    Run(PaletteCommand),
    OpenPalette,
}

/// One entry inside a menu: a runnable action, a non-clickable info line
/// (version, availability hints), or a separator between groups.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    Action {
        label: String,
        hint: String,
        command: MenuCommand,
        /// Shown greyed out when false. A menu keeps its shape whatever is
        /// focused: an action that needs a terminal stays where it always
        /// is, unavailable, rather than vanishing and moving the rest.
        enabled: bool,
    },
    Info(String),
    Separator,
}

impl MenuItem {
    fn action(label: impl Into<String>, hint: impl Into<String>, command: MenuCommand) -> Self {
        MenuItem::Action {
            label: label.into(),
            hint: hint.into(),
            command,
            enabled: true,
        }
    }

    fn shortcut(
        label: impl Into<String>,
        hint: impl Into<String>,
        shortcut: WorkstationShortcut,
    ) -> Self {
        MenuItem::action(
            label,
            hint,
            MenuCommand::Run(PaletteCommand::Shortcut(shortcut)),
        )
    }

    fn section(label: impl Into<String>, section: &'static str) -> Self {
        MenuItem::action(
            label,
            "",
            MenuCommand::Run(PaletteCommand::OpenSection(section)),
        )
    }

    /// The same item, available only when `enabled`.
    fn enabled_if(mut self, enabled: bool) -> Self {
        if let MenuItem::Action { enabled: slot, .. } = &mut self {
            *slot = enabled;
        }
        self
    }
}

/// How many saved sessions the Sessions menu lists before pointing at the
/// Sessions view for the rest: past this a menu is a list to scroll, not a
/// menu to read.
pub const MENU_SESSION_LIMIT: usize = 12;

/// A top-level application menu (Terminal, Sessions, View, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<MenuItem>,
}

/// Build the application menu bar for the current context. Every runnable
/// item carries a [`MenuCommand`], so the menus dispatch through the same
/// action definitions as the command palette instead of reimplementing
/// behavior. Terminal-only actions are always listed and greyed out without
/// a terminal focused, so a menu keeps its shape; the palette, which is a
/// search rather than a map, leaves them out instead
/// ([`build_palette_entries`]). Pure, so the menu structure is unit-testable.
pub fn build_menu_bar(
    has_terminal: bool,
    sessions: &[String],
    snippets: &[String],
    version: &str,
) -> Vec<Menu> {
    use PaletteCommand as C;
    use WorkstationShortcut as S;

    let t = has_terminal;
    let terminal = vec![
        MenuItem::shortcut("New local terminal", "Ctrl+Shift+T", S::OpenLocalTerminal),
        MenuItem::Separator,
        MenuItem::shortcut(
            "Split pane right",
            "Ctrl+Shift+D",
            S::SplitActiveTerminalPane,
        )
        .enabled_if(t),
        MenuItem::shortcut(
            "Split pane down",
            "Ctrl+Shift+E",
            S::SplitActiveTerminalPaneDown,
        )
        .enabled_if(t),
    ];
    let terminal = terminal
        .into_iter()
        .chain(
            crate::controllers::split_layout::SPLIT_PRESETS
                .iter()
                .map(|(label, preset)| {
                    MenuItem::action(
                        format!("Split: {label}"),
                        "",
                        MenuCommand::Run(C::SplitInto(*preset)),
                    )
                }),
        )
        .chain([
            MenuItem::action("Split: empty layout", "", MenuCommand::Run(C::EmptySplit)),
            MenuItem::shortcut("Next pane", "Ctrl+Shift+Right", S::NextTerminalPane).enabled_if(t),
            MenuItem::shortcut("Previous pane", "Ctrl+Shift+Left", S::PreviousTerminalPane)
                .enabled_if(t),
            MenuItem::shortcut(
                "Maximize/restore pane",
                "Ctrl+Shift+Z",
                S::ToggleMaximizedPane,
            )
            .enabled_if(t),
            MenuItem::Separator,
            MenuItem::shortcut("Find in scrollback", "Ctrl+Shift+F", S::FocusTerminalSearch)
                .enabled_if(t),
            MenuItem::action("Clear scrollback", "", MenuCommand::Run(C::ClearScrollback))
                .enabled_if(t),
            MenuItem::action(
                "Save terminal text\u{2026}",
                "",
                MenuCommand::Run(C::SaveTerminalText),
            )
            .enabled_if(t),
            MenuItem::action(
                "Print terminal text",
                "",
                MenuCommand::Run(C::PrintTerminalText),
            )
            .enabled_if(t),
            MenuItem::Separator,
            MenuItem::shortcut("Next tab", "Ctrl+Tab", S::NextTerminalTab),
            MenuItem::shortcut("Previous tab", "Ctrl+Shift+Tab", S::PreviousTerminalTab),
            MenuItem::shortcut("Move tab left", "Ctrl+Shift+PageUp", S::MoveTerminalTabLeft)
                .enabled_if(t),
            MenuItem::shortcut(
                "Move tab right",
                "Ctrl+Shift+PageDown",
                S::MoveTerminalTabRight,
            )
            .enabled_if(t),
            MenuItem::shortcut("Close tab", "Ctrl+Shift+W", S::CloseActiveTerminal).enabled_if(t),
            MenuItem::Separator,
            // The tab's right-click menu, for the keyboard.
            MenuItem::action("Set tab title\u{2026}", "", MenuCommand::Run(C::RenameTab))
                .enabled_if(t),
            MenuItem::action("Duplicate tab", "", MenuCommand::Run(C::DuplicateTab)).enabled_if(t),
            MenuItem::action("Close other tabs", "", MenuCommand::Run(C::CloseOtherTabs))
                .enabled_if(t),
            MenuItem::action("Open session log", "", MenuCommand::Run(C::OpenSessionLog))
                .enabled_if(t),
            MenuItem::Separator,
            MenuItem::shortcut("Quit", "Ctrl+Shift+Q", S::Quit),
        ])
        .collect::<Vec<_>>();

    let mut sessions_menu = vec![
        MenuItem::action("New session\u{2026}", "", MenuCommand::Run(C::NewSession)),
        MenuItem::action("Quick connect", "Ctrl+K", MenuCommand::Run(C::QuickConnect)),
        MenuItem::section("Manage sessions\u{2026}", "SSH Sessions"),
        MenuItem::Separator,
    ];
    if sessions.is_empty() {
        sessions_menu.push(MenuItem::Info("No saved sessions".to_string()));
    } else {
        for name in sessions.iter().take(MENU_SESSION_LIMIT) {
            sessions_menu.push(MenuItem::action(
                name.clone(),
                "",
                MenuCommand::Run(C::OpenSession(name.clone())),
            ));
        }
        if sessions.len() > MENU_SESSION_LIMIT {
            sessions_menu.push(MenuItem::section(
                format!(
                    "{} more in Sessions\u{2026}",
                    sessions.len() - MENU_SESSION_LIMIT
                ),
                "SSH Sessions",
            ));
        }
    }

    let view = vec![
        MenuItem::action("Command palette", "Ctrl+Shift+P", MenuCommand::OpenPalette),
        MenuItem::Separator,
        MenuItem::shortcut("Toggle sidebar", "Ctrl+Shift+B", S::ToggleSidebar),
        MenuItem::action(
            "Go to Sessions",
            "",
            MenuCommand::Run(C::Sidebar(crate::ui_prefs::SidebarMode::Sessions)),
        ),
        MenuItem::action(
            "Go to Tools",
            "",
            MenuCommand::Run(C::Sidebar(crate::ui_prefs::SidebarMode::Tools)),
        ),
        MenuItem::action(
            "Go to Snippets",
            "",
            MenuCommand::Run(C::Sidebar(crate::ui_prefs::SidebarMode::Snippets)),
        ),
        MenuItem::shortcut("Go to Remote files", "Ctrl+Shift+O", S::FocusRemoteFiles),
        MenuItem::shortcut("Toggle fullscreen", "F11", S::ToggleFullscreen),
        MenuItem::Separator,
        MenuItem::shortcut(
            "Increase terminal font",
            "Ctrl++",
            S::IncreaseTerminalFontSize,
        ),
        MenuItem::shortcut(
            "Decrease terminal font",
            "Ctrl+-",
            S::DecreaseTerminalFontSize,
        ),
        MenuItem::shortcut("Reset terminal font", "Ctrl+0", S::ResetTerminalFontSize),
        MenuItem::Separator,
        MenuItem::action(
            "Toggle host status bar",
            "",
            MenuCommand::Run(C::ToggleHostStats),
        ),
        // Broadcast applies to terminal panes.
        MenuItem::action(
            "Toggle multi-broadcast",
            "",
            MenuCommand::Run(C::ToggleBroadcast),
        )
        .enabled_if(t),
    ];

    let tools = vec![
        MenuItem::section("SFTP Browser", "SFTP Browser"),
        MenuItem::section("Network Tools", "Network Tools"),
        MenuItem::section("Port Forwarding", "Port Forwarding"),
        MenuItem::section("X11 / Remote GUI", "X11 / Remote GUI"),
        MenuItem::section("Secure Credentials", "Secure Credentials"),
    ];

    let settings = vec![MenuItem::shortcut(
        "Open settings\u{2026}",
        "Ctrl+,",
        S::OpenSettings,
    )];

    let mut macros = Vec::new();
    if has_terminal && !snippets.is_empty() {
        for name in snippets {
            macros.push(MenuItem::action(
                format!("Send: {name}"),
                "",
                MenuCommand::Run(C::SendSnippet(name.clone())),
            ));
        }
        macros.push(MenuItem::Separator);
    } else {
        let reason = if has_terminal {
            "No snippets defined"
        } else {
            "Open a terminal to send snippets"
        };
        macros.push(MenuItem::Info(reason.to_string()));
        macros.push(MenuItem::Separator);
    }
    // The same action as Settings > Open settings (Ctrl+,), not a second way
    // to open the window.
    macros.push(MenuItem::shortcut(
        "Manage snippets\u{2026}",
        "Ctrl+,",
        S::OpenSettings,
    ));

    let help = vec![
        MenuItem::action("Command palette", "Ctrl+Shift+P", MenuCommand::OpenPalette),
        MenuItem::action(
            "Keyboard shortcuts",
            "",
            MenuCommand::Run(PaletteCommand::ShowShortcuts),
        ),
        MenuItem::Separator,
        MenuItem::action(
            "Check for updates\u{2026}",
            "",
            MenuCommand::Run(PaletteCommand::CheckForUpdates),
        ),
        MenuItem::Separator,
        MenuItem::action(
            format!("About OpenXterm {version}"),
            "",
            MenuCommand::Run(PaletteCommand::About),
        ),
    ];

    vec![
        Menu {
            title: "Terminal",
            items: terminal,
        },
        Menu {
            title: "Sessions",
            items: sessions_menu,
        },
        Menu {
            title: "View",
            items: view,
        },
        Menu {
            title: "Tools",
            items: tools,
        },
        Menu {
            title: "Settings",
            items: settings,
        },
        Menu {
            title: "Macros",
            items: macros,
        },
        Menu {
            title: "Help",
            items: help,
        },
    ]
}

/// Whether a menu entry can take the keyboard cursor: an enabled action, not
/// a separator, an information line, or a greyed-out action.
pub fn menu_item_selectable(item: &MenuItem) -> bool {
    matches!(item, MenuItem::Action { enabled: true, .. })
}

/// The item Down (`down`) or Up moves the menu bar's keyboard cursor to,
/// among `selectable` (see [`menu_item_selectable`]), from `at`. Steps over
/// what cannot be chosen and wraps round, as desktop menus do; `None` when
/// nothing in the menu can be chosen.
///
/// egui moves focus by screen position, which did not reach the items of a
/// menu opened from the keyboard, so the menu bar keeps its own cursor
/// (the #150 follow-up that gave the menus a keyboard route).
pub fn menu_item_step(selectable: &[bool], at: Option<usize>, down: bool) -> Option<usize> {
    let count = selectable.len();
    if !selectable.contains(&true) {
        return None;
    }
    let mut index = match (at, down) {
        (None, true) => count - 1,
        (None, false) => 0,
        (Some(at), _) => at.min(count - 1),
    };
    for _ in 0..count {
        index = if down {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        };
        if selectable[index] {
            return Some(index);
        }
    }
    None
}

/// The menu Left (`right` false) or Right switches to among `count`,
/// wrapping round.
pub fn menu_switch(at: usize, right: bool, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    if right {
        (at + 1) % count
    } else {
        (at + count - 1) % count
    }
}
