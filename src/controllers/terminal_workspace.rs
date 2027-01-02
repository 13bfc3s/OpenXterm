use crate::controllers::split_layout::SplitOrientation;
use crate::controllers::workspace_migration::{restore_plan, RestorePlan};
use crate::workspace_state::{
    TabOrigin, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTab, WorkspaceTabLayout,
    WorkspaceTerminal,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkstationShortcut {
    OpenLocalTerminal,
    CloseActiveTerminal,
    SplitActiveTerminalPane,
    SplitActiveTerminalPaneDown,
    NextTerminalPane,
    PreviousTerminalPane,
    FocusTerminalSearch,
    IncreaseTerminalFontSize,
    DecreaseTerminalFontSize,
    ResetTerminalFontSize,
    NextTerminalTab,
    PreviousTerminalTab,
    MoveTerminalTabLeft,
    MoveTerminalTabRight,
    ToggleFullscreen,
    ToggleSidebar,
    /// Ctrl+Shift+O: show Remote files and give its listing the keyboard.
    FocusRemoteFiles,
    /// Ctrl+Comma: open Settings, with the keyboard in its search field.
    OpenSettings,
    ToggleMaximizedPane,
    /// Ctrl+Shift+Q: close the window, through the same confirmation as the
    /// window's close button ([`crate::controllers::quit_guard`]).
    Quit,
    /// Alt+1 to Alt+9: jump to a tab by number. See [`tab_for_number`].
    SelectTerminalTab(u8),
    /// Ctrl+Shift+M, or F10 when no terminal has the keys: open the menu
    /// bar's first menu with the keyboard in it. See [`f10_opens_menu_bar`].
    OpenMenuBar,
}

/// Whether F10 opens the menu bar. Not while a terminal has the keyboard:
/// F10 is a key full-screen programs answer to (it quits mc and htop), and
/// taking it from them would break them. Ctrl+Shift+M opens the menus from
/// anywhere. Before #150's follow-up the menus had no keyboard route at all.
pub fn f10_opens_menu_bar(terminal_has_keys: bool) -> bool {
    !terminal_has_keys
}

/// The tab index Alt+`number` selects among `count` tabs: 1 to 8 by position,
/// and 9 always the last tab — the GNOME Terminal, Konsole and browser rule,
/// which keeps Alt+9 useful past nine tabs. `None` when there is no such tab.
pub fn tab_for_number(number: u8, count: usize) -> Option<usize> {
    match number {
        9 => count.checked_sub(1),
        1..=8 => {
            let index = usize::from(number) - 1;
            (index < count).then_some(index)
        }
        _ => None,
    }
}

/// The persisted spelling of a split orientation.
///
/// Stated here, in both directions, because the same match was written out at
/// three call sites — the workspace snapshot, the restore path, and the
/// remembered orientation in prefs. Three hand-written copies of a mapping is
/// how a third variant gets added to two of them, which is exactly what this
/// change had to do.
pub const fn split_direction_to_workspace(
    orientation: SplitOrientation,
) -> WorkspaceSplitOrientation {
    match orientation {
        SplitOrientation::Columns => WorkspaceSplitOrientation::Columns,
        SplitOrientation::Rows => WorkspaceSplitOrientation::Rows,
        SplitOrientation::Grid => WorkspaceSplitOrientation::Grid,
    }
}

/// The runtime spelling of a persisted split orientation.
pub const fn split_direction_from_workspace(
    orientation: WorkspaceSplitOrientation,
) -> SplitOrientation {
    match orientation {
        WorkspaceSplitOrientation::Columns => SplitOrientation::Columns,
        WorkspaceSplitOrientation::Rows => SplitOrientation::Rows,
        WorkspaceSplitOrientation::Grid => SplitOrientation::Grid,
    }
}

/// A persistent shell that is running, whether or not a window shows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RunningShell {
    pub id: u64,
    /// Another window shows it.
    pub in_use: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerminalWorkspaceController {
    saved: WorkspaceState,
}

impl TerminalWorkspaceController {
    pub const fn new(saved: WorkspaceState) -> Self {
        Self { saved }
    }

    /// Take the saved workspace as the one shape the restore path reads,
    /// leaving nothing behind: a restore is offered once.
    pub fn take_restore_plan(&mut self) -> RestorePlan {
        restore_plan(&std::mem::take(&mut self.saved))
    }

    /// Fit the saved layout to the shells that are running as this window
    /// starts.
    ///
    /// Those another window shows are taken out: it saved this layout, and
    /// showing them here would take them from it. Those no tab names are added
    /// as tabs, because nothing else would ever show or end them. They are left
    /// behind when new tabs are opened in the place of the saved ones, and when
    /// two windows save their layouts over each other.
    ///
    /// Returns whether another window has any of the saved ones.
    pub fn fit_to_running(&mut self, running: &[RunningShell]) -> bool {
        let saved = &mut self.saved;
        let in_use = |terminal: &WorkspaceTerminal| {
            running
                .iter()
                .any(|shell| shell.in_use && terminal.recovery_id == Some(shell.id))
        };
        let taken: Vec<u64> = saved
            .terminals
            .iter()
            .filter(|terminal| in_use(terminal))
            .map(|terminal| terminal.id)
            .collect();
        if !taken.is_empty() {
            saved.terminals.retain(|terminal| !in_use(terminal));
            saved.views.retain_mut(|view| match view {
                WorkspaceTab::Terminal { terminal } => !taken.contains(terminal),
                WorkspaceTab::Split { panes, .. } => {
                    for pane in panes.iter_mut() {
                        pane.terminal = pane.terminal.filter(|id| !taken.contains(id));
                    }
                    panes.iter().any(|pane| pane.terminal.is_some())
                }
            });
            // The copies for older versions, which name no shells.
            saved.tabs.clear();
            saved.layouts.clear();
        }
        // A file from before persistent shells. Adding to it in the newer
        // format would hide the tabs it has.
        if !saved.views.is_empty() || saved.is_empty() {
            let mut next = saved.terminals.iter().map(|t| t.id + 1).max().unwrap_or(0);
            for shell in running.iter().filter(|shell| !shell.in_use) {
                if saved
                    .terminals
                    .iter()
                    .any(|terminal| terminal.recovery_id == Some(shell.id))
                {
                    continue;
                }
                saved.terminals.push(WorkspaceTerminal {
                    recovery_id: Some(shell.id),
                    id: next,
                    origin: TabOrigin::Local { profile: None },
                });
                saved.views.push(WorkspaceTab::Terminal { terminal: next });
                next += 1;
            }
        }
        !taken.is_empty()
    }

    /// Whether a persistent shell of the saved layout is not running, so that it
    /// has to be recovered from what was saved of it.
    pub fn has_ended_shell(&self, running: &[RunningShell]) -> bool {
        self.saved
            .terminals
            .iter()
            .filter_map(|terminal| terminal.recovery_id)
            .any(|id| !running.iter().any(|shell| shell.id == id))
    }

    /// Starting a remote connection always requires an explicit action.
    pub fn only_persistent_locals(&self) -> bool {
        !self.saved.views.is_empty()
            && !self.saved.terminals.is_empty()
            && self
                .saved
                .terminals
                .iter()
                .all(|t| t.recovery_id.is_some() && matches!(t.origin, TabOrigin::Local { .. }))
    }

    pub fn has_restore_offer(&self) -> bool {
        !self.saved.is_empty()
    }

    pub fn restore_count(&self) -> usize {
        restore_plan(&self.saved).tab_count()
    }
}

pub fn workspace_tab_layout(
    pane_origins: &[Option<TabOrigin>],
    active_pane: usize,
    orientation: SplitOrientation,
) -> Option<WorkspaceTabLayout> {
    let panes = pane_origins.iter().cloned().collect::<Option<Vec<_>>>()?;
    if panes.is_empty() {
        return None;
    }
    let split_direction = split_direction_to_workspace(orientation);
    Some(WorkspaceTabLayout {
        panes,
        active_pane: active_pane.min(pane_origins.len() - 1),
        split_direction,
    })
}

pub fn session_pane_indices(pane_origins: &[Option<TabOrigin>]) -> Vec<(usize, &str)> {
    pane_origins
        .iter()
        .enumerate()
        .filter_map(|(index, origin)| match origin.as_ref() {
            Some(TabOrigin::Session { name }) => Some((index, name.as_str())),
            _ => None,
        })
        .collect()
}

pub fn split_direction_for_shortcut(shortcut: WorkstationShortcut) -> Option<SplitOrientation> {
    match shortcut {
        WorkstationShortcut::SplitActiveTerminalPane => Some(SplitOrientation::Columns),
        WorkstationShortcut::SplitActiveTerminalPaneDown => Some(SplitOrientation::Rows),
        _ => None,
    }
}
