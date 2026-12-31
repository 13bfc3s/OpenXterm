//! Tab strip, tab kinds, indicators and toolbar.

use super::*;

/// Remove every Ctrl+Tab and Ctrl+Shift+Tab key event from `events` and
/// return the tab switch the last press asks for. Releases go too, so egui's
/// focus navigation never sees either half of the chord.
pub fn take_tab_cycle_chord(events: &mut Vec<eframe::egui::Event>) -> Option<WorkstationShortcut> {
    use eframe::egui::{Event, Key};

    let mut cycle = None;
    events.retain(|event| match event {
        Event::Key {
            key: Key::Tab,
            pressed,
            modifiers,
            ..
        } if modifiers.ctrl && !modifiers.alt => {
            if *pressed {
                cycle = Some(if modifiers.shift {
                    WorkstationShortcut::PreviousTerminalTab
                } else {
                    WorkstationShortcut::NextTerminalTab
                });
            }
            false
        }
        _ => true,
    });
    cycle
}

/// The digit 1-9 a key stands for, for Alt+number tab selection.
pub(super) fn tab_number_key(key: eframe::egui::Key) -> Option<u8> {
    use eframe::egui::Key;
    match key {
        Key::Num1 => Some(1),
        Key::Num2 => Some(2),
        Key::Num3 => Some(3),
        Key::Num4 => Some(4),
        Key::Num5 => Some(5),
        Key::Num6 => Some(6),
        Key::Num7 => Some(7),
        Key::Num8 => Some(8),
        Key::Num9 => Some(9),
        _ => None,
    }
}

/// Tab-strip label: the title plus a pane count when split.
pub fn tab_label_text(title: &str, pane_count: usize) -> String {
    if pane_count > 1 {
        format!("{title} ({pane_count})")
    } else {
        title.to_string()
    }
}

/// A terminal tab's title as the strip shows it: numbered from 1. Two shells on the same host otherwise carry identical
/// titles, and the number is also the one Alt+1-9 jumps to.
pub fn numbered_tab_title(index: usize, title: &str) -> String {
    format!("{}. {title}", index + 1)
}

/// Drag-and-drop payload identifying the tab being reordered in the
/// tab strip.
pub(super) struct TabDragPayload(pub(super) usize);

/// Minimum top-panel height needed by the wrapped toolbar. Narrow/scaled
/// windows use two compact rows; regular windows retain the one-row toolbar.
pub const fn responsive_toolbar_min_height(available_width: f32) -> f32 {
    // The icons-only row (no title) measured 570 points wide at 150%, so a
    // second row is reserved only below that; at 700 the reserve left an
    // empty band under a toolbar that fitted on one row.
    if available_width < 580.0 {
        52.0
    } else {
        22.0
    }
}

/// How much text the toolbar can afford at its current width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToolbarLabels {
    /// Every button shows its icon and its name.
    Full,
    /// The ribbon keeps its names; the secondary actions — Split, Copy
    /// screen, Options, Snippets, Fullscreen — show only their icons.
    CompactSecondary,
    /// Every button is an icon. Names stay in the hover text.
    IconsOnly,
}

impl ToolbarLabels {
    pub const fn ribbon_labels(self) -> bool {
        !matches!(self, Self::IconsOnly)
    }

    pub const fn secondary_labels(self) -> bool {
        matches!(self, Self::Full)
    }
}

/// Width, in points, a fully labelled toolbar row needs at the default font.
/// Measured: at 1100 points everything but Fullscreen fit, and Fullscreen
/// wrapped onto a row of its own, taking a terminal line with it.
pub(super) const TOOLBAR_FULL_WIDTH: f32 = 1200.0;

/// Width the row needs with the secondary actions reduced to icons.
pub(super) const TOOLBAR_COMPACT_WIDTH: f32 = 950.0;

/// Extra width a split tab's controls take on the row: layout, +, - and the
/// Broadcast checkbox. Measured at 150% on a 1920-pixel screen (1280 points):
/// without it Fullscreen wrapped onto a row of its own on a split tab.
pub(super) const TOOLBAR_SPLIT_WIDTH: f32 = 220.0;

/// And with Broadcast on: its warning, Targets and Paste.
pub(super) const TOOLBAR_BROADCAST_WIDTH: f32 = 200.0;

/// The width the active tab adds to the toolbar row.
pub fn toolbar_extra_width(split: bool, broadcast: bool) -> f32 {
    match (split, broadcast) {
        (false, _) => 0.0,
        (true, false) => TOOLBAR_SPLIT_WIDTH,
        (true, true) => TOOLBAR_SPLIT_WIDTH + TOOLBAR_BROADCAST_WIDTH,
    }
}

/// Which labels the toolbar shows at `available_width` points, when the
/// active tab adds `extra_width` of its own controls. Points already include
/// the UI scale, so the thresholds hold at every scale.
pub fn toolbar_labels(available_width: f32, extra_width: f32) -> ToolbarLabels {
    let available_width = available_width - extra_width;
    if available_width >= TOOLBAR_FULL_WIDTH {
        ToolbarLabels::Full
    } else if available_width >= TOOLBAR_COMPACT_WIDTH {
        ToolbarLabels::CompactSecondary
    } else {
        ToolbarLabels::IconsOnly
    }
}

/// A toolbar button's text: the icon, and the name when there is room.
pub fn toolbar_button_text(icon: &str, label: &str, show_label: bool) -> String {
    if show_label {
        format!("{icon} {label}")
    } else {
        icon.to_string()
    }
}

/// Render the workstation toolbar with wrapping so every action remains
/// reachable at supported narrow widths and UI scales.
pub fn responsive_toolbar<R>(
    ui: &mut eframe::egui::Ui,
    add_contents: impl FnOnce(&mut eframe::egui::Ui) -> R,
) -> eframe::egui::InnerResponse<R> {
    ui.horizontal_wrapped(add_contents)
}

/// Connection/activity state shown by a tab's status dot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TabIndicator {
    /// Every pane's process is running and nothing is unseen.
    Running,
    /// A background tab's panes produced output since it was last viewed
    /// (tmux monitor-activity style).
    Activity,
    /// At least one pane's process has exited.
    Exited,
}

/// Classify a tab for its status dot. An exited pane always wins, and
/// activity only shows on background tabs — the active tab is already
/// being watched.
pub fn tab_indicator(any_exited: bool, unseen_output: bool, is_active: bool) -> TabIndicator {
    if any_exited {
        TabIndicator::Exited
    } else if unseen_output && !is_active {
        TabIndicator::Activity
    } else {
        TabIndicator::Running
    }
}

/// Status-dot color: green running, amber activity, red exited.
pub fn tab_indicator_color(indicator: TabIndicator) -> eframe::egui::Color32 {
    match indicator {
        TabIndicator::Running => eframe::egui::Color32::from_rgb(110, 190, 110),
        TabIndicator::Activity => eframe::egui::Color32::from_rgb(230, 160, 60),
        TabIndicator::Exited => eframe::egui::Color32::from_rgb(220, 90, 90),
    }
}

/// The indicator's shape and word, besides its color; see
/// [`crate::controllers::status_cues`].
pub fn tab_indicator_cue(indicator: TabIndicator) -> crate::controllers::status_cues::Cue {
    use crate::controllers::status_cues::{tab_cue, TabStatus};
    tab_cue(match indicator {
        TabIndicator::Running => TabStatus::Running,
        TabIndicator::Activity => TabStatus::Activity,
        TabIndicator::Exited => TabStatus::Exited,
    })
}

/// Short state description for the tab's hover text.
pub fn tab_indicator_label(indicator: TabIndicator) -> &'static str {
    tab_indicator_cue(indicator).text
}

/// Give `response` the name a screen reader announces, for a widget that
/// shows only an icon: otherwise it reads the icon's private-use codepoint,
/// which is nothing. The tooltip is for sighted users; this is for the rest.
pub fn accessible_name(response: &eframe::egui::Response, name: &str) {
    response.widget_info(|| {
        eframe::egui::WidgetInfo::labeled(
            eframe::egui::WidgetType::Button,
            response.enabled(),
            name,
        )
    });
}

/// What a tab's active pane actually is, which decides its icon and the name
/// a screen reader reads.
///
/// One variant per [`SessionKind`] that can own a tab, plus `Terminal` for a
/// pane nobody attributed. VNC and RDP are deliberately absent: `session_launch`
/// answers them with [`SessionLaunch::External`], handing off to an installed
/// viewer, so neither ever gets a pane here. Adding them would be a variant
/// nothing could ever construct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TabKind {
    Local,
    Ssh,
    Sftp,
    Telnet,
    Rsh,
    RawSocket,
    Serial,
    Terminal,
}

/// The tab identity a saved session of this kind produces.
///
/// VNC and RDP have no tab to be, so they answer `None` rather than being
/// forced into a variant — see [`TabKind`].
pub const fn tab_kind_for_session(kind: SessionKind) -> Option<TabKind> {
    match kind {
        SessionKind::Ssh => Some(TabKind::Ssh),
        SessionKind::Sftp => Some(TabKind::Sftp),
        SessionKind::Telnet => Some(TabKind::Telnet),
        SessionKind::Rsh => Some(TabKind::Rsh),
        SessionKind::RawSocket => Some(TabKind::RawSocket),
        SessionKind::Serial => Some(TabKind::Serial),
        SessionKind::Local => Some(TabKind::Local),
        SessionKind::Vnc | SessionKind::Rdp => None,
    }
}

/// The saved-session kind a tab identity corresponds to, so that a tab and
/// that session's sidebar row are drawn with the same glyph rather than with
/// two mappings that can drift apart.
///
/// An unattributed `Terminal` reads as a local shell, which is what it is.
pub const fn tab_kind_session_kind(kind: TabKind) -> SessionKind {
    match kind {
        TabKind::Local | TabKind::Terminal => SessionKind::Local,
        TabKind::Ssh => SessionKind::Ssh,
        TabKind::Sftp => SessionKind::Sftp,
        TabKind::Telnet => SessionKind::Telnet,
        TabKind::Rsh => SessionKind::Rsh,
        TabKind::RawSocket => SessionKind::RawSocket,
        TabKind::Serial => SessionKind::Serial,
    }
}

/// A pane's identity from where it came from.
///
/// `session_kind` is the saved profile's kind, looked up by the caller, and is
/// what makes a telnet or serial tab show its own icon instead of borrowing
/// SSH's. `None` — an unknown or since-deleted session, or a kind with no tab
/// of its own — falls back to SSH, which is what every saved session was
/// before typed sessions existed.
pub fn tab_kind_from_origin(
    origin: Option<&crate::workspace_state::TabOrigin>,
    session_kind: Option<SessionKind>,
) -> TabKind {
    use crate::workspace_state::TabOrigin;
    match origin {
        Some(TabOrigin::Local { .. }) => TabKind::Local,
        Some(TabOrigin::Session { .. }) => session_kind
            .and_then(tab_kind_for_session)
            .unwrap_or(TabKind::Ssh),
        Some(TabOrigin::Sftp { .. }) => TabKind::Sftp,
        None => TabKind::Terminal,
    }
}

/// Human name of a tab's runtime protocol for hover and accessibility text.
pub const fn tab_kind_label(kind: TabKind) -> &'static str {
    match kind {
        TabKind::Local => "local shell",
        TabKind::Ssh => "SSH session",
        TabKind::Sftp => "SFTP terminal",
        TabKind::Telnet => "Telnet session",
        TabKind::Rsh => "rlogin session",
        TabKind::RawSocket => "raw socket",
        TabKind::Serial => "serial console",
        TabKind::Terminal => "terminal",
    }
}

/// The color a tab's type glyph is drawn in. Distinct per protocol so the
/// strip is scannable at a glance without reading any of the names.
pub const fn tab_kind_color(kind: TabKind) -> eframe::egui::Color32 {
    use eframe::egui::Color32;
    match kind {
        TabKind::Local | TabKind::Terminal => Color32::from_rgb(150, 150, 150),
        TabKind::Ssh => Color32::from_rgb(110, 170, 230),
        TabKind::Sftp => Color32::from_rgb(230, 160, 60),
        TabKind::Telnet => Color32::from_rgb(110, 200, 190),
        TabKind::Rsh => Color32::from_rgb(170, 140, 220),
        TabKind::RawSocket => Color32::from_rgb(140, 160, 180),
        TabKind::Serial => Color32::from_rgb(150, 200, 120),
    }
}

/// The type glyph shown between a tab's status dot and its name.
///
/// This was a text tag (`ssh`, `sftp`, `$`) and is now the same icon the
/// session's sidebar row and the type chooser use, taken from
/// [`session_kind_icon`] rather than from a second table — so SSH is a
/// terminal, SFTP is a folder, and a serial console is a USB plug, in every
/// place the app names them.
pub fn tab_kind_badge(kind: TabKind) -> (&'static str, eframe::egui::Color32) {
    (
        session_kind_icon(tab_kind_session_kind(kind)),
        tab_kind_color(kind),
    )
}

pub fn tab_accessibility_label(kind: TabKind, indicator: TabIndicator, title: &str) -> String {
    format!(
        "{} · {} · {title}",
        tab_kind_label(kind),
        tab_indicator_label(indicator)
    )
}

/// Screen-reader text for the SFTP browser tab.
///
/// Deliberately not [`tab_accessibility_label`] with [`TabKind::Sftp`]: that
/// reads "SFTP terminal", which is the shell pane you get from running `sftp`
/// in a terminal, not the two-pane file browser this tab shows.
pub fn sftp_tab_accessibility_label(indicator: TabIndicator, title: &str) -> String {
    format!(
        "SFTP browser · {} · {title}",
        tab_indicator_label(indicator)
    )
}

/// What the SFTP tab is called: the bound session's name, its host when the
/// profile has no name to show, and a neutral label when nothing is bound.
///
/// The unbound case is real rather than defensive — the ribbon's SFTP button
/// and the "SFTP Browser" section both open the workspace with no session, and
/// the local pane is usable on its own — so the tab has to have something
/// truthful to say when there is no connection to name.
pub fn sftp_tab_title(session: Option<&str>, host: Option<&str>) -> String {
    let named = |value: Option<&str>| {
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    named(session)
        .or_else(|| named(host))
        .unwrap_or_else(|| "Files".to_string())
}

/// The SFTP tab's status dot. A failed listing is the red that a dead pane
/// gets, one still in flight is the amber that unseen output gets, and a
/// browser that is idle or purely local is green: there is nothing wrong with
/// it.
pub const fn sftp_tab_indicator(loading: bool, failed: bool) -> TabIndicator {
    if failed {
        TabIndicator::Exited
    } else if loading {
        TabIndicator::Activity
    } else {
        TabIndicator::Running
    }
}

/// A sidebar session row: (name, favorite, the session's own accent color).
#[derive(Clone, Debug)]
pub(super) struct SidebarSessionRow {
    pub(super) name: String,
    pub(super) favorite: bool,
    /// The session's own color, before its group's.
    pub(super) color: Option<[u8; 3]>,
    pub(super) kind: SessionKind,
}

/// A sidebar group: (folder name, its session rows).
pub(super) type SidebarGroup = (String, Vec<SidebarSessionRow>);

/// Payload carried while dragging a saved-session row in the sidebar.
#[derive(Clone)]
pub(super) struct SessionDragPayload(pub(super) String);

/// Where a drag is hovering over a target session row: reorder before/after
/// it, or drop onto it to group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropZone {
    Before,
    Onto,
    After,
}

/// Classify a pointer position within a target row's vertical extent: the
/// top and bottom quarters reorder before/after, the middle half groups.
pub fn drop_zone(pointer_y: f32, top: f32, height: f32) -> DropZone {
    let rel = (pointer_y - top) / height.max(1.0);
    if rel < 0.25 {
        DropZone::Before
    } else if rel > 0.75 {
        DropZone::After
    } else {
        DropZone::Onto
    }
}

/// A unique group name for a newly-created group ("New group", then
/// "New group 2", ...), avoiding collisions with `existing`.
pub fn new_group_name(existing: &[String]) -> String {
    let base = "New group";
    if !existing.iter().any(|name| name == base) {
        return base.to_string();
    }
    let mut n = 2;
    loop {
        let candidate = format!("{base} {n}");
        if !existing.iter().any(|name| name == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Whether a session may be dropped onto/into a target group, honoring its
/// locks: reordering within the group needs `reorder` unlocked, while moving
/// in from another group needs `additions` unlocked.
pub fn drop_allowed(target_locks: crate::ui_prefs::GroupLocks, same_group: bool) -> bool {
    if same_group {
        !target_locks.reorder
    } else {
        !target_locks.additions
    }
}

/// An action chosen from a session group's header context menu, applied after
/// the sidebar render loop so it does not borrow the iterated group data.
pub(super) enum GroupAction {
    /// Open a terminal for every session in the named group.
    ConnectAll(String),
    /// Move every session out of the named group (and drop its settings).
    Ungroup(String),
    /// Open the Edit-group popover for the named group.
    Edit(String),
}

/// Draft state for the Edit-group popover.
pub(super) struct GroupEdit {
    /// The group's current name (used to look up sessions/prefs on commit).
    pub(super) original: String,
    /// Editable name.
    pub(super) name: String,
    /// Editable accent color (`None` = no color).
    pub(super) color: Option<[u8; 3]>,
    /// Editable lock settings.
    pub(super) locks: crate::ui_prefs::GroupLocks,
}

/// The status-bar label and value for a host metric. Values come from the
/// latest polled [`HostStats`] when available; a metric with no data yet
/// shows a placeholder. The host metric falls back to the connection
/// endpoint, which is always known locally.
pub fn host_stat_display(
    metric: crate::ui_prefs::HostStatMetric,
    endpoint: &str,
    stats: Option<&crate::host_stats::HostStats>,
) -> (&'static str, String) {
    use crate::ui_prefs::HostStatMetric::*;
    let field = |value: Option<&str>| {
        value
            .map(str::to_string)
            .unwrap_or_else(|| "\u{2014}".into())
    };
    match metric {
        Host => (
            "host",
            stats
                .and_then(|stats| stats.host.as_deref())
                .map_or_else(|| endpoint.to_string(), str::to_string),
        ),
        Cpu => ("cpu", field(stats.and_then(|stats| stats.cpu.as_deref()))),
        Ram => ("ram", field(stats.and_then(|stats| stats.ram.as_deref()))),
        NetworkUp => (
            "net up",
            field(stats.and_then(|stats| stats.net_up.as_deref())),
        ),
        NetworkDown => (
            "net down",
            field(stats.and_then(|stats| stats.net_down.as_deref())),
        ),
        NetworkClients => (
            "clients",
            field(stats.and_then(|stats| stats.clients.as_deref())),
        ),
        Processes => (
            "proc",
            field(stats.and_then(|stats| stats.processes.as_deref())),
        ),
        FileDescriptors => ("fds", field(stats.and_then(|stats| stats.fds.as_deref()))),
        Uptime => (
            "uptime",
            field(stats.and_then(|stats| stats.uptime.as_deref())),
        ),
        ConnectedUsers => (
            "users",
            field(stats.and_then(|stats| stats.users.as_deref())),
        ),
        Partitions => ("disk", field(stats.and_then(|stats| stats.disk.as_deref()))),
        NfsPartitions => ("nfs", field(stats.and_then(|stats| stats.nfs.as_deref()))),
    }
}

/// Black or white text, whichever reads better on `rgb` (Rec. 601 luma).
pub fn contrast_text_color(rgb: [u8; 3]) -> eframe::egui::Color32 {
    let [r, g, b] = rgb;
    let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if luma > 140.0 {
        eframe::egui::Color32::BLACK
    } else {
        eframe::egui::Color32::WHITE
    }
}

/// The accent color for a session's sidebar entry and terminal tab: its own
/// color when set, else its group's color (an empty folder never inherits).
pub fn effective_session_color(
    own: Option<[u8; 3]>,
    folder: Option<&str>,
    group_colors: &std::collections::BTreeMap<String, [u8; 3]>,
) -> Option<[u8; 3]> {
    own.or_else(|| {
        folder
            .filter(|folder| !folder.is_empty())
            .and_then(|folder| group_colors.get(folder).copied())
    })
}

/// The fill an active tab paints: its session's accent color when it has one,
/// and the theme's selection color otherwise.
///
/// The focused terminal pane borrows the same color for its border, so the tab
/// and the terminal beneath it read as one shape rather than as two pieces of
/// chrome that happen to meet. Stated once here because two call sites drawing
/// "the tab color" from separate matches is how they drift apart.
pub fn active_tab_fill(
    visuals: &eframe::egui::Visuals,
    color: Option<[u8; 3]>,
) -> eframe::egui::Color32 {
    match color {
        Some([r, g, b]) => translucent(eframe::egui::Color32::from_rgb(r, g, b), 0.82),
        None => visuals.selection.bg_fill,
    }
}

/// The fill an inactive tab paints: its session's color as a tint, or the idle
/// widget fill so the tab still reads as a tab rather than as floating text.
///
/// The companion to `active_tab_fill`, and used by the same two call sites.
pub fn inactive_tab_fill(
    visuals: &eframe::egui::Visuals,
    color: Option<[u8; 3]>,
) -> eframe::egui::Color32 {
    match color {
        Some([r, g, b]) => translucent(eframe::egui::Color32::from_rgb(r, g, b), 0.35),
        None => visuals.widgets.inactive.weak_bg_fill,
    }
}

/// Build the colored tab-strip label: status dot, then the protocol's icon,
/// then the connection name in the theme's text color.
///
/// The three sections are the order the strip reads in, and the badge stays
/// optional because Home is an icon with no status and no name.
pub fn tab_strip_label(
    style: &eframe::egui::Style,
    indicator: TabIndicator,
    badge: Option<(&'static str, eframe::egui::Color32)>,
    title: &str,
) -> eframe::egui::text::LayoutJob {
    use eframe::egui::{text::LayoutJob, TextFormat, TextStyle};

    let font_id = TextStyle::Button.resolve(style);
    let mut job = LayoutJob::default();
    // A shape per state as well as a color, so the state reads without
    // telling green from red.
    job.append(
        &format!("{} ", tab_indicator_cue(indicator).glyph),
        0.0,
        TextFormat {
            font_id: font_id.clone(),
            color: tab_indicator_color(indicator),
            ..Default::default()
        },
    );
    if let Some((tag, color)) = badge {
        job.append(
            &format!("{tag} "),
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color,
                ..Default::default()
            },
        );
    }
    job.append(
        title,
        0.0,
        TextFormat {
            font_id,
            color: style.visuals.text_color(),
            ..Default::default()
        },
    );
    job
}

/// What [`tab_strip_scroll_area`] laid out.
pub struct TabStripOutput<R> {
    pub inner: R,
    /// The tabs are wider than the strip, so some are scrolled out of view.
    pub overflowing: bool,
}

/// Lay the tab strip's contents out in a band exactly `width` points wide that
/// scrolls sideways when the tabs do not fit.
///
/// Clipping alone is not enough. A row still allocates every tab it is given,
/// egui grows the parent `Ui` to include them, and everything laid out after the
/// strip inherits that width — so with enough tabs open, the terminal under the
/// strip was sized for columns that were off the right edge of the window.
///
/// The mouse wheel scrolls the strip without Shift: a horizontal-only band has
/// no other use for it.
pub fn tab_strip_scroll_area<R>(
    ui: &mut eframe::egui::Ui,
    width: f32,
    add_contents: impl FnOnce(&mut eframe::egui::Ui) -> R,
) -> TabStripOutput<R> {
    use eframe::egui::{containers::scroll_area::ScrollBarVisibility, ScrollArea};

    ui.style_mut().always_scroll_the_only_direction = true;
    let output = ScrollArea::horizontal()
        .id_salt("terminal-tab-strip")
        .max_width(width)
        .auto_shrink([false, true])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| ui.horizontal(add_contents).inner);
    TabStripOutput {
        overflowing: output.content_size.x > output.inner_rect.width() + 0.5,
        inner: output.inner,
    }
}

/// Whether the strip should scroll its selected tab into view this frame:
/// true on the first frame and whenever `key` changes.
///
/// `key` must name everything that moves or resizes the selected tab — which
/// tab it is, how many there are, whether the overflow list is taking room,
/// and the selected tab's label. The label matters because a new tab is drawn
/// before its shell has reported a title; when the title arrives the tab grows,
/// and a reveal done only on opening leaves its end under the strip's edge.
///
/// Revealing only on change, rather than every frame, leaves the strip where
/// the user scrolled it while nothing about the selection is changing.
pub fn tab_strip_reveal_due(ui: &eframe::egui::Ui, key: impl std::hash::Hash) -> bool {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

    let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(key);
    let id = eframe::egui::Id::new("terminal-tab-strip-reveal");
    ui.data_mut(|data| {
        let changed = data.get_temp::<u64>(id) != Some(hash);
        data.insert_temp(id, hash);
        changed
    })
}

/// Build the pinned launcher UI without allocating from the parent's tab-row
/// cursor. `allocate_ui_at_rect` cannot be used here because it advances that
/// cursor past the launcher before tabs are laid out.
pub fn pinned_new_tab_launcher_ui(
    ui: &mut eframe::egui::Ui,
    rect: eframe::egui::Rect,
) -> eframe::egui::Ui {
    let mut child = ui.new_child(
        eframe::egui::UiBuilder::new()
            .id_salt("new-tab-launcher")
            .max_rect(rect)
            .layout(eframe::egui::Layout::left_to_right(
                eframe::egui::Align::Center,
            )),
    );
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child
}

/// Split saved-session names for the new-tab quick-launch menu into the
/// slice shown inline and whether more remain (surfaced as a "More in
/// Sessions…" entry that opens the full sessions view). Keeps the `+`
/// menu short when many sessions are saved.
pub fn quick_launch_menu_sessions(names: &[String], limit: usize) -> (&[String], bool) {
    if names.len() <= limit {
        (names, false)
    } else {
        (&names[..limit], true)
    }
}
