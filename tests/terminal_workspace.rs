use openxterm::controllers::split_layout::SplitOrientation;
use openxterm::controllers::terminal_workspace::{
    split_direction_from_workspace, split_direction_to_workspace, workspace_tab_layout,
    RunningShell, TerminalWorkspaceController,
};
use openxterm::workspace_state::{
    TabOrigin, WorkspacePane, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTab,
    WorkspaceTabLayout, WorkspaceTerminal,
};

#[test]
fn a_saved_layout_becomes_a_plan_the_restore_path_can_read() {
    // Panes used to be spawn recipes, and a missing session dropped the pane
    // and shifted every one after it. A saved layout is now promoted to
    // terminals plus a strip that names them, so a session that will not
    // reopen is resolved at restore time and the layout keeps its shape.
    let layout = WorkspaceTabLayout {
        panes: vec![
            TabOrigin::Local { profile: None },
            TabOrigin::Session {
                name: "missing".to_string(),
            },
            TabOrigin::Session {
                name: "kept".to_string(),
            },
        ],
        active_pane: 1,
        split_direction: WorkspaceSplitOrientation::Rows,
    };
    let mut controller = TerminalWorkspaceController::new(WorkspaceState {
        layouts: vec![layout],
        ..WorkspaceState::default()
    });

    let plan = controller.take_restore_plan();
    assert_eq!(plan.terminals.len(), 3, "each saved pane named a terminal");
    let WorkspaceTab::Split {
        orientation,
        panes,
        active_pane,
        ..
    } = &plan.views[0]
    else {
        panic!("a three-pane layout is a split");
    };
    assert_eq!(*orientation, WorkspaceSplitOrientation::Rows);
    assert_eq!(*active_pane, 1);
    assert_eq!(panes.len(), 3);

    // And the snapshot written back out still says the same thing.
    let origins = vec![
        Some(TabOrigin::Local { profile: None }),
        Some(TabOrigin::Session {
            name: "kept".to_string(),
        }),
    ];
    let snapshot = workspace_tab_layout(&origins, 1, SplitOrientation::Rows).unwrap();
    assert_eq!(snapshot.active_pane, 1);
    assert_eq!(snapshot.split_direction, WorkspaceSplitOrientation::Rows);
}

#[test]
fn controller_consumes_a_restore_offer_exactly_once() {
    let layout = WorkspaceTabLayout {
        panes: vec![TabOrigin::Local { profile: None }],
        active_pane: 0,
        split_direction: WorkspaceSplitOrientation::Columns,
    };
    let mut controller = TerminalWorkspaceController::new(WorkspaceState {
        layouts: vec![layout],
        ..WorkspaceState::default()
    });

    assert_eq!(controller.take_restore_plan().tab_count(), 1);
    assert!(controller.take_restore_plan().is_empty());
}

#[test]
fn split_direction_survives_a_round_trip_through_the_persisted_spelling() {
    for direction in [
        SplitOrientation::Columns,
        SplitOrientation::Rows,
        SplitOrientation::Grid,
    ] {
        let persisted = split_direction_to_workspace(direction);
        assert_eq!(split_direction_from_workspace(persisted), direction);
    }
}

#[test]
fn persisted_split_directions_map_back_to_their_runtime_pair() {
    // The other half of the round trip: every persisted value a prefs file or a
    // saved workspace could hold must name an orientation the layout can draw.
    for persisted in [
        WorkspaceSplitOrientation::Columns,
        WorkspaceSplitOrientation::Rows,
        WorkspaceSplitOrientation::Grid,
    ] {
        let runtime = split_direction_from_workspace(persisted);
        assert_eq!(split_direction_to_workspace(runtime), persisted);
    }
}

#[test]
fn the_default_remembered_orientation_is_a_real_direction() {
    // `UiPrefs::default` and an absent `split_orientation` key both land here,
    // so a one-click Split on a fresh install has something to repeat.
    let default = WorkspaceSplitOrientation::default();
    assert_eq!(
        split_direction_from_workspace(default),
        SplitOrientation::Columns
    );
}

/// Alt+1 to Alt+8 pick a tab by position; Alt+9 is always the last tab, as in
/// GNOME Terminal, Konsole and browsers, so it still works past nine tabs.
#[test]
fn a_tab_number_picks_by_position_and_nine_means_the_last() {
    use openxterm::controllers::terminal_workspace::tab_for_number;

    assert_eq!(tab_for_number(1, 5), Some(0));
    assert_eq!(tab_for_number(5, 5), Some(4));
    assert_eq!(tab_for_number(6, 5), None, "no sixth tab to switch to");
    assert_eq!(tab_for_number(9, 5), Some(4));
    assert_eq!(tab_for_number(9, 14), Some(13));
    assert_eq!(tab_for_number(9, 0), None);
    assert_eq!(tab_for_number(0, 5), None);
}

#[test]
fn f10_is_left_to_the_terminal_program_while_it_has_the_keys() {
    use openxterm::controllers::terminal_workspace::f10_opens_menu_bar;
    assert!(!f10_opens_menu_bar(true));
    assert!(f10_opens_menu_bar(false));
}

#[test]
fn automatic_restore_requires_every_terminal_to_be_a_persistent_local() {
    let mut state = WorkspaceState::default();
    let eligible =
        |s: &WorkspaceState| TerminalWorkspaceController::new(s.clone()).only_persistent_locals();
    assert!(!eligible(&state));
    state.views.push(WorkspaceTab::Terminal { terminal: 1 });
    state.terminals.push(WorkspaceTerminal {
        id: 1,
        origin: TabOrigin::Local { profile: None },
        recovery_id: None,
    });
    assert!(!eligible(&state));
    state.terminals[0].recovery_id = Some(42);
    assert!(eligible(&state));
    state.terminals.push(WorkspaceTerminal {
        id: 2,
        origin: TabOrigin::Session {
            name: "remote".into(),
        },
        recovery_id: Some(7),
    });
    assert!(!eligible(&state));
}

fn local(id: u64, recovery_id: Option<u64>) -> WorkspaceTerminal {
    WorkspaceTerminal {
        id,
        origin: TabOrigin::Local { profile: None },
        recovery_id,
    }
}

fn shell(id: u64, in_use: bool) -> RunningShell {
    RunningShell { id, in_use }
}

/// Two tabs: shell 10, and a split of shell 11 and a plain local shell.
fn two_tabs() -> WorkspaceState {
    WorkspaceState {
        terminals: vec![local(0, Some(10)), local(1, Some(11)), local(2, None)],
        views: vec![
            WorkspaceTab::Terminal { terminal: 0 },
            WorkspaceTab::Split {
                orientation: WorkspaceSplitOrientation::Columns,
                panes: [1, 2]
                    .map(|terminal| WorkspacePane {
                        terminal: Some(terminal),
                        broadcast_excluded: false,
                    })
                    .to_vec(),
                active_pane: 0,
                fractions: Vec::new(),
                broadcast: false,
            },
        ],
        ..WorkspaceState::default()
    }
}

#[test]
fn a_layout_whose_shells_are_free_is_restored_as_it_was_saved() {
    let mut workspace = TerminalWorkspaceController::new(two_tabs());
    assert!(!workspace.fit_to_running(&[shell(10, false)]));
    assert_eq!(workspace, TerminalWorkspaceController::new(two_tabs()));
}

/// Opening a second window used to take every shell from the first.
#[test]
fn shells_another_window_shows_are_left_to_it() {
    let mut workspace = TerminalWorkspaceController::new(two_tabs());
    assert!(workspace.fit_to_running(&[shell(10, true), shell(11, true)]));
    let plan = workspace.take_restore_plan();
    assert_eq!(plan.terminals, [local(2, None)]);
    // The split keeps its shape around the pane it lost.
    let [WorkspaceTab::Split { panes, .. }] = &plan.views[..] else {
        panic!("{:?}", plan.views);
    };
    let shown: Vec<_> = panes.iter().map(|pane| pane.terminal).collect();
    assert_eq!(shown, [None, Some(2)]);
}

#[test]
fn a_layout_that_is_all_another_windows_leaves_nothing_to_restore() {
    let mut state = two_tabs();
    state.terminals.truncate(1);
    state.views.truncate(1);
    // What older versions read, which does not say whose shells they are.
    state.tabs = vec![TabOrigin::Local { profile: None }];
    let mut workspace = TerminalWorkspaceController::new(state);
    assert!(workspace.fit_to_running(&[shell(10, true)]));
    assert!(!workspace.has_restore_offer());
}

/// A shell nothing shows would run unseen until the computer is turned off.
#[test]
fn a_running_shell_no_tab_names_gets_one() {
    let mut workspace = TerminalWorkspaceController::new(two_tabs());
    assert!(!workspace.fit_to_running(&[shell(10, false), shell(12, false), shell(13, true)]));
    let plan = workspace.take_restore_plan();
    assert_eq!(plan.terminals.last(), Some(&local(3, Some(12))));
    assert_eq!(plan.terminals.len(), 4);
    assert_eq!(
        plan.views.last(),
        Some(&WorkspaceTab::Terminal { terminal: 3 })
    );
    assert_eq!(plan.views.len(), 3);

    let mut workspace = TerminalWorkspaceController::new(WorkspaceState::default());
    workspace.fit_to_running(&[shell(12, false)]);
    assert!(workspace.only_persistent_locals());
    assert_eq!(workspace.restore_count(), 1);
}

#[test]
fn only_a_shell_that_is_gone_has_to_be_recovered() {
    let workspace = TerminalWorkspaceController::new(two_tabs());
    assert!(!workspace.has_ended_shell(&[shell(10, false), shell(11, false)]));
    assert!(workspace.has_ended_shell(&[shell(10, false)]));
    let empty = TerminalWorkspaceController::new(WorkspaceState::default());
    assert!(!empty.has_ended_shell(&[]));
}
