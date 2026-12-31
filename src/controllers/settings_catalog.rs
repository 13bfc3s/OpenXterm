//! The Settings window's structure, and the index that makes it searchable.
//!
//! Settings used to be one scroll holding every preference. That became six
//! pages of labeled groups, which fixed "the clipboard controls are midway down
//! a twelve-row Terminal list" - but six pages only move the problem: someone
//! looking for *right-click paste* still has to guess which page it is on, and
//! a page can only explain itself with a one-line summary at the top.
//!
//! So the pages, their groups, and every individual setting are catalogued here
//! as data:
//!
//! - [`SettingsPage`] is the page itself, with the line that says what it
//!   covers. It lives here rather than in the shell because it is the key
//!   everything else in this module is filed under.
//! - [`GROUPS`] gives each group on a page a sentence of context, so a group is
//!   introduced rather than being a bare border around some rows.
//! - [`CATALOG`] lists the settings, with the words someone would actually
//!   search for and the keyboard gesture that does the same thing. [`search`]
//!   turns a typed query into the settings that answer it, and each result
//!   names its page and group - so the answer to "where is right-click paste"
//!   is one keystroke away rather than a hunt.
//!
//! The two tables are held together by tests, not by care:
//! every [`CATALOG`] entry's group must exist in [`GROUPS`] for the same page,
//! and every group must have at least one setting under it.

/// One page of the Settings window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum SettingsPage {
    /// Window-wide behavior: scale, resize locks, where config lives.
    #[default]
    General,
    /// How the application chrome looks.
    Appearance,
    /// The embedded terminal's text, colors, and behavior.
    Terminal,
    /// Copy/paste chords, mouse paste, and what applications may do.
    Clipboard,
    /// On-disk session history.
    Logging,
    /// Saved commands available from every terminal tab.
    Snippets,
}

impl SettingsPage {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Appearance,
        Self::Terminal,
        Self::Clipboard,
        Self::Logging,
        Self::Snippets,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Terminal => "Terminal",
            Self::Clipboard => "Clipboard",
            Self::Logging => "Logging",
            Self::Snippets => "Snippets",
        }
    }

    /// One line under the tab row saying what the page covers, so the page is
    /// self-describing rather than a bare grid of labels.
    pub const fn summary(self) -> &'static str {
        match self {
            Self::General => "Interface scale, resize locks, and where OpenXterm keeps its files.",
            Self::Appearance => {
                "Colors, accent, and layout for the OpenXterm window itself \u{2014} the terminal's \
                 own colors are on the Terminal page."
            }
            Self::Terminal => "Text, colors, scrollback, and behavior inside terminal panes.",
            Self::Clipboard => {
                "Which keys and mouse buttons copy and paste, and what applications may do."
            }
            Self::Logging => "Whether terminal output is written to disk, and how much is kept.",
            Self::Snippets => "Saved commands available from every terminal tab's Snippets menu.",
        }
    }

    /// Position in [`SettingsPage::ALL`], so search results can be ordered the
    /// way the tab row is.
    pub fn order(self) -> usize {
        Self::ALL
            .iter()
            .position(|page| *page == self)
            .unwrap_or(Self::ALL.len())
    }
}

/// A group of related settings on a page: the bordered frame's caption, and the
/// sentence that introduces it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsGroup {
    pub page: SettingsPage,
    /// The caption, which is also how [`SettingEntry::group`] refers to it.
    pub title: &'static str,
    /// What the group is for, in one sentence. Shown under the caption.
    pub blurb: &'static str,
}

/// Every group, in the order its page draws them.
pub const GROUPS: &[SettingsGroup] = &[
    SettingsGroup {
        page: SettingsPage::General,
        title: "Interface scale",
        blurb: "Zoom the whole window. Independent of the terminal's own font size.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Remote files pane",
        blurb: "What the sidebar does when you open a session that can speak SFTP.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Resize locks",
        blurb: "Freeze parts of the layout so a stray mouse gesture cannot disturb it. \
                Keyboard shortcuts and these settings keep working.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Window system",
        blurb: "How the window opens on a Wayland desktop.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Quitting",
        blurb: "What happens when you close OpenXterm with sessions still connected.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Updates",
        blurb: "Whether OpenXterm asks git about its upstream branch at launch.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Configuration files",
        blurb: "Where preferences, schemes and saved sessions live on disk.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Application color scheme",
        blurb: "The window's own colors. Pick a scheme, or filter the gallery by name, \
                author or lightness.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Accent color",
        blurb: "Override the selected scheme's highlight color without building a whole \
                scheme of your own.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Surfaces",
        blurb: "How panels and buttons are shaded.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Sidebar",
        blurb: "The contextual panel down the left-hand side.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Custom chrome schemes",
        blurb: "Build a window scheme slot by slot, or derive one from any terminal \
                color scheme in a single click.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Text and colors",
        blurb: "What terminal output looks like: its color scheme, typeface and size.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Custom color schemes",
        blurb: "Build a terminal scheme from its background, foreground and sixteen ANSI \
                slots, or bring one in from elsewhere.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Terminal profiles",
        blurb: "Named presets for shell, scheme and font size, assignable per saved session.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Behavior",
        blurb: "How a pane reacts to output, the bell, and clicked links.",
    },
    SettingsGroup {
        page: SettingsPage::Clipboard,
        title: "Copy and paste",
        blurb: "Whichever chord you bind to the clipboard, the other half of the pair \
                still reaches the shell as its control byte.",
    },
    SettingsGroup {
        page: SettingsPage::Clipboard,
        title: "Terminal applications",
        blurb: "What a program running in a pane \u{2014} local or remote \u{2014} may do to \
                your desktop clipboard.",
    },
    SettingsGroup {
        page: SettingsPage::Logging,
        title: "Session history on disk",
        blurb: "Off by default: captured output can contain secrets echoed to the terminal.",
    },
    SettingsGroup {
        page: SettingsPage::Snippets,
        title: "Snippets",
        blurb: "Commands you keep, sendable to any terminal tab from the Snippets menu.",
    },
];

/// One searchable setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingEntry {
    pub page: SettingsPage,
    /// The [`SettingsGroup::title`] this setting sits under.
    pub group: &'static str,
    /// The row's label, as the page draws it.
    pub label: &'static str,
    /// What the setting does, in one line.
    pub blurb: &'static str,
    /// Words someone would type looking for this, that are not already in the
    /// label. Synonyms and the names of the things it affects.
    pub keywords: &'static [&'static str],
    /// The keyboard or mouse gesture that does the same thing, when there is
    /// one. Also searched, so typing a chord finds the setting that governs it.
    pub shortcut: Option<&'static str>,
}

/// Every setting the search can find.
pub const CATALOG: &[SettingEntry] = &[
    SettingEntry {
        page: SettingsPage::General,
        group: "Interface scale",
        label: "UI scale",
        blurb: "Zooms the whole window - chrome, sidebar and terminal together.",
        keywords: &["zoom", "dpi", "hidpi", "bigger", "smaller", "size", "text"],
        shortcut: Some("Ctrl+Shift+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Show on connect",
        blurb: "Opens the sidebar on Remote files when a session that can speak SFTP opens.",
        keywords: &["sftp", "files", "browser", "sidebar", "workstation"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Follow the terminal automatically",
        blurb: "Moves the remote files pane whenever the shell changes directory.",
        keywords: &["sftp", "cwd", "directory", "osc7", "track", "follow"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Open folders with a single click",
        blurb: "Enters a folder in the sidebar file panes on one click instead of two.",
        keywords: &[
            "sftp", "files", "click", "double", "navigate", "folder", "open",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Transfers at once per session",
        blurb:
            "How many uploads and downloads run together for one session; the rest wait as queued.",
        keywords: &[
            "sftp",
            "transfer",
            "upload",
            "download",
            "parallel",
            "concurrent",
            "queue",
            "limit",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Resize locks",
        label: "Lock panel dividers",
        blurb: "Ignores drags on the sidebar edge and the pane splitters.",
        keywords: &["freeze", "splitter", "divider", "drag", "layout", "sidebar"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Resize locks",
        label: "Lock UI scale",
        blurb: "Ignores the whole-window zoom gesture; the slider still works.",
        keywords: &["freeze", "zoom", "wheel", "scroll"],
        shortcut: Some("Ctrl+Shift+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Resize locks",
        label: "Lock terminal font zoom",
        blurb: "Ignores the font-size gesture; the keyboard shortcuts still work.",
        keywords: &["freeze", "font", "zoom", "wheel", "scroll"],
        shortcut: Some("Ctrl+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Window system",
        label: "Use native Wayland",
        blurb:
            "Native Wayland instead of XWayland; files dropped from a file manager need XWayland.",
        keywords: &[
            "wayland", "xwayland", "x11", "drag", "drop", "scaling", "blurry",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Quitting",
        label: "Ask before quitting while connected",
        blurb: "Lists the sessions, tunnels and transfers quitting would end, and waits for Quit.",
        keywords: &["quit", "exit", "close", "confirm", "disconnect", "warn"],
        shortcut: Some("Ctrl+Shift+Q"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Updates",
        label: "Check for updates on launch",
        blurb: "Runs git fetch in the background at startup and notes when upstream is ahead.",
        keywords: &["update", "upgrade", "git", "fetch", "version", "network"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Configuration files",
        label: "File locations",
        blurb: "The resolved paths to prefs.json and the saved-session store.",
        keywords: &[
            "prefs.json",
            "config",
            "path",
            "folder",
            "directory",
            "sessions",
            "where",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Application color scheme",
        label: "UI color scheme",
        blurb: "The window's palette, from the gallery of built-in and custom schemes.",
        keywords: &[
            "theme",
            "chrome",
            "dark",
            "light",
            "palette",
            "colours",
            "nord",
            "dracula",
            "solarized",
            "gruvbox",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Accent color",
        label: "Accent color",
        blurb: "The highlight used for selection, links and pressed controls.",
        keywords: &["accent", "highlight", "selection", "link", "colour", "tint"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Surfaces",
        label: "Gradients and highlights",
        blurb: "Subtle vertical shading with a lit top edge, or flat fills.",
        keywords: &["gradient", "gloss", "flat", "shading", "shiny", "buttons"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Sidebar",
        label: "Show the contextual sidebar",
        blurb: "The panel holding saved sessions, remote files and session details.",
        keywords: &["sidebar", "panel", "hide", "show", "collapse"],
        shortcut: Some("Ctrl+Shift+B"),
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Custom chrome schemes",
        label: "Custom chrome schemes",
        blurb: "Build a window scheme, or derive one from a terminal color scheme.",
        keywords: &[
            "custom", "editor", "swatch", "build", "derive", "match", "contrast",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Text and colors",
        label: "Terminal color scheme",
        blurb: "The background, foreground and sixteen ANSI colors terminal output uses.",
        keywords: &[
            "theme",
            "ansi",
            "palette",
            "colours",
            "background",
            "scheme",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Text and colors",
        label: "Font",
        blurb: "Which installed monospace family terminal text is drawn in.",
        keywords: &["font", "typeface", "family", "monospace", "ligatures"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Text and colors",
        label: "Font size",
        blurb: "Terminal text size in points, 8 to 32.",
        keywords: &["font", "size", "points", "zoom", "bigger", "smaller"],
        shortcut: Some("Ctrl+= / Ctrl+- / Ctrl+wheel"),
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Custom color schemes",
        label: "Import or export a color scheme",
        blurb: "Paste in a scheme from terminal.sexy, Windows Terminal or Xresources, \
                or copy one out to share.",
        keywords: &[
            "import",
            "export",
            "share",
            "paste",
            "json",
            "xresources",
            "terminal.sexy",
            "iterm",
            "windows terminal",
            "backup",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Terminal profiles",
        label: "Terminal profiles",
        blurb: "Named shell/scheme/size presets, assignable to a saved session.",
        keywords: &["profile", "preset", "shell", "bash", "zsh", "per-session"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Scrollback",
        blurb: "How many lines are kept above the live screen, per pane.",
        keywords: &["scrollback", "buffer", "lines", "history", "scroll"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Bell",
        blurb: "What happens when an application rings the terminal bell.",
        keywords: &[
            "bell", "beep", "flash", "visual", "border", "alert", "sound",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Output highlighting",
        blurb: "Tints URLs, IP addresses and error keywords in otherwise-uncolored output.",
        keywords: &["highlight", "url", "ip", "error", "warning", "colorize"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Links",
        blurb: "Whether a clicked link is confirmed before it opens in the browser.",
        keywords: &["link", "url", "browser", "open", "warn", "confirm"],
        shortcut: Some("Ctrl+click"),
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Selection",
        blurb: "Copies the terminal selection to the clipboard as soon as the drag ends.",
        keywords: &["select", "copy", "mouse", "drag", "primary", "automatic"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Paste safety",
        blurb:
            "Shows a paste before sending it when it would run several lines or hides characters.",
        keywords: &[
            "paste",
            "multi-line",
            "multiline",
            "warn",
            "confirm",
            "newline",
            "pastejacking",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Copy chord",
        blurb: "Which of Ctrl+C and Ctrl+Shift+C copies; the other sends the interrupt.",
        keywords: &["ctrl+c", "ctrl+shift+c", "keyboard", "interrupt", "sigint"],
        shortcut: Some("Ctrl+C / Ctrl+Shift+C"),
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Paste chord",
        blurb: "Which of Ctrl+V and Ctrl+Shift+V pastes; the other sends its control byte.",
        keywords: &["ctrl+v", "ctrl+shift+v", "keyboard"],
        shortcut: Some("Ctrl+V / Ctrl+Shift+V"),
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Mouse paste",
        blurb: "Which mouse button pastes into a terminal, or neither.",
        keywords: &[
            "right-click",
            "right click",
            "middle-click",
            "middle click",
            "button",
            "mouse",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Terminal applications",
        label: "Remote clipboard",
        blurb: "Whether a program may write to your clipboard with OSC 52 - tmux and vim do.",
        keywords: &[
            "osc52", "osc 52", "remote", "tmux", "vim", "security", "allow",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Save history",
        blurb: "Writes each remote host's output to its own append-only log file.",
        keywords: &["log", "logging", "record", "transcript", "audit", "disk"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Storage folder",
        blurb: "Where the logs and saved transcripts go; the resolved path is always shown.",
        keywords: &["folder", "path", "directory", "where", "output", "location"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Retention",
        blurb: "How a log is bounded: a line cap, a size cap, or unlimited.",
        keywords: &[
            "retention",
            "lines",
            "size",
            "megabytes",
            "gigabytes",
            "cap",
            "rotate",
            "unlimited",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Snippets,
        group: "Snippets",
        label: "Saved snippets",
        blurb: "Commands sendable to any pane; auto-run ones execute immediately.",
        keywords: &[
            "snippet",
            "command",
            "macro",
            "auto-run",
            "broadcast",
            "send",
        ],
        shortcut: None,
    },
];

/// The groups on one page, in draw order.
pub fn groups_for(page: SettingsPage) -> impl Iterator<Item = &'static SettingsGroup> {
    GROUPS.iter().filter(move |group| group.page == page)
}

/// A group's sentence of context, or `None` if the group is not catalogued.
///
/// `None` rather than an empty string so the shell draws no space at all for an
/// uncatalogued group, instead of a blank line that looks like a rendering bug.
pub fn group_blurb(page: SettingsPage, title: &str) -> Option<&'static str> {
    GROUPS
        .iter()
        .find(|group| group.page == page && group.title == title)
        .map(|group| group.blurb)
}

/// The settings on one page, in catalog order.
pub fn entries_for(page: SettingsPage) -> impl Iterator<Item = &'static SettingEntry> {
    CATALOG.iter().filter(move |entry| entry.page == page)
}

/// How well one search term matches one entry; 0 means it does not.
///
/// The weights rank *where* the term hit, because that is what predicts intent:
/// someone typing `bell` wants the setting called Bell, not the three settings
/// whose descriptions mention it. A keyword is worth nearly as much as the label
/// because keywords are the words that are not in the label - `right-click` is
/// how people ask for Mouse paste.
fn term_score(entry: &SettingEntry, term: &str) -> u32 {
    let label = entry.label.to_lowercase();
    if label == term {
        return 12;
    }
    if label.starts_with(term) {
        return 9;
    }
    if label.split_whitespace().any(|word| word.starts_with(term)) {
        return 7;
    }
    if label.contains(term) {
        return 5;
    }
    if entry
        .keywords
        .iter()
        .any(|keyword| keyword.eq_ignore_ascii_case(term))
    {
        return 6;
    }
    if entry
        .keywords
        .iter()
        .any(|keyword| keyword.to_lowercase().contains(term))
    {
        return 4;
    }
    if entry
        .shortcut
        .is_some_and(|shortcut| shortcut.to_lowercase().contains(term))
    {
        return 4;
    }
    if entry.group.to_lowercase().contains(term) {
        return 3;
    }
    if entry.page.label().to_lowercase().contains(term) {
        return 2;
    }
    if entry.blurb.to_lowercase().contains(term) {
        return 1;
    }
    0
}

/// The settings a typed query is asking for, best first.
///
/// Every term has to hit something, so a second word narrows the result rather
/// than widening it: `paste mouse` is one setting, not seven. Ties fall back to
/// the tab row's own order and then the label, so the list never reorders itself
/// between two keystrokes that scored the same.
pub fn search(query: &str) -> Vec<&'static SettingEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = query.split_whitespace().collect();
    let mut hits: Vec<(u32, &'static SettingEntry)> = CATALOG
        .iter()
        .filter_map(|entry| {
            let mut total = 0;
            for term in &terms {
                let score = term_score(entry, term);
                if score == 0 {
                    return None;
                }
                total += score;
            }
            Some((total, entry))
        })
        .collect();
    hits.sort_by(|(a_score, a), (b_score, b)| {
        b_score
            .cmp(a_score)
            .then_with(|| a.page.order().cmp(&b.page.order()))
            .then_with(|| a.label.cmp(b.label))
    });
    hits.into_iter().map(|(_, entry)| entry).collect()
}

/// How many results the search list shows before it says how many are left.
///
/// The list sits above the page it is searching, so a long one pushes the
/// settings themselves off screen - which is the opposite of the point.
pub const MAX_VISIBLE_RESULTS: usize = 6;

/// `"Appearance \u{203a} Sidebar"` - where a result lives, as one string.
pub fn location(entry: &SettingEntry) -> String {
    format!("{} \u{203a} {}", entry.page.label(), entry.group)
}
