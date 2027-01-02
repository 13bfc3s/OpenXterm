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

    /// One line under the page's name saying what the page covers, so the page is
    /// self-describing rather than a bare grid of labels.
    pub const fn summary(self) -> &'static str {
        match self {
            Self::General => "The window, starting and quitting, and the remote files pane.",
            Self::Appearance => "Colors and layout of the OpenXterm window itself.",
            Self::Terminal => "Text, colors and behavior inside terminals.",
            Self::Clipboard => {
                "How you copy and paste, and what programs may do with your clipboard."
            }
            Self::Logging => "Whether terminal output is saved to disk, and how much is kept.",
            Self::Snippets => "Commands you use often, ready to send to a terminal.",
        }
    }

    /// Position in [`SettingsPage::ALL`], so search results can be ordered the
    /// way the page list is.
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
        title: "Window",
        blurb: "How big the OpenXterm window draws, and how it opens on a Wayland desktop.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Starting and quitting",
        blurb: "What OpenXterm does when it opens and when it closes.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Remote files pane",
        blurb: "The file browser in the sidebar, for sessions that can transfer files.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Resize locks",
        blurb: "Stop a stray mouse gesture from changing the layout. Keyboard shortcuts \
                and these settings keep working.",
    },
    SettingsGroup {
        page: SettingsPage::General,
        title: "Configuration files",
        blurb: "Where your settings and sessions are saved. Color schemes and profiles \
                can also be edited in prefs.json.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Colors",
        blurb: "The window's own colors. Terminal colors are on the Terminal page.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Layout",
        blurb: "Which parts of the window are shown.",
    },
    SettingsGroup {
        page: SettingsPage::Appearance,
        title: "Your window schemes",
        blurb: "Color schemes you made for the window. They join the built-in ones above.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Text and colors",
        blurb: "What terminal text looks like.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Behavior",
        blurb: "How terminals react to output, clicks and quitting.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Terminal profiles",
        blurb: "Presets for a saved session or a new local terminal.",
    },
    SettingsGroup {
        page: SettingsPage::Terminal,
        title: "Your terminal schemes",
        blurb: "Color schemes you made or imported. They join the built-in ones above.",
    },
    SettingsGroup {
        page: SettingsPage::Clipboard,
        title: "Copy and paste",
        blurb: "Which keys and mouse buttons copy and paste. The key combination you \
                don't pick still reaches the shell.",
    },
    SettingsGroup {
        page: SettingsPage::Clipboard,
        title: "Terminal applications",
        blurb: "What a program running in a terminal, here or on a server, may do with \
                your clipboard.",
    },
    SettingsGroup {
        page: SettingsPage::Logging,
        title: "Session history on disk",
        blurb: "Off by default, because terminal output can contain passwords and other \
                secrets.",
    },
    SettingsGroup {
        page: SettingsPage::Snippets,
        title: "Your snippets",
        blurb: "Commands you can send to any terminal from its Snippets menu.",
    },
];

/// One searchable setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingEntry {
    pub page: SettingsPage,
    /// The [`SettingsGroup::title`] this setting sits under.
    pub group: &'static str,
    /// The row's title. The page finds the entry by it, so a row and the
    /// search result leading to it can never say different things.
    pub label: &'static str,
    /// What the setting does, in one or two sentences: the line under the
    /// title on the page, and under the result in the search.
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
        group: "Window",
        label: "UI scale",
        blurb: "Zooms the whole window: menus, sidebar and terminal together.",
        keywords: &[
            "zoom",
            "dpi",
            "hidpi",
            "bigger",
            "smaller",
            "size",
            "text",
            "interface",
        ],
        shortcut: Some("Ctrl+Shift+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Window",
        label: "Use native Wayland",
        blurb: "Sharper text with fractional scaling, but files dragged in from a file \
                manager are not received. Takes effect the next time OpenXterm starts.",
        keywords: &[
            "wayland", "xwayland", "x11", "drag", "drop", "scaling", "blurry",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Starting and quitting",
        label: "Check for updates on launch",
        blurb: "Looks for a newer version in the background. Off by default, because it \
                uses the network every time you start.",
        keywords: &["update", "upgrade", "git", "fetch", "version", "network"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Starting and quitting",
        label: "Ask before quitting while connected",
        blurb: "Lists the sessions, tunnels and transfers that quitting would end, and \
                waits for your answer.",
        keywords: &["quit", "exit", "close", "confirm", "disconnect", "warn"],
        shortcut: Some("Ctrl+Shift+Q"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Show on connect",
        blurb: "Opens the pane when a session that can speak SFTP connects.",
        keywords: &["sftp", "files", "browser", "sidebar", "workstation"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Follow the terminal automatically",
        blurb: "Moves the pane whenever the shell changes folder.",
        keywords: &["sftp", "cwd", "directory", "osc7", "track", "follow"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Open folders with a single click",
        blurb: "When off, one click selects a folder and a double click opens it.",
        keywords: &[
            "sftp", "files", "click", "double", "navigate", "folder", "open",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Remote files pane",
        label: "Transfers at once per session",
        blurb: "Uploads and downloads beyond this number wait in the queue.",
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
        blurb: "Ignores drags on the sidebar edge and between split panes.",
        keywords: &["freeze", "splitter", "divider", "drag", "layout", "sidebar"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Resize locks",
        label: "Lock UI scale",
        blurb: "Ignores the whole-window zoom gesture. The slider still works.",
        keywords: &["freeze", "zoom", "wheel", "scroll"],
        shortcut: Some("Ctrl+Shift+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Resize locks",
        label: "Lock terminal font zoom",
        blurb: "Ignores the font size gesture. The keyboard shortcuts still work.",
        keywords: &["freeze", "font", "zoom", "wheel", "scroll"],
        shortcut: Some("Ctrl+wheel"),
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Configuration files",
        label: "Preferences file",
        blurb: "Your settings, color schemes and profiles, in prefs.json.",
        keywords: &[
            "prefs.json",
            "config",
            "path",
            "folder",
            "directory",
            "where",
            "location",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::General,
        group: "Configuration files",
        label: "Saved sessions file",
        blurb: "The connections you have saved.",
        keywords: &[
            "sessions",
            "config",
            "path",
            "folder",
            "directory",
            "where",
            "location",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Colors",
        label: "Window color scheme",
        blurb: "The colors of menus, panels and buttons.",
        keywords: &[
            "theme",
            "ui",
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
        group: "Colors",
        label: "Accent color",
        blurb: "The highlight used for selections, links and pressed buttons.",
        keywords: &["accent", "highlight", "selection", "link", "colour", "tint"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Colors",
        label: "Legacy look",
        blurb: "Draws the window the way it was up to version 0.6.",
        keywords: &[
            "legacy", "classic", "old", "previous", "modern", "new", "look", "style", "theme",
            "skin", "design",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Colors",
        label: "Gradients and highlights",
        blurb: "Soft shading on panels and buttons, in the Legacy look.",
        keywords: &[
            "gradient", "gloss", "flat", "shading", "shiny", "buttons", "surfaces", "legacy",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Layout",
        label: "Show the contextual sidebar",
        blurb: "The panel with your saved sessions, remote files and session details.",
        keywords: &["sidebar", "panel", "hide", "show", "collapse"],
        shortcut: Some("Ctrl+Shift+B"),
    },
    SettingEntry {
        page: SettingsPage::Appearance,
        group: "Your window schemes",
        label: "Custom window schemes",
        blurb: "Build one color by color, or start from a terminal color scheme.",
        keywords: &[
            "custom", "chrome", "editor", "swatch", "build", "derive", "match", "contrast",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Text and colors",
        label: "Terminal color scheme",
        blurb: "The text, background and sixteen ANSI colors that terminals use.",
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
        blurb: "The monospace fonts installed on this computer.",
        keywords: &["font", "typeface", "family", "monospace", "ligatures"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Text and colors",
        label: "Font size",
        blurb: "Text size in points, from 8 to 32.",
        keywords: &["font", "size", "points", "zoom", "bigger", "smaller"],
        shortcut: Some("Ctrl+= / Ctrl+- / Ctrl+wheel"),
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Persistent local shells",
        blurb: "Keeps new local shells running after you quit, and brings them back next \
                time. Their recent output and folders are saved on this computer, \
                encrypted with a key in the desktop's keyring.",
        keywords: &[
            "persist",
            "restore",
            "resume",
            "recover",
            "keep",
            "background",
            "daemon",
            "folder",
            "directory",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Scrollback",
        blurb: "How many lines each terminal keeps above the screen.",
        keywords: &["scrollback", "buffer", "lines", "history", "scroll"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Bell",
        blurb: "What happens when a program rings the terminal bell.",
        keywords: &[
            "bell", "beep", "flash", "visual", "border", "alert", "sound",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Reduce motion",
        blurb: "Shows the bell as a still border, keeps blinking text lit and skips \
                animations.",
        keywords: &[
            "motion",
            "animation",
            "blink",
            "flash",
            "accessibility",
            "still",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Output highlighting",
        blurb: "Colors web links, IP addresses and errors in output that has no color of \
                its own.",
        keywords: &["highlight", "url", "ip", "error", "warning", "colorize"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Behavior",
        label: "Ask before opening links",
        blurb: "Shows the address first when you open a link from a terminal.",
        keywords: &[
            "link", "links", "url", "browser", "follow", "warn", "confirm",
        ],
        shortcut: Some("Ctrl+click"),
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Terminal profiles",
        label: "Saved profiles",
        blurb: "A shell, colors, font and folder under one name. Anything left empty \
                uses your normal settings.",
        keywords: &["profile", "preset", "shell", "bash", "zsh", "per-session"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Your terminal schemes",
        label: "Custom terminal schemes",
        blurb: "Build one from its text, background and sixteen ANSI colors.",
        keywords: &[
            "custom", "editor", "swatch", "build", "ansi", "palette", "contrast",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Terminal,
        group: "Your terminal schemes",
        label: "Import or export a color scheme",
        blurb: "Paste one in from terminal.sexy, Windows Terminal or Xresources, or copy \
                one out to share.",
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
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Copy on select",
        blurb: "Copies text as soon as you finish selecting it. When off, use the copy \
                shortcut.",
        keywords: &[
            "select",
            "selection",
            "copy",
            "mouse",
            "drag",
            "primary",
            "automatic",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Paste safety",
        blurb: "Shows a paste first when it would run several lines or has hidden characters.",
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
        label: "Copy shortcut",
        blurb: "The other one sends the interrupt to the running program.",
        keywords: &[
            "chord",
            "ctrl+c",
            "ctrl+shift+c",
            "keyboard",
            "interrupt",
            "sigint",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Paste shortcut",
        blurb: "The other one is sent to the running program.",
        keywords: &["chord", "ctrl+v", "ctrl+shift+v", "keyboard"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Clipboard,
        group: "Copy and paste",
        label: "Mouse paste",
        blurb: "Which mouse button pastes. With right-click, the terminal menu moves to \
                Shift+right-click.",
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
        blurb: "Lets a program such as tmux or vim copy to your clipboard (OSC 52).",
        keywords: &[
            "osc52", "osc 52", "remote", "tmux", "vim", "security", "allow",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Save history",
        blurb: "Writes each remote host's output to its own log file. Reconnecting adds \
                to the same file.",
        keywords: &["log", "logging", "record", "transcript", "audit", "disk"],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Storage folder",
        blurb: "Where the logs go, and where Save terminal text puts its files.",
        keywords: &[
            "folder",
            "path",
            "directory",
            "where",
            "output",
            "location",
            "transcript",
        ],
        shortcut: None,
    },
    SettingEntry {
        page: SettingsPage::Logging,
        group: "Session history on disk",
        label: "Retention",
        blurb: "How much of each log is kept: a number of lines, a size, or everything.",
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
        group: "Your snippets",
        label: "Saved snippets",
        blurb: "Auto-run ones run at once. The others wait at the prompt so you can edit \
                them. While Broadcast is on, a snippet goes to every open pane.",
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

/// The setting called `label` on `page`, which is what a settings row draws
/// its title, its sentence and its shortcut from.
pub fn entry(page: SettingsPage, label: &str) -> Option<&'static SettingEntry> {
    entries_for(page).find(|entry| entry.label == label)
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
/// the page list's own order and then the label, so the list never reorders itself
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
/// The results take the page's place, so the limit is what a person reads
/// before it is quicker to type another word.
pub const MAX_VISIBLE_RESULTS: usize = 10;

/// `"Appearance \u{203a} Sidebar"` - where a result lives, as one string.
pub fn location(entry: &SettingEntry) -> String {
    format!("{} \u{203a} {}", entry.page.label(), entry.group)
}
