//! What the Remote files sidebar's toolbar offers for the current folder and
//! selection.
//!
//! Every action the rows' right-click menu has is also a button here, so
//! nothing depends on finding a right-click target in a listing that can fill
//! the pane. A button that cannot act now is greyed out rather than hidden,
//! so the toolbar keeps its shape as the selection changes.

/// A selected row: its name and whether it is a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selected<'a> {
    pub name: &'a str,
    pub directory: bool,
}

/// The facts the toolbar is decided from.
#[derive(Clone, Copy, Debug)]
pub struct ToolbarInput<'a> {
    /// The folder the browser shows.
    pub here: &'a str,
    pub selected: &'a [Selected<'a>],
    /// Whether `here` has a parent to go up to.
    pub has_parent: bool,
    /// False while the folder is still a placeholder for a home directory
    /// being looked up: creating or uploading into it would land elsewhere.
    pub ready: bool,
    /// Whether the session can open a shell (SSH, not an SFTP-only session).
    pub shell: bool,
    /// Whether something copied or cut on this session is waiting to paste.
    pub clipboard: bool,
}

/// Which buttons act, and where "Open terminal here" would open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toolbar {
    pub up: bool,
    pub upload: bool,
    pub new_folder: bool,
    pub download: bool,
    /// Copy and Cut.
    pub copy: bool,
    pub paste: bool,
    pub rename: bool,
    pub delete: bool,
    pub open_terminal: Option<String>,
}

pub fn toolbar(input: ToolbarInput<'_>) -> Toolbar {
    let any = !input.selected.is_empty();
    Toolbar {
        up: input.has_parent,
        upload: input.ready,
        new_folder: input.ready,
        download: any,
        copy: any,
        paste: input.clipboard && input.ready,
        rename: input.selected.len() == 1,
        delete: any,
        open_terminal: input
            .shell
            .then(|| terminal_directory(input.here, input.selected))
            .filter(|_| input.ready),
    }
}

/// Where "Open terminal here" opens: the one selected folder, or else the
/// folder being shown. A selected file, or several rows, mean the folder they
/// are in.
pub fn terminal_directory(here: &str, selected: &[Selected<'_>]) -> String {
    match selected {
        [one] if one.directory => join(here, one.name),
        _ => here.to_string(),
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// Where an Upload… answer goes: fixed when the picker opens, so files picked
/// for one host's folder are never sent to wherever the browser moved while
/// the dialog was up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadTarget {
    pub session: String,
    pub directory: String,
}

impl UploadTarget {
    /// Whether the browser is still on the session and folder the files
    /// were picked for.
    pub fn still_matches(&self, session: Option<&str>, directory: Option<&str>) -> bool {
        session == Some(self.session.as_str()) && directory == Some(self.directory.as_str())
    }
}

/// One button of the toolbar: its icon, the name a screen reader announces
/// (the tooltip starts with it too), and its key, if it has one. Every
/// button is drawn from [`ToolbarButton::ALL`], so the icon, the name and the
/// tooltip cannot drift apart from one another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarButton {
    Up,
    Home,
    Refresh,
    Upload,
    Download,
    Copy,
    Cut,
    Paste,
    NewFolder,
    Rename,
    Delete,
    Terminal,
}

impl ToolbarButton {
    /// In drawing order.
    pub const ALL: [ToolbarButton; 12] = [
        ToolbarButton::Up,
        ToolbarButton::Home,
        ToolbarButton::Refresh,
        ToolbarButton::Upload,
        ToolbarButton::Download,
        ToolbarButton::Copy,
        ToolbarButton::Cut,
        ToolbarButton::Paste,
        ToolbarButton::NewFolder,
        ToolbarButton::Rename,
        ToolbarButton::Delete,
        ToolbarButton::Terminal,
    ];

    pub const fn icon(self) -> &'static str {
        use egui_phosphor::regular as ph;
        match self {
            ToolbarButton::Up => ph::ARROW_BEND_LEFT_UP,
            ToolbarButton::Home => ph::HOUSE_LINE,
            ToolbarButton::Refresh => ph::ARROW_CLOCKWISE,
            ToolbarButton::Upload => ph::UPLOAD_SIMPLE,
            ToolbarButton::Download => ph::DOWNLOAD_SIMPLE,
            ToolbarButton::Copy => ph::COPY,
            ToolbarButton::Cut => ph::SCISSORS,
            ToolbarButton::Paste => ph::CLIPBOARD,
            ToolbarButton::NewFolder => ph::FOLDER_PLUS,
            ToolbarButton::Rename => ph::PENCIL_SIMPLE,
            ToolbarButton::Delete => ph::TRASH,
            ToolbarButton::Terminal => ph::TERMINAL_WINDOW,
        }
    }

    /// What the button is called, for a screen reader and the tooltip.
    pub const fn name(self) -> &'static str {
        match self {
            ToolbarButton::Up => "Up to the parent folder",
            ToolbarButton::Home => "Home folder",
            ToolbarButton::Refresh => "Refresh",
            ToolbarButton::Upload => "Upload files here…",
            ToolbarButton::Download => "Download the selection…",
            ToolbarButton::Copy => "Copy",
            ToolbarButton::Cut => "Cut",
            ToolbarButton::Paste => "Paste",
            ToolbarButton::NewFolder => "New folder…",
            ToolbarButton::Rename => "Rename",
            ToolbarButton::Delete => "Delete the selection…",
            ToolbarButton::Terminal => "Open terminal here",
        }
    }

    /// The key that does the same while the listing has focus.
    pub const fn key(self) -> Option<&'static str> {
        match self {
            ToolbarButton::Up => Some("Backspace"),
            ToolbarButton::Refresh => Some("F5"),
            ToolbarButton::Copy => Some("Ctrl+C"),
            ToolbarButton::Cut => Some("Ctrl+X"),
            ToolbarButton::Paste => Some("Ctrl+V"),
            ToolbarButton::Rename => Some("F2"),
            ToolbarButton::Delete => Some("Delete"),
            _ => None,
        }
    }

    /// Whether `toolbar` lets the button act now.
    pub fn enabled(self, toolbar: &Toolbar) -> bool {
        match self {
            ToolbarButton::Up => toolbar.up,
            ToolbarButton::Home | ToolbarButton::Refresh => true,
            ToolbarButton::Upload => toolbar.upload,
            ToolbarButton::Download => toolbar.download,
            ToolbarButton::Copy | ToolbarButton::Cut => toolbar.copy,
            ToolbarButton::Paste => toolbar.paste,
            ToolbarButton::NewFolder => toolbar.new_folder,
            ToolbarButton::Rename => toolbar.rename,
            ToolbarButton::Delete => toolbar.delete,
            ToolbarButton::Terminal => toolbar.open_terminal.is_some(),
        }
    }

    /// The tooltip: the name, then the key in brackets.
    pub fn tooltip(self) -> String {
        match self.key() {
            Some(key) => format!("{} ({key})", self.name()),
            None => self.name().to_string(),
        }
    }

    /// Whether the toolbar draws a separator before this button.
    pub const fn starts_group(self) -> bool {
        matches!(self, ToolbarButton::Upload | ToolbarButton::Terminal)
    }
}
