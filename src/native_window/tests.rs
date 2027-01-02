use super::*;
use crate::controllers::split_layout::MIN_GRID_CELLS;
use crate::controllers::terminal_store::duplicated_bindings;

/// A tab of one pane. A pane names a terminal rather than owning one, so
/// an id is all the pane-indexed vectors hold — no pty needed.
fn pane(ids: &mut TerminalIdAllocator) -> TerminalTab {
    TerminalTab::new(ids.allocate())
}

/// A real, short-lived shell, adopted by the store. Used where the test is
/// about a process ending rather than about index arithmetic.
fn spawned(app: &mut NativeWorkstationApp, label: &str) -> TerminalId {
    let argv = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        "sleep 30".to_string(),
    ];
    app.terminals.insert(
        EmbeddedTerminal::spawn(label, &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Local,
        None,
    )
}

/// The ticket's own acceptance case, over the real restore path: a split
/// tab with three bound panes and one blank, in grid, survives a restart.
///
/// It also pins the invariant the old merge kept getting wrong. A restored
/// multi-pane tab used to carry a single fraction against three panes, and
/// nothing caught it because the draw path rebuilds the vector whenever the
/// lengths disagree — laundering the corrupt state on its way to the
/// screen. The tab is built at its saved pane count now, so the vectors
/// cannot start out of step.
#[test]
fn a_saved_grid_with_a_blank_pane_comes_back_as_it_was() {
    use crate::controllers::terminal_workspace::TerminalWorkspaceController;
    use crate::workspace_state::{
        TabOrigin, WorkspacePane, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTab,
        WorkspaceTerminal,
    };

    let slot = |terminal: Option<u64>, excluded: bool| WorkspacePane {
        terminal,
        broadcast_excluded: excluded,
    };
    let saved = WorkspaceState {
        terminals: (0..3)
            .map(|id| WorkspaceTerminal {
                recovery_id: None,
                id,
                origin: TabOrigin::Local { profile: None },
            })
            .collect(),
        views: vec![WorkspaceTab::Split {
            orientation: WorkspaceSplitOrientation::Grid,
            panes: vec![
                slot(Some(0), false),
                slot(Some(1), true),
                slot(None, false),
                slot(Some(2), false),
            ],
            active_pane: 1,
            fractions: Vec::new(),
            broadcast: true,
        }],
        ..WorkspaceState::default()
    };

    let mut app = app_with_plain_shells();
    app.persistence.terminal_workspace = TerminalWorkspaceController::new(saved);
    app.restore_workspace();

    assert_eq!(
        app.terminal_tabs.len(),
        1,
        "one saved view is one restored tab, not one tab per pane"
    );
    let tab = &app.terminal_tabs[0];
    assert!(tab.is_split);
    assert_eq!(tab.orientation, SplitOrientation::Grid);
    assert_eq!(tab.panes.len(), 4, "the blank cell keeps its place");
    assert_eq!(tab.panes[2].bound, None);
    assert!(tab.panes[0].bound.is_some());
    assert!(tab.panes[1].bound.is_some());
    assert!(tab.panes[3].bound.is_some());
    assert!(
        tab.panes[1].broadcast_excluded,
        "exclusions are saved state"
    );
    assert!(tab.broadcast, "so is the tab's broadcast mode");
    assert_eq!(tab.active_pane, 1);

    assert_eq!(
        tab.split_fractions.len(),
        tab.panes.len(),
        "split_fractions must have one entry per pane"
    );
    let total: f32 = tab.split_fractions.iter().sum();
    assert!(
        (total - 1.0).abs() < 1e-5,
        "split_fractions must sum to 1.0, got {total}"
    );
    assert!(
        duplicated_bindings([tab.bound().as_slice()]).is_empty(),
        "a restored layout must not bind one terminal to two panes"
    );
}

/// A session that will not reopen leaves its pane blank *in place*. The
/// old path dropped the pane and shifted every one after it, so a grid
/// came back a different shape than it was saved in.
#[test]
fn a_session_that_cannot_reopen_leaves_a_blank_where_it_was() {
    use crate::controllers::terminal_workspace::TerminalWorkspaceController;
    use crate::workspace_state::{
        TabOrigin, WorkspacePane, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTab,
        WorkspaceTerminal,
    };

    let saved = WorkspaceState {
        terminals: vec![
            WorkspaceTerminal {
                recovery_id: None,
                id: 0,
                origin: TabOrigin::Local { profile: None },
            },
            // No such saved session, so nothing reopens for it.
            WorkspaceTerminal {
                recovery_id: None,
                id: 1,
                origin: TabOrigin::Session {
                    name: "deleted-long-ago".to_string(),
                },
            },
            WorkspaceTerminal {
                recovery_id: None,
                id: 2,
                origin: TabOrigin::Local { profile: None },
            },
        ],
        views: vec![WorkspaceTab::Split {
            orientation: WorkspaceSplitOrientation::Columns,
            panes: vec![
                WorkspacePane {
                    terminal: Some(0),
                    broadcast_excluded: false,
                },
                WorkspacePane {
                    terminal: Some(1),
                    broadcast_excluded: false,
                },
                WorkspacePane {
                    terminal: Some(2),
                    broadcast_excluded: false,
                },
            ],
            active_pane: 0,
            fractions: Vec::new(),
            broadcast: false,
        }],
        ..WorkspaceState::default()
    };

    let mut app = app_with_plain_shells();
    app.persistence.terminal_workspace = TerminalWorkspaceController::new(saved);
    app.restore_workspace();

    let tab = &app.terminal_tabs[0];
    assert_eq!(tab.panes.len(), 3, "the layout keeps its shape");
    assert!(tab.panes[0].bound.is_some());
    assert_eq!(tab.panes[1].bound, None, "the gap is where it was saved");
    assert!(
        tab.panes[2].bound.is_some(),
        "the pane after the gap did not shift into it"
    );
}

fn scanned_outcome(stored: &str, scanned: &str) -> HostKeyCheckOutcome {
    HostKeyCheckOutcome {
        host: "app.example.com".to_string(),
        port: 22,
        report: crate::host_keys::preconnect_report(scanned, stored, "app.example.com", 22),
        keys: Vec::new(),
    }
}

const TRUSTED_KEY: &str = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGtrusted00000000000000000000000000000000000\n";
const OTHER_KEY: &str = "app.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGdifferent00000000000000000000000000000000\n";

/// The gate, end to end through the app. Before this the verdict functions
/// in `host_keys` had no production call site at all: the scan classified
/// and drew its findings, and Connect never asked.
#[test]
fn a_recorded_key_change_refuses_the_connect() {
    let mut app = NativeWorkstationApp::default();
    let id = app.host_keys.checks.begin("prod");
    assert!(app
        .host_keys
        .checks
        .complete(id, Ok(scanned_outcome(TRUSTED_KEY, OTHER_KEY))));

    let refusal = app
        .host_key_refusal("prod")
        .expect("a changed key must refuse the connect");
    assert!(
        refusal.contains("prod"),
        "the refusal should name the session"
    );
    assert!(
        refusal.contains("CHANGED"),
        "the refusal should say what is wrong, got {refusal:?}"
    );
}

#[test]
fn a_recorded_matching_key_does_not_refuse() {
    let mut app = NativeWorkstationApp::default();
    let id = app.host_keys.checks.begin("prod");
    assert!(app
        .host_keys
        .checks
        .complete(id, Ok(scanned_outcome(TRUSTED_KEY, TRUSTED_KEY))));

    assert!(app.host_key_refusal("prod").is_none());
}

/// A session nobody has scanned is not refused, and neither is one whose
/// scan failed. OpenSSH remains the authority for first contact — see
/// `host_keys::preconnect_decision` for why an unreadable hashed entry
/// means this side cannot treat "unknown" as a reason to block.
#[test]
fn an_unscanned_or_failed_session_is_not_refused() {
    let mut app = NativeWorkstationApp::default();
    assert!(app.host_key_refusal("never-scanned").is_none());

    let id = app.host_keys.checks.begin("unreachable");
    assert!(app
        .host_keys
        .checks
        .complete(id, Err("could not run ssh-keyscan".to_string())));
    assert!(
        app.host_key_refusal("unreachable").is_none(),
        "a failed scan is reported by the scan path, not turned into a refusal"
    );
}

/// The shell itself is constructible in a test. Nothing here needed a
/// window or an egui context, which is what made ~9,400 lines of the app
/// unreachable: the type is private and no integration test can name it.
/// This is the seam the rest of the shell's state transitions can be
/// tested through.
#[test]
fn the_workstation_app_can_be_built_and_driven_without_a_window() {
    let mut app = NativeWorkstationApp::default();
    assert!(app.terminal_tabs.is_empty());
    assert_eq!(app.active_tab, TabView::default());
    assert!(app.notices.is_quiet());

    // A real state transition: adopt a tab, then close it again.
    let mut ids = TerminalIdAllocator::new();
    app.terminal_tabs.push(pane(&mut ids));
    app.active_tab = TabView::Terminal(0);
    assert_eq!(app.terminal_tabs.len(), 1);

    app.close_terminal_tab(0);
    assert!(
        app.terminal_tabs.is_empty(),
        "closing the only tab should leave none"
    );
}

/// What `active_tab_kind` used to assert, now that the kind lives on the
/// terminal: a split tab's badge follows whichever pane has focus, and an
/// `active_pane` past the end clamps to the last one rather than panicking.
#[test]
fn a_split_tabs_identity_follows_its_active_pane() {
    let mut app = NativeWorkstationApp::default();
    let argv = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        "sleep 30".to_string(),
    ];
    let ssh = app.terminals.insert(
        EmbeddedTerminal::spawn("ssh", &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Ssh,
        None,
    );
    let local = app.terminals.insert(
        EmbeddedTerminal::spawn("local", &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Local,
        None,
    );
    let mut tab = TerminalTab::new(ssh);
    tab.panes.push(Pane::showing(local));

    let kind_of = |tab: &TerminalTab, app: &NativeWorkstationApp| {
        tab.active_terminal()
            .map_or(TabKind::Terminal, |id| app.terminals.kind(id))
    };

    tab.active_pane = 0;
    assert_eq!(kind_of(&tab, &app), TabKind::Ssh);
    tab.active_pane = 1;
    assert_eq!(kind_of(&tab, &app), TabKind::Local);
    tab.active_pane = usize::MAX;
    assert_eq!(
        kind_of(&tab, &app),
        TabKind::Local,
        "an out-of-range active pane clamps to the last, as it always did"
    );
}

/// The startup case, and the reason this guard exists at all: a restore is
/// *offered*, not applied, so between launch and the user clicking it the
/// live layout is legitimately empty. Writing it would erase the very
/// workspace the offer is about — the user would come back to find the
/// button gone along with everything it promised.
///
/// No file is touched here, which is the assertion: the guard has to stop
/// the write, not make a harmless one.
#[test]
fn an_empty_layout_never_overwrites_an_outstanding_restore_offer() {
    use crate::controllers::terminal_workspace::TerminalWorkspaceController;
    use crate::workspace_state::{TabOrigin, WorkspaceState};

    let offered = WorkspaceState {
        tabs: vec![TabOrigin::Local { profile: None }],
        ..WorkspaceState::default()
    };
    let mut app = NativeWorkstationApp::default();
    app.persistence.terminal_workspace = TerminalWorkspaceController::new(offered);
    assert!(app.persistence.terminal_workspace.has_restore_offer());
    assert!(app.terminal_tabs.is_empty());

    let ctx = eframe::egui::Context::default();
    app.flush_workspace_autosave(&ctx);

    assert!(
        app.persistence
            .saved_workspace
            .lock()
            .expect("nothing else holds this")
            .is_none(),
        "nothing may be written over a workspace the user has not restored yet"
    );
    assert!(
        !app.persistence
            .workspace_writing
            .load(std::sync::atomic::Ordering::Acquire),
        "and no write was even started"
    );
}

/// Once something is open, that is the real state and it gets written —
/// and written *once*, not every couple of seconds for the life of the
/// session.
#[test]
fn a_changed_layout_is_written_once_and_then_left_alone() {
    use crate::controllers::terminal_workspace::TerminalWorkspaceController;
    use crate::workspace_state::{TabOrigin, WorkspaceState};

    // This test binary sets the variable and no other test in it reads
    // config, so the redirection is contained. Without it the autosave
    // would write into the developer's own config directory.
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-autosave", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::env::set_var("OPENXTERM_CONFIG_DIR", &dir);

    let mut app = NativeWorkstationApp::default();
    app.persistence.terminal_workspace =
        TerminalWorkspaceController::new(WorkspaceState::default());
    let argv = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        "sleep 30".to_string(),
    ];
    // With an origin: a terminal the store cannot say how to reopen is not
    // restorable state, and the snapshot rightly leaves it out.
    let id = app.terminals.insert(
        EmbeddedTerminal::spawn("local", &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Local,
        Some(TabOrigin::Local { profile: None }),
    );
    app.terminal_tabs.push(TerminalTab::new(id));

    // The write lands on a worker thread, so the assertions wait for it
    // rather than racing it. That the fsync is off the UI thread is the
    // point; a test that assumed otherwise would be testing the old shape.
    let settle = |app: &NativeWorkstationApp| {
        for _ in 0..200 {
            if !app
                .persistence
                .workspace_writing
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the workspace write never finished");
    };

    let ctx = eframe::egui::Context::default();
    app.flush_workspace_autosave(&ctx);
    settle(&app);

    let written = app
        .persistence
        .saved_workspace
        .lock()
        .expect("nothing else holds this")
        .clone()
        .expect("the layout was written");
    assert!(!written.is_empty());
    assert_eq!(
        WorkspaceState::load(),
        written,
        "what is on disk is what was recorded as written"
    );

    // A second flush inside the interval does not even look, and a later
    // one finds nothing changed. Either way the record stands.
    app.flush_workspace_autosave(&ctx);
    app.persistence.workspace_checked = None;
    app.flush_workspace_autosave(&ctx);
    settle(&app);
    assert_eq!(
        *app.persistence
            .saved_workspace
            .lock()
            .expect("nothing else holds this"),
        Some(written)
    );

    std::env::remove_var("OPENXTERM_CONFIG_DIR");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Broadcast belongs to a split tab. A session tab is one terminal, not a
/// set, so there is nothing for it to broadcast to — and a toggle that
/// silently did nothing would be worse than one that is not offered.
#[test]
fn only_a_split_tab_can_broadcast() {
    let mut app = NativeWorkstationApp::default();
    let mut ids = TerminalIdAllocator::new();
    app.terminal_tabs.push(TerminalTab::new(ids.allocate()));
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 2));

    app.toggle_split_broadcast(0);
    assert!(
        !app.broadcast_is_on(0),
        "a session tab has no set to address"
    );

    app.toggle_split_broadcast(1);
    assert!(app.broadcast_is_on(1));
    app.toggle_split_broadcast(1);
    assert!(!app.broadcast_is_on(1), "the toggle goes both ways");

    app.toggle_split_broadcast(9);
    assert_eq!(app.terminal_tabs.len(), 2, "a stale index reaches nothing");
}

/// The fan-out reaches this tab's bound, non-excluded panes and nothing
/// else. Every delivery path asks this one question, which is the point:
/// `send_snippet` used to skip the exclusion check that typed input and
/// paste both made, so a snippet reached a session the user had excluded.
#[test]
fn the_fan_out_skips_blanks_excluded_panes_and_other_tabs() {
    let mut app = NativeWorkstationApp::default();
    let mut ids = TerminalIdAllocator::new();
    let (first, second, third) = (ids.allocate(), ids.allocate(), ids.allocate());
    let elsewhere = ids.allocate();

    let mut split = TerminalTab::new_split(SplitOrientation::Grid, 4);
    split.panes[0] = Pane::showing(first);
    split.panes[1] = Pane::showing(second);
    split.panes[1].broadcast_excluded = true;
    split.panes[2] = Pane::blank();
    split.panes[3] = Pane::showing(third);
    app.terminal_tabs.push(split);
    app.terminal_tabs.push(TerminalTab::new(elsewhere));

    assert!(
        app.broadcast_targets_of(0).is_empty(),
        "broadcast off reaches nothing, however the panes are bound"
    );

    app.toggle_split_broadcast(0);
    assert_eq!(app.broadcast_targets_of(0), vec![first, third]);
    assert!(
        app.broadcast_targets_of(1).is_empty(),
        "a session tab elsewhere is never swept into a split's broadcast"
    );
}

/// Exclusion is a property of the slot, not of whoever is in it: it
/// survives the pane's terminal being swapped, and a terminal carries no
/// exclusion with it when it goes back to the strip.
#[test]
fn exclusion_belongs_to_the_pane_not_the_terminal() {
    let mut app = NativeWorkstationApp::default();
    let argv = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        "sleep 30".to_string(),
    ];
    let id = app.terminals.insert(
        EmbeddedTerminal::spawn("local", &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Local,
        None,
    );
    let mut split = TerminalTab::new_split(SplitOrientation::Columns, 2);
    split.broadcast = true;
    split.panes[0] = Pane::showing(id);
    split.panes[0].broadcast_excluded = true;
    app.terminal_tabs.push(split);

    assert!(app.broadcast_targets_of(0).is_empty());

    // The X returns the terminal to the strip; the slot keeps its setting,
    // and the terminal takes none with it.
    app.unbind_pane(0, 0);
    assert!(app.terminal_tabs[0].panes[0].broadcast_excluded);
    assert_eq!(app.terminal_tabs[0].panes[0].bound, None);
}

/// (+) makes a slot and stops at the stated maximum; the pane arrives
/// blank because filling it is the picker's job, not this button's.
#[test]
fn adding_panes_stops_at_the_maximum_and_adds_them_blank() {
    let mut app = NativeWorkstationApp::default();
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 2));

    app.add_split_pane(0);
    let tab = &app.terminal_tabs[0];
    assert_eq!(tab.panes.len(), 3);
    assert_eq!(
        tab.panes[2],
        Pane::blank(),
        "a new pane is a slot, not a shell"
    );
    assert_eq!(tab.active_pane, 2, "focus follows the pane just added");
    assert_eq!(
        tab.split_fractions.len(),
        3,
        "every pane-indexed vector grows together"
    );

    for _ in 0..MAX_SPLIT_PANES {
        app.add_split_pane(0);
    }
    let tab = &app.terminal_tabs[0];
    assert_eq!(tab.panes.len(), MAX_SPLIT_PANES);
    assert_eq!(tab.split_fractions.len(), MAX_SPLIT_PANES);
    let total: f32 = tab.split_fractions.iter().sum();
    assert!((total - 1.0).abs() < 1e-3, "fractions summed to {total}");
}

/// (−) is the same act as the pane's X, one pane at a time: the terminal
/// goes back to the strip alive. Killing it here would make the button a
/// trap, since nothing about a minus sign says "end this session".
#[test]
fn removing_a_pane_returns_its_terminal_to_the_strip_alive() {
    let mut app = NativeWorkstationApp::default();
    let argv = vec![
        "/bin/sh".to_string(),
        "-c".to_string(),
        "sleep 30".to_string(),
    ];
    let id = app.terminals.insert(
        EmbeddedTerminal::spawn("local", &argv, 80, 24).expect("pty spawn should succeed"),
        TabKind::Local,
        None,
    );
    let mut tab = TerminalTab::new_split(SplitOrientation::Columns, 2);
    tab.panes[1] = Pane::showing(id);
    app.terminal_tabs.push(tab);
    app.active_tab = TabView::Terminal(0);

    app.remove_split_pane(0);

    assert_eq!(app.terminal_tabs[0].panes.len(), 1);
    assert_eq!(app.terminal_tabs[0].split_fractions.len(), 1);
    assert!(
        app.terminals.get(id).is_some(),
        "(−) must never end a process"
    );
    assert_eq!(
        app.terminal_tabs.get(1).map(|tab| tab.panes.clone()),
        Some(vec![Pane::showing(id)]),
        "the terminal comes back as a tab of its own"
    );
}

/// (−) stops at the floor its orientation states: one pane along an axis,
/// because a tab with no panes cannot be drawn or focused, and four in a
/// grid, because a 2x2 holding fewer than four panes draws cells that look
/// like blank panes and cannot be bound to. Emptying a split tab is what
/// closing it is for, either way.
#[test]
fn removing_panes_stops_at_the_floor_and_only_touches_split_tabs() {
    let mut app = NativeWorkstationApp::default();
    let mut ids = TerminalIdAllocator::new();
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Grid, 3));
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 3));

    for _ in 0..8 {
        app.remove_split_pane(0);
        app.remove_split_pane(1);
    }
    assert_eq!(app.terminal_tabs[0].panes.len(), MIN_GRID_CELLS);
    assert_eq!(app.terminal_tabs[1].panes.len(), 1);

    // A session tab is one terminal shown full-bleed; neither control
    // reaches it, and a stale index reaches nothing at all.
    app.terminal_tabs.push(TerminalTab::new(ids.allocate()));
    app.remove_split_pane(2);
    app.add_split_pane(2);
    assert_eq!(app.terminal_tabs[2].panes.len(), 1);
    app.add_split_pane(9);
    assert_eq!(app.terminal_tabs.len(), 3);
}

/// Ending a session from the pane menu ends that session and leaves the
/// layout alone: a split tab is a layout the user built, and in a grid it
/// could not drop the slot anyway — the pane count is a whole shape, and
/// removing one would put back the cell that cannot be bound to.
#[test]
fn ending_a_panes_session_blanks_the_pane_and_keeps_the_shape() {
    let mut app = NativeWorkstationApp::default();
    let doomed = spawned(&mut app, "doomed");
    let survivor = spawned(&mut app, "survivor");

    let mut split = TerminalTab::new_split(SplitOrientation::Grid, MIN_GRID_CELLS);
    split.panes[1] = Pane::showing(doomed);
    split.panes[2] = Pane::showing(survivor);
    app.terminal_tabs.push(split);

    app.close_pane_session(0, 1);

    let tab = &app.terminal_tabs[0];
    assert_eq!(tab.panes.len(), MIN_GRID_CELLS, "the layout is untouched");
    assert_eq!(tab.panes[1], Pane::blank(), "the slot survives its session");
    assert_eq!(tab.panes[2].bound, Some(survivor));
    assert!(app.terminals.get(doomed).is_none(), "the process ended");
    assert!(app.terminals.get(survivor).is_some());
    assert_eq!(
        app.terminal_tabs.len(),
        1,
        "the terminal left through the strip without stopping there"
    );
}

/// The one thing a blank pane could not do was fill itself. A user with
/// nothing else open clicked Split and met a picker whose only entry said
/// it had nothing to offer.
#[test]
fn a_blank_pane_can_start_a_shell_of_its_own() {
    let mut app = app_with_plain_shells();
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 2));

    app.open_local_terminal_in_pane(0, 1);

    let tab = &app.terminal_tabs[0];
    assert!(
        tab.panes[0].bound.is_none(),
        "only the named pane is filled"
    );
    let spawned = tab.panes[1].bound.expect("the pane holds the new shell");
    assert!(app.terminals.get(spawned).is_some());
    assert_eq!(
        app.terminal_tabs.len(),
        1,
        "the shell goes to the pane, not to the strip as well"
    );
    assert_eq!(app.active_tab, TabView::Terminal(0));
}

/// A split tab's activity dot compares the *sum* of its panes' output
/// counters against what was seen while it was last active. A pane leaving
/// takes its counter out of that sum, so a baseline left alone would hide
/// the remaining panes' output behind a total they can no longer reach.
#[test]
fn a_pane_leaving_a_split_takes_its_share_of_the_activity_baseline() {
    let mut app = NativeWorkstationApp::default();
    let leaving = spawned(&mut app, "leaving");

    let mut split = TerminalTab::new_split(SplitOrientation::Columns, 2);
    split.panes[0] = Pane::showing(leaving);
    split.seen_output = 900;
    app.terminal_tabs.push(split);
    let generation = app
        .terminals
        .get(leaving)
        .map_or(0, EmbeddedTerminal::output_generation);

    app.unbind_pane(0, 0);

    assert_eq!(
        app.terminal_tabs[0].seen_output,
        900_u64.saturating_sub(generation)
    );
}

/// A grid steps between whole shapes, so (+) then (−) has to land back on
/// the count it started at rather than one rung adrift — and every pane the
/// grid dropped has to reach the strip rather than being ended.
#[test]
fn a_grid_grows_and_shrinks_by_whole_shapes() {
    let mut app = NativeWorkstationApp::default();
    let mut ids = TerminalIdAllocator::new();
    app.terminal_tabs.push(TerminalTab::new_split(
        SplitOrientation::Grid,
        MIN_GRID_CELLS,
    ));

    app.add_split_pane(0);
    assert_eq!(app.terminal_tabs[0].panes.len(), 6, "a 2x2 gains a column");
    assert_eq!(
        app.terminal_tabs[0].split_fractions.len(),
        6,
        "split_fractions must keep one entry per pane"
    );

    let bound = ids.allocate();
    app.terminal_tabs[0].panes[5] = Pane::showing(bound);
    app.remove_split_pane(0);

    assert_eq!(app.terminal_tabs[0].panes.len(), MIN_GRID_CELLS);
    assert_eq!(
        app.terminal_tabs.get(1).map(|tab| tab.bound()),
        Some(vec![bound]),
        "a pane the shape dropped hands its session back to the strip"
    );
}

/// A blank pane is a slot with no terminal, which is what grid
/// orientation needs when the pane count does not fill the grid. It must
/// read as "nothing here", never as a missing pane or a panic.
#[test]
fn a_blank_pane_names_no_terminal_and_is_skipped_by_bound() {
    let mut ids = TerminalIdAllocator::new();
    let first = ids.allocate();
    let third = ids.allocate();
    let mut tab = TerminalTab::new(first);
    tab.panes.push(Pane::blank());
    tab.panes.push(Pane::showing(third));

    assert_eq!(
        tab.bound(),
        vec![first, third],
        "bound() answers about processes, and a blank pane has none"
    );
    assert_eq!(tab.panes.len(), 3, "the blank still occupies its cell");

    tab.active_pane = 1;
    assert!(
        tab.active_terminal().is_none(),
        "focusing a blank pane names no terminal"
    );
    tab.active_pane = 2;
    assert_eq!(tab.active_terminal(), Some(third));
}

/// Splitting stopped spawning. A new split tab is a layout and nothing
/// else: blank panes, no terminal of its own, and a name that does not
/// come from one.
#[test]
fn a_new_split_tab_owns_nothing_and_starts_blank() {
    let tab = TerminalTab::new_split(SplitOrientation::Rows, DEFAULT_SPLIT_PANES);

    assert!(tab.is_split);
    assert_eq!(tab.panes.len(), DEFAULT_SPLIT_PANES);
    assert!(
        tab.bound().is_empty(),
        "a fresh split tab names no terminal, so nothing was spawned for it"
    );
    assert!(tab.active_terminal().is_none());
    assert_eq!(
        tab.split_fractions.len(),
        tab.panes.len(),
        "split_fractions must have one entry per pane"
    );
    assert_eq!(tab.orientation, SplitOrientation::Rows);

    let store = TerminalStore::default();
    assert!(
        tab.tab_label(&store).starts_with("Split"),
        "a split tab cannot be named after a terminal it does not have"
    );
}

/// The rule the whole model rests on: a terminal is a tab in the strip,
/// or it is one pane of one split tab, and never both. Binding moves it;
/// the X moves it back; neither ends the process.
#[test]
fn binding_moves_a_terminal_between_the_strip_and_a_pane() {
    let mut app = NativeWorkstationApp::default();
    let session = spawned(&mut app, "session");
    app.terminal_tabs.push(TerminalTab::new(session));
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 2));
    let split_at = 1;

    app.bind_pane(split_at, 0, 0);

    // The session tab is gone from the strip and the split now shows it.
    assert_eq!(app.terminal_tabs.len(), 1, "the source tab left the strip");
    let split = &app.terminal_tabs[0];
    assert!(split.is_split);
    assert_eq!(split.panes[0].bound, Some(session));
    assert_eq!(split.panes[1], Pane::blank(), "the other pane is untouched");
    assert!(
        app.terminals.get(session).is_some(),
        "binding must never end the process"
    );
    assert_eq!(
        duplicated_bindings([split.bound().as_slice()]),
        Vec::new(),
        "a terminal may be bound in only one place"
    );

    app.unbind_pane(0, 0);

    assert_eq!(app.terminal_tabs.len(), 2, "it came back as a tab");
    assert_eq!(
        app.terminal_tabs[0].panes[0].bound, None,
        "the pane went blank"
    );
    assert_eq!(app.terminal_tabs[1].bound(), vec![session]);
    assert!(
        app.terminals.get(session).is_some(),
        "unbinding must never end the process either"
    );
}

/// Dismissing a layout is not a request to end the sessions arranged in
/// it. They were bound from the strip; they go back to it.
#[test]
fn closing_a_split_tab_returns_its_terminals_rather_than_killing_them() {
    let mut app = NativeWorkstationApp::default();
    let session = spawned(&mut app, "session");
    let mut split = TerminalTab::new_split(SplitOrientation::Columns, 2);
    split.panes[0] = Pane::showing(session);
    app.terminal_tabs.push(split);

    app.close_terminal_tab(0);

    assert!(
        app.terminals.get(session).is_some(),
        "closing a layout must not end a session the user bound into it"
    );
    assert_eq!(
        app.terminal_tabs
            .iter()
            .map(TerminalTab::bound)
            .collect::<Vec<_>>(),
        vec![vec![session]],
        "it is a tab again"
    );
}

/// The regression this refactor could most easily have introduced.
///
/// Dropping a tab used to drop its `Vec<EmbeddedTerminal>`, and `Drop`
/// killed the children. The store owns them now, so a tab going away is no
/// longer the kill — closing has to ask which terminals nothing else shows
/// and remove those itself. Without that the processes simply leak.
#[test]
fn closing_a_tab_removes_the_terminals_nothing_else_shows() {
    let mut app = NativeWorkstationApp::default();
    let kept = spawned(&mut app, "kept");
    let closed = spawned(&mut app, "closed");

    app.terminal_tabs.push(TerminalTab::new(kept));
    app.terminal_tabs.push(TerminalTab::new(closed));

    app.close_terminal_tab(1);

    assert!(
        app.terminals.get(closed).is_none(),
        "the closed tab's terminal must be gone, not leaked"
    );
    assert!(
        app.terminals.get(kept).is_some(),
        "a terminal another tab is still showing must survive"
    );
}

/// A view whose three index-holding fields all name tab `tab`, pane `pane`.
fn view_naming(tab: usize, pane: usize) -> TerminalView {
    TerminalView {
        tab_rename: Some((tab, "draft".to_string())),
        focus_tab_rename: true,
        selection: Some(TermSelection {
            tab,
            pane,
            anchor: (0, 0),
            head: (0, 3),
            dragging: false,
            evicted: 0,
        }),
        forwarded_mouse_press: Some((tab, pane)),
        ..TerminalView::default()
    }
}

fn named_tabs(view: &TerminalView) -> (Option<usize>, Option<usize>, Option<usize>) {
    (
        view.tab_rename.as_ref().map(|(tab, _)| *tab),
        view.selection.map(|selection| selection.tab),
        view.forwarded_mouse_press.map(|(tab, _)| tab),
    )
}

#[test]
fn terminal_view_follows_a_moved_tab() {
    let mut view = view_naming(1, 0);
    view.tab_moved(1, 3);
    assert_eq!(named_tabs(&view), (Some(3), Some(3), Some(3)));
    // A tab passed over shifts the other way.
    let mut view = view_naming(2, 0);
    view.tab_moved(0, 3);
    assert_eq!(named_tabs(&view), (Some(1), Some(1), Some(1)));
}

#[test]
fn terminal_view_drops_state_on_a_removed_tab_and_shifts_later_tabs() {
    let mut view = view_naming(2, 0);
    view.tab_removed(2);
    assert_eq!(named_tabs(&view), (None, None, None));
    assert!(!view.focus_tab_rename, "no editor to focus");

    let mut view = view_naming(2, 0);
    view.tab_removed(0);
    assert_eq!(named_tabs(&view), (Some(1), Some(1), Some(1)));
    assert!(view.focus_tab_rename);

    let mut view = view_naming(2, 0);
    view.tab_removed(3);
    assert_eq!(named_tabs(&view), (Some(2), Some(2), Some(2)));
}

#[test]
fn terminal_view_drops_pane_state_only_for_the_removed_pane() {
    let mut view = view_naming(1, 2);
    view.pane_removed(1, 2);
    assert!(view.selection.is_none());
    assert!(view.forwarded_mouse_press.is_none());
    assert_eq!(view.tab_rename.as_ref().map(|(tab, _)| *tab), Some(1));

    // Another tab's pane 2, or an earlier pane here, is untouched.
    let mut view = view_naming(1, 1);
    view.pane_removed(0, 1);
    view.pane_removed(1, 2);
    assert_eq!(view.selection.map(|s| (s.tab, s.pane)), Some((1, 1)));
    assert_eq!(view.forwarded_mouse_press, Some((1, 1)));
}

/// An app whose local shells are its own: a persistent one needs the real
/// binary for its owner.
fn app_with_plain_shells() -> NativeWorkstationApp {
    let mut app = NativeWorkstationApp::default();
    app.prefs.persistent_local_shells = false;
    app
}

/// On by default, so a computer where they do not work must still give shells.
#[test]
fn a_shell_that_cannot_be_persistent_opens_as_an_ordinary_one() {
    let mut app = NativeWorkstationApp::default();
    app.prefs.persistent_local_shells = true;
    // The test's own binary is started as the owner, and ends at once.
    app.open_local_terminal();
    let id = app.terminal_tabs[0].active_terminal().expect("a shell");
    let (_, terminal) = app.terminals.iter_mut().find(|(at, _)| *at == id).unwrap();
    assert_eq!(terminal.recovery_id(), None);
    let notice = app.notices.current().expect("it says so").message();
    assert!(notice.contains("ends when you quit"), "{notice}");
}

/// An empty window must not save its layout over one it did not open.
#[test]
fn an_empty_window_keeps_the_saved_layout() {
    use crate::controllers::terminal_workspace::TerminalWorkspaceController;
    use crate::workspace_state::WorkspaceState;

    let mut app = app_with_plain_shells();
    app.persistence.terminal_workspace =
        TerminalWorkspaceController::new(WorkspaceState::default());
    let empty = app.workspace_snapshot();
    assert!(app.may_save_layout(&empty));
    app.recovery.layout_is_shared = true;
    assert!(!app.may_save_layout(&empty));
    app.open_local_terminal();
    assert!(app.may_save_layout(&app.workspace_snapshot()));
}

/// An app whose session store holds one saved local shell, `scratch`, so a
/// session can be opened without ssh.
fn app_with_local_session(test: &str) -> NativeWorkstationApp {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = SessionStore::open(dir.join("sessions.json")).expect("open temp store");
    store
        .add(SessionProfile {
            name: "scratch".to_string(),
            kind: SessionKind::Local,
            ..SessionProfile::default()
        })
        .expect("add session");
    NativeWorkstationApp {
        model: NativeWorkstationModel::with_store(store),
        ..app_with_plain_shells()
    }
}

#[test]
fn connect_in_split_puts_the_session_beside_the_terminal_and_focuses_it() {
    let mut app = app_with_local_session("connect-in-split");
    // Even after a grid: one new pane, not a grid of shells.
    app.prefs.split_orientation = split_direction_to_workspace(SplitOrientation::Grid);
    app.open_local_terminal();
    assert_eq!(app.terminal_tabs.len(), 1);
    let shell = app.terminal_tabs[0].active_terminal().expect("the shell");

    app.connect_in_split("scratch");

    assert_eq!(
        app.terminal_tabs.len(),
        1,
        "the shell and the session share one split tab, nothing left in the strip"
    );
    let tab = &app.terminal_tabs[0];
    assert!(tab.is_split);
    assert_eq!(tab.panes.len(), 2);
    assert_eq!(tab.panes[0].bound, Some(shell), "what you had stays first");
    let session = tab.panes[1].bound.expect("the session is in the new pane");
    assert_eq!(
        app.terminals.origin(session),
        Some(&crate::workspace_state::TabOrigin::Session {
            name: "scratch".to_string()
        })
    );
    assert_eq!(tab.active_pane, 1, "the session has focus");

    // Again: the split grows by one, and the new session takes the new pane.
    app.connect_in_split("scratch");
    let tab = &app.terminal_tabs[0];
    assert_eq!(app.terminal_tabs.len(), 1);
    assert!(tab.panes.len() > 2);
    assert!(tab.panes.iter().all(|pane| pane.bound.is_some()));
    assert_eq!(tab.active_pane, 2);
}

#[test]
fn connect_in_split_of_a_missing_session_changes_no_layout() {
    let mut app = app_with_local_session("connect-in-split-missing");
    app.open_local_terminal();

    app.connect_in_split("no-such-session");

    assert_eq!(app.terminal_tabs.len(), 1);
    assert!(
        !app.terminal_tabs[0].is_split,
        "no split was made for nothing"
    );
}

/// Draw the Settings window's contents with no display, at `width`.
fn draw_settings(app: &mut NativeWorkstationApp, ctx: &eframe::egui::Context, width: f32) {
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(width, 640.0),
        )),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        eframe::egui::CentralPanel::default().show(ui, |ui| app.show_settings(ui));
    })
    .textures_delta
    .clear();
}

/// An app with default settings in one of the two looks, and a context set up
/// for it as the first frame would.
fn app_in_look(legacy_look: bool) -> (NativeWorkstationApp, eframe::egui::Context) {
    let ctx = eframe::egui::Context::default();
    let mut app = NativeWorkstationApp {
        prefs: crate::ui_prefs::UiPrefs {
            legacy_look,
            ..Default::default()
        },
        ..Default::default()
    };
    app.apply_terminal_font(&ctx);
    let scheme = resolve_ui_scheme(&app.prefs);
    apply_look(&ctx, app.prefs.look(), &scheme, true, None);
    // New fonts are there from the next frame on.
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    (app, ctx)
}

/// The catalog and the pages are written in two places. A setting only in the
/// catalog is one the search promises and then cannot show: the jump would be
/// left pending, and land on whichever row of that name is drawn next.
#[test]
fn every_setting_the_search_offers_has_a_row_to_land_on() {
    for legacy_look in [false, true] {
        let (mut app, ctx) = app_in_look(legacy_look);
        for width in [860.0, 400.0] {
            for entry in crate::controllers::settings_catalog::CATALOG {
                app.open_setting(&ctx, entry);
                draw_settings(&mut app, &ctx, width);
                let pending = ctx
                    .data(|data| data.get_temp::<bool>(settings_jump_id()))
                    .unwrap_or(false);
                assert!(
                    !pending,
                    "{:?} has no row called {:?} at {width} points wide",
                    entry.page, entry.label
                );
            }
        }
    }
}

/// Every gallery and form draws, wide and narrow, on the page it belongs to.
#[test]
fn every_settings_drawer_opens_on_its_page() {
    use crate::controllers::settings_catalog::SettingsPage;

    let looks = [false, true];
    for (page, drawer) in [
        (SettingsPage::Appearance, SettingsDrawer::WindowSchemes),
        (SettingsPage::Appearance, SettingsDrawer::WindowSchemeForm),
        (SettingsPage::Terminal, SettingsDrawer::TerminalSchemes),
        (SettingsPage::Terminal, SettingsDrawer::TerminalSchemeForm),
        (SettingsPage::Terminal, SettingsDrawer::SchemeTransfer),
        (SettingsPage::Terminal, SettingsDrawer::ProfileForm),
        (SettingsPage::Snippets, SettingsDrawer::SnippetForm),
    ] {
        for legacy_look in looks {
            let (mut app, ctx) = app_in_look(legacy_look);
            app.settings_view.page = page;
            app.settings_view.drawer = Some(drawer);
            for width in [860.0, 400.0] {
                // Twice: a row's first frame only measures it.
                draw_settings(&mut app, &ctx, width);
                draw_settings(&mut app, &ctx, width);
            }
            assert_eq!(app.settings_view.drawer, Some(drawer), "{drawer:?}");
        }
    }
}

/// The Legacy Look is the old look, not one like it: after the modern look has
/// been on, nothing of it may be left in the style.
#[test]
fn switching_back_to_the_legacy_look_leaves_nothing_of_the_modern_one() {
    use crate::controllers::look::Look;

    for theme in crate::ui_prefs::UiTheme::ALL {
        for dark in [true, false] {
            let scheme = ResolvedUiScheme::Builtin(theme);
            let untouched = eframe::egui::Context::default();
            apply_look(&untouched, Look::Legacy, &scheme, dark, None);

            let switched = eframe::egui::Context::default();
            apply_look(&switched, Look::Modern, &scheme, dark, None);
            assert!(skin(&switched).is_some());
            assert!(untouched.global_style().visuals != switched.global_style().visuals);
            apply_look(&switched, Look::Legacy, &scheme, dark, None);
            assert!(skin(&switched).is_none());
            // Compared by address, and every context has its own.
            let formatter = untouched.global_style().number_formatter.clone();
            switched.all_styles_mut(|style| style.number_formatter = formatter.clone());
            assert!(
                untouched.global_style() == switched.global_style(),
                "{theme:?}"
            );
        }
    }
}

/// egui remembers how high a bar was, and the status bar kept the modern look's
/// height after a switch to the Legacy Look.
#[test]
fn the_bars_have_the_height_of_the_look_they_are_drawn_in() {
    use crate::controllers::look::Look;

    // The room left between the bars, once their heights have settled.
    fn room(app: &mut NativeWorkstationApp, ctx: &eframe::egui::Context) -> eframe::egui::Rect {
        let mut left = eframe::egui::Rect::NOTHING;
        for _ in 0..3 {
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1100.0, 720.0),
                )),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                app.draw_toolbar(ui, false, 24.0);
                app.show_status_bar(ui, false);
                left = ui.available_rect_before_wrap();
            })
            .textures_delta
            .clear();
        }
        left
    }

    for (start, then) in [(true, false), (false, true)] {
        let (mut fresh, fresh_ctx) = app_in_look(then);
        let expected = room(&mut fresh, &fresh_ctx);

        let (mut app, ctx) = app_in_look(start);
        assert_ne!(room(&mut app, &ctx), expected);
        app.prefs.legacy_look = then;
        app.apply_terminal_font(&ctx);
        let look = if then { Look::Legacy } else { Look::Modern };
        apply_look(&ctx, look, &resolve_ui_scheme(&app.prefs), true, None);
        assert_eq!(room(&mut app, &ctx), expected, "after a switch to {look:?}");
    }
}

/// The frame that puts a look on is drawn in it from its start: the bars keep
/// the height of their first frame, and both the app's first frame and the one
/// after a switch began in another style.
#[test]
fn the_frame_that_changes_the_look_is_drawn_in_it() {
    fn room(app: &mut NativeWorkstationApp, ctx: &eframe::egui::Context) -> eframe::egui::Rect {
        let mut left = eframe::egui::Rect::NOTHING;
        for _ in 0..3 {
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1100.0, 720.0),
                )),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                app.follow_look(ui);
                app.draw_toolbar(ui, false, 24.0);
                app.show_status_bar(ui, false);
                left = ui.available_rect_before_wrap();
            })
            .textures_delta
            .clear();
        }
        left
    }

    for legacy_look in [true, false] {
        let (mut settled, settled_ctx) = app_in_look(legacy_look);
        let expected = room(&mut settled, &settled_ctx);

        let untouched = eframe::egui::Context::default();
        let (mut app, _) = app_in_look(legacy_look);
        app.render.applied_font_family = None;
        assert_eq!(room(&mut app, &untouched), expected, "{legacy_look}");

        let (mut app, ctx) = app_in_look(!legacy_look);
        assert_ne!(room(&mut app, &ctx), expected);
        app.prefs.legacy_look = legacy_look;
        assert_eq!(room(&mut app, &ctx), expected, "{legacy_look}");
    }
}

/// The modern look paints rows and shows icons where the Legacy Look had
/// words. A screen reader gets nothing from either unless it is told a name.
#[test]
fn every_control_of_the_modern_look_has_a_name_in_words() {
    let (mut app, ctx) = app_in_look(false);
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-names", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = SessionStore::open(dir.join("sessions.json")).expect("open temp store");
    for (name, favorite) in [("web-01", true), ("nas", false)] {
        store
            .add(SessionProfile {
                name: name.to_string(),
                kind: SessionKind::Local,
                folder: Some("Production".to_string()),
                favorite,
                ..Default::default()
            })
            .expect("add session");
    }
    app.model = NativeWorkstationModel::with_store(store);
    app.terminal_tabs
        .push(TerminalTab::new_split(SplitOrientation::Columns, 2));
    ctx.enable_accesskit();

    let mut names = Vec::new();
    for tab in [TabView::Home, TabView::Terminal(0)] {
        app.active_tab = tab;
        // Twice: some parts are placed from what the last frame measured.
        for _ in 0..2 {
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1100.0, 720.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.draw_toolbar(ui, false, 24.0);
                eframe::egui::Panel::left("sessions").show(ui, |ui| app.show_sessions_sidebar(ui));
                app.show_central_panel(ui, false, &[TabIndicator::Running]);
            });
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.expect("a tree");
            for (_, node) in &tree.nodes {
                if matches!(
                    node.role(),
                    eframe::egui::accesskit::Role::Button | eframe::egui::accesskit::Role::CheckBox
                ) {
                    names.push(node.label().unwrap_or_default().to_string());
                }
            }
        }
    }
    for name in &names {
        assert!(
            name.chars().any(char::is_alphanumeric),
            "a control is only called {name:?}, among {names:?}"
        );
    }
    for expected in ["web-01, favorite", "nas", "Add a pane", "Remove a pane"] {
        assert!(names.iter().any(|name| name == expected), "{names:?}");
    }
}

/// The modern checkbox changes the style for itself alone, and still works.
#[test]
fn a_modern_checkbox_leaves_the_style_as_it_found_it() {
    let (_, ctx) = app_in_look(false);
    let mut on = false;
    let mut at = eframe::egui::Rect::NOTHING;
    let mut draw = |events: Vec<eframe::egui::Event>, on: &mut bool| {
        let input = eframe::egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let before = ui.style().clone();
                at = checkbox(ui, on, "Compression").rect;
                assert_eq!(&before, ui.style());
            });
        })
        .textures_delta
        .clear();
        at.center()
    };
    let center = draw(Vec::new(), &mut on);
    for pressed in [true, false] {
        draw(
            vec![
                eframe::egui::Event::PointerMoved(center),
                eframe::egui::Event::PointerButton {
                    pos: center,
                    button: eframe::egui::PointerButton::Primary,
                    pressed,
                    modifiers: eframe::egui::Modifiers::NONE,
                },
            ],
            &mut on,
        );
    }
    assert!(on);
}

/// Every see-through color was picked against this math. egui's own helpers
/// changed to a darker one, which dimmed every highlight and gradient.
#[test]
fn see_through_colors_are_scaled_in_linear_light() {
    use eframe::egui::Color32;

    let tenth = translucent(Color32::WHITE, 0.1);
    assert_eq!(tenth.a(), 26);
    assert!((85..=95).contains(&tenth.r()), "{tenth:?}");
    assert_eq!(translucent(Color32::RED, 1.0), Color32::RED);
    assert_eq!(translucent(Color32::RED, 0.0), Color32::TRANSPARENT);
}

/// egui's defaults for these differ between its light and dark visuals, and
/// from one version to the next. A scheme the user made gets them too.
#[test]
fn every_scheme_shares_one_text_weight_and_slider_shape() {
    use eframe::egui::style::HandleShape;

    let mut schemes: Vec<ResolvedUiScheme> = crate::ui_prefs::UiTheme::ALL
        .iter()
        .map(|theme| ResolvedUiScheme::Builtin(*theme))
        .collect();
    schemes.push(ResolvedUiScheme::Custom(
        crate::ui_prefs::CustomUiThemeConfig::default(),
    ));
    for scheme in schemes {
        for system_dark in [true, false] {
            let visuals = visuals_for_scheme(&scheme, system_dark);
            assert_eq!(visuals.handle_shape, HandleShape::Circle, "{scheme:?}");
            assert_eq!(visuals.text_options, text_options(), "{scheme:?}");
            assert!(visuals.weak_text_color.is_some(), "{scheme:?}");
        }
    }
}

/// What egui does by itself that a terminal must not: quit on Ctrl+Q, which
/// belongs to the program in it, zoom on Ctrl+Plus, and set the window's theme.
#[test]
fn egui_keeps_its_hands_off_the_terminals_keys() {
    use eframe::egui::{Context, Event, Key, Modifiers, RawInput, ViewportCommand, ViewportId};

    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::COMMAND,
    };
    let commands = |ctx: &Context| {
        let input = RawInput {
            events: vec![press(Key::Q), press(Key::Plus)],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |_| {});
        output.textures_delta.clear();
        ctx.run_ui(RawInput::default(), |_| {})
            .textures_delta
            .clear();
        output.viewport_output[&ViewportId::ROOT].commands.clone()
    };

    // As egui comes, so the test notices if it stops doing this.
    assert!(commands(&Context::default()).contains(&ViewportCommand::Close));

    let ctx = Context::default();
    set_egui_options(&ctx);
    assert_eq!(commands(&ctx), Vec::new());
    assert_eq!(ctx.zoom_factor(), 1.0);
}

#[test]
fn both_looks_keep_eguis_controls_as_they_were() {
    for legacy_look in [true, false] {
        let (_, ctx) = app_in_look(legacy_look);
        let style = ctx.global_style();
        assert_eq!(style.spacing.scroll.fade.strength, 0.0);
        assert_eq!(style.interaction.resize_grab_radius_side, 5.0);
        assert!(!style.spacing.scroll.kinetic.rubber_band);
        let grows = if legacy_look { 1.0 } else { 0.0 };
        assert_eq!(style.visuals.widgets.hovered.expansion, grows);
    }
}

/// egui 0.37 made its buttons wider, put everything further apart, rounded the
/// corners and darkened the buttons of its dark scheme.
#[test]
fn the_legacy_look_keeps_the_sizes_and_grays_it_was_drawn_with() {
    use eframe::egui::{vec2, Color32, CornerRadius};

    let (_, ctx) = app_in_look(true);
    let spacing = &ctx.global_style().spacing;
    assert_eq!(spacing.item_spacing, vec2(8.0, 3.0));
    assert_eq!(spacing.button_padding, vec2(4.0, 1.0));
    assert_eq!(spacing.interact_size, vec2(40.0, 18.0));

    // What egui now takes from elsewhere, or measures in another way.
    for legacy_look in [true, false] {
        let (_, ctx) = app_in_look(legacy_look);
        ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            let line = ui.label("x").rect.height();
            let edge = 2.0 * ui.visuals().widgets.inactive.bg_stroke.width;
            let field = ui.text_edit_singleline(&mut String::new()).rect;
            assert!((field.height() - line - 4.0).abs() < 1.0, "{field:?}");
            assert_eq!(ui.small_button("x").rect.height(), line + edge);
        })
        .textures_delta
        .clear();
    }

    for dark in [true, false] {
        let widgets = visuals_for(crate::ui_prefs::UiTheme::System, dark).widgets;
        for (state, radius) in [
            (widgets.noninteractive, 2),
            (widgets.inactive, 2),
            (widgets.hovered, 3),
            (widgets.active, 2),
            (widgets.open, 2),
        ] {
            assert_eq!(state.corner_radius, CornerRadius::same(radius));
        }
        if dark {
            assert_eq!(widgets.inactive.weak_bg_fill, Color32::from_gray(60));
            assert_eq!(widgets.hovered.weak_bg_fill, Color32::from_gray(70));
            assert_eq!(widgets.active.weak_bg_fill, Color32::from_gray(55));
        }
    }
}

/// The sidebar's width is saved when its edge is let go, and forgotten when a
/// small window caps it. Both ask egui by an id that has to be egui's own.
#[test]
fn a_panel_is_found_by_the_id_egui_gives_it() {
    use eframe::egui::{containers::panel::PanelState, Context, Panel, RawInput};

    let ctx = Context::default();
    let mut ids = None;
    for _ in 0..2 {
        ctx.run_ui(RawInput::default(), |ui| {
            Panel::left("side").resizable(true).show(ui, |_| {});
            ids = Some((panel_id(ui, "side"), panel_edge_id(ui, "side")));
        })
        .textures_delta
        .clear();
    }
    let (panel, edge) = ids.expect("drawn");
    assert!(PanelState::load(&ctx, panel).is_some());
    assert!(ctx.read_response(edge).is_some());
}

/// Every window takes the shifted clipboard chords, so the hook is egui's and
/// not the main window's own.
#[test]
fn the_shifted_copy_chord_reaches_what_is_drawn_as_a_copy() {
    use eframe::egui::{Context, Event, Key, Modifiers, RawInput};

    let ctx = Context::default();
    set_egui_options(&ctx);
    let modifiers = Modifiers {
        command: true,
        ..Modifiers::CTRL | Modifiers::SHIFT
    };
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::C,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    let mut seen = Vec::new();
    ctx.run_ui(input, |ui| seen = ui.input(|input| input.events.clone()))
        .textures_delta
        .clear();
    assert_eq!(seen, [Event::Copy]);
}

/// A panel's line is on the panel's last point and takes none of its own, so
/// the panels and the terminal beside it are where they always were.
#[test]
fn a_panels_line_takes_no_room_of_its_own() {
    use eframe::egui::{vec2, Context, Frame, Margin, Panel, Pos2, RawInput, Rect, Shape};

    let ctx = Context::default();
    let window = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0));
    let input = RawInput {
        screen_rect: Some(window),
        ..Default::default()
    };
    let mut left = Rect::NOTHING;
    let mut output = ctx.run_ui(input, |ui| {
        let frame = |edge: Margin| line_within(Frame::NONE, edge);
        let empty = |_: &mut eframe::egui::Ui| {};
        let top = Panel::top("top").exact_size(20.0);
        top.frame(frame(LINE_BELOW)).show(ui, empty);
        let bottom = Panel::bottom("bottom").exact_size(30.0);
        bottom.frame(frame(LINE_ABOVE)).show(ui, empty);
        let side = Panel::left("side").exact_size(40.0);
        side.frame(frame(LINE_RIGHT)).show(ui, empty);
        left = ui.available_rect_before_wrap();
    });
    output.textures_delta.clear();
    let rest = Rect::from_min_max(Pos2::new(40.0, 20.0), Pos2::new(300.0, 170.0));
    assert_eq!(left, rest);
    let lines: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::LineSegment { points, .. } => Some(Rect::from_two_pos(points[0], points[1])),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 3);
    for line in lines {
        assert!(!rest.contains(line.center()), "{line:?} is over the rest");
    }
}
