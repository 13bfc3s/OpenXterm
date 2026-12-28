use openxterm::controllers::workspace_migration::{
    bound_pane, lost_panes, restore_plan, restored_active_pane, split_is_worth_keeping,
};
use openxterm::workspace_state::{
    TabOrigin, WorkspacePane, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTab,
    WorkspaceTabLayout, WorkspaceTerminal,
};

fn session(name: &str) -> TabOrigin {
    TabOrigin::Session {
        name: name.to_string(),
    }
}

fn local() -> TabOrigin {
    TabOrigin::Local { profile: None }
}

fn pane(terminal: Option<u64>) -> WorkspacePane {
    WorkspacePane {
        terminal,
        broadcast_excluded: false,
    }
}

/// Everything reopened.
fn all_reopened(id: u64) -> Option<u64> {
    Some(id)
}

#[test]
fn a_v1_file_promotes_to_one_terminal_per_tab() {
    // `tabs` predates panes entirely: a flat list, one shell each.
    let state = WorkspaceState {
        tabs: vec![session("prod"), local()],
        ..WorkspaceState::default()
    };
    let plan = restore_plan(&state);

    assert_eq!(plan.terminals.len(), 2);
    assert_eq!(plan.terminals[0].origin, session("prod"));
    assert_eq!(
        plan.views,
        vec![
            WorkspaceTab::Terminal { terminal: 0 },
            WorkspaceTab::Terminal { terminal: 1 },
        ]
    );
}

#[test]
fn a_v2_multi_pane_layout_promotes_to_a_split() {
    // Several panes sharing an axis is what a split tab is now, and the
    // direction the file recorded is the orientation.
    let state = WorkspaceState {
        layouts: vec![WorkspaceTabLayout {
            panes: vec![session("a"), local(), session("b")],
            active_pane: 2,
            split_direction: WorkspaceSplitOrientation::Rows,
        }],
        ..WorkspaceState::default()
    };
    let plan = restore_plan(&state);

    assert_eq!(plan.terminals.len(), 3, "each saved pane named a terminal");
    let WorkspaceTab::Split {
        orientation,
        panes,
        active_pane,
        fractions,
        broadcast,
    } = &plan.views[0]
    else {
        panic!("a multi-pane layout is a split, got {:?}", plan.views[0]);
    };
    assert_eq!(*orientation, WorkspaceSplitOrientation::Rows);
    assert_eq!(*active_pane, 2);
    assert_eq!(
        panes.iter().map(|p| p.terminal).collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2)]
    );
    assert!(
        fractions.is_empty(),
        "nothing recorded the dragged sizes, so the panes share evenly"
    );
    assert!(
        !broadcast,
        "broadcast was a global mode and belonged to no tab"
    );
}

#[test]
fn a_v2_single_pane_layout_promotes_to_a_plain_tab() {
    // One pane was a terminal shown full-bleed, not a split of one.
    let state = WorkspaceState {
        layouts: vec![WorkspaceTabLayout {
            panes: vec![session("solo")],
            active_pane: 0,
            split_direction: WorkspaceSplitOrientation::Columns,
        }],
        ..WorkspaceState::default()
    };
    assert_eq!(
        restore_plan(&state).views,
        vec![WorkspaceTab::Terminal { terminal: 0 }]
    );
}

#[test]
fn terminal_ids_never_collide_across_promoted_layouts() {
    // Two tabs, each with its own panes: the ids have to be unique across the
    // whole file, or the second tab's panes would show the first tab's shells.
    let layout = |name: &str| WorkspaceTabLayout {
        panes: vec![session(name), local()],
        active_pane: 0,
        split_direction: WorkspaceSplitOrientation::Columns,
    };
    let state = WorkspaceState {
        layouts: vec![layout("one"), layout("two")],
        ..WorkspaceState::default()
    };
    let plan = restore_plan(&state);

    let mut ids: Vec<u64> = plan.terminals.iter().map(|t| t.id).collect();
    assert_eq!(ids.len(), 4);
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 4, "every promoted terminal needs its own id");
}

#[test]
fn the_newest_generation_wins_when_a_file_carries_several() {
    // A version that writes `views` also writes the legacy fields so older
    // builds find something. Those are the lossy copy, so they must not win.
    let state = WorkspaceState {
        tabs: vec![session("legacy")],
        layouts: vec![WorkspaceTabLayout {
            panes: vec![session("legacy")],
            active_pane: 0,
            split_direction: WorkspaceSplitOrientation::Columns,
        }],
        terminals: vec![WorkspaceTerminal {
            recovery_id: None,
            id: 41,
            origin: session("current"),
        }],
        views: vec![WorkspaceTab::Terminal { terminal: 41 }],
    };
    let plan = restore_plan(&state);

    assert_eq!(plan.terminals.len(), 1);
    assert_eq!(plan.terminals[0].origin, session("current"));
}

#[test]
fn an_empty_workspace_plans_nothing() {
    assert!(restore_plan(&WorkspaceState::default()).is_empty());
    // A layout with no panes is not a tab; it is a row that should not have
    // been written.
    let state = WorkspaceState {
        layouts: vec![WorkspaceTabLayout::default()],
        ..WorkspaceState::default()
    };
    assert!(restore_plan(&state).is_empty());
}

#[test]
fn a_terminal_that_does_not_reopen_leaves_its_pane_blank_in_place() {
    // The old path dropped the pane and shifted every one after it, so the tab
    // came back a different shape. A pane is a slot now: what is missing stays
    // visible, and the panes around it do not move.
    let panes = [pane(Some(0)), pane(Some(1)), pane(None), pane(Some(2))];
    let gone_middle = |id: u64| (id != 1).then_some(id);

    let resolved: Vec<Option<u64>> = panes
        .iter()
        .map(|pane| bound_pane(pane, &gone_middle))
        .collect();
    assert_eq!(resolved, vec![Some(0), None, None, Some(2)]);
    assert_eq!(resolved.len(), panes.len(), "the layout keeps its shape");
}

#[test]
fn only_a_pane_that_lost_its_terminal_counts_as_lost() {
    let panes = [pane(Some(0)), pane(None), pane(Some(1))];
    let gone = |id: u64| (id != 1).then_some(id);

    assert_eq!(lost_panes(&panes, &gone), 1);
    assert_eq!(
        lost_panes(&panes, &all_reopened),
        0,
        "a pane saved blank came back exactly as saved, which is not a loss"
    );
}

#[test]
fn a_split_whose_every_pane_came_back_blank_is_not_worth_restoring() {
    let panes = [pane(Some(0)), pane(Some(1))];
    let nothing = |_: u64| None::<u64>;

    assert!(!split_is_worth_keeping(&panes, &nothing));
    assert!(split_is_worth_keeping(&panes, &all_reopened));
    let one_left = |id: u64| (id == 0).then_some(id);
    assert!(
        split_is_worth_keeping(&panes, &one_left),
        "one surviving session is still the layout the user arranged"
    );
}

#[test]
fn the_focused_pane_is_clamped_not_renumbered() {
    assert_eq!(restored_active_pane(2, 4), 2);
    assert_eq!(restored_active_pane(9, 4), 3, "past the end clamps");
    assert_eq!(restored_active_pane(0, 0), 0, "and an empty layout is safe");
}

#[test]
fn a_grid_with_three_bound_panes_and_one_blank_survives_the_round_trip() {
    // The ticket's own acceptance case, stated over the file format itself.
    let saved = WorkspaceState {
        terminals: vec![
            WorkspaceTerminal {
                recovery_id: None,
                id: 0,
                origin: session("a"),
            },
            WorkspaceTerminal {
                recovery_id: None,
                id: 1,
                origin: local(),
            },
            WorkspaceTerminal {
                recovery_id: None,
                id: 2,
                origin: session("b"),
            },
        ],
        views: vec![WorkspaceTab::Split {
            orientation: WorkspaceSplitOrientation::Grid,
            panes: vec![pane(Some(0)), pane(Some(1)), pane(None), pane(Some(2))],
            active_pane: 1,
            fractions: Vec::new(),
            broadcast: true,
        }],
        ..WorkspaceState::default()
    };

    let json = serde_json::to_string(&saved).expect("serialize");
    let read: WorkspaceState = serde_json::from_str(&json).expect("restore");
    let plan = restore_plan(&read);

    assert_eq!(plan.terminals.len(), 3);
    let WorkspaceTab::Split {
        orientation,
        panes,
        active_pane,
        broadcast,
        ..
    } = &plan.views[0]
    else {
        panic!("expected a split");
    };
    assert_eq!(*orientation, WorkspaceSplitOrientation::Grid);
    assert_eq!(*active_pane, 1);
    assert!(
        *broadcast,
        "the tab's broadcast state is part of the layout"
    );
    assert_eq!(panes.len(), 4);
    assert_eq!(panes[2].terminal, None, "the blank cell is written down");
}

#[test]
fn a_pre_migration_file_on_disk_still_restores() {
    // Byte-for-byte what an older version wrote, including the wire spellings
    // that predate the orientation rename.
    let older = r#"{
        "tabs": [{"kind":"session","name":"prod"}],
        "layouts": [
            {"panes":[{"kind":"session","name":"prod"},{"kind":"local","profile":null}],
             "active_pane":1,"split_direction":"down"}
        ]
    }"#;
    let state: WorkspaceState = serde_json::from_str(older).expect("restore a pre-migration file");
    let plan = restore_plan(&state);

    assert_eq!(plan.terminals.len(), 2);
    let WorkspaceTab::Split {
        orientation,
        active_pane,
        ..
    } = &plan.views[0]
    else {
        panic!("a two-pane layout is a split");
    };
    assert_eq!(*orientation, WorkspaceSplitOrientation::Rows);
    assert_eq!(*active_pane, 1);
}

#[test]
fn an_exclusion_survives_the_round_trip() {
    let saved = WorkspaceState {
        terminals: vec![WorkspaceTerminal {
            recovery_id: None,
            id: 7,
            origin: local(),
        }],
        views: vec![WorkspaceTab::Split {
            orientation: WorkspaceSplitOrientation::Columns,
            panes: vec![WorkspacePane {
                terminal: Some(7),
                broadcast_excluded: true,
            }],
            active_pane: 0,
            fractions: vec![1.0],
            broadcast: true,
        }],
        ..WorkspaceState::default()
    };
    let json = serde_json::to_string(&saved).expect("serialize");
    let read: WorkspaceState = serde_json::from_str(&json).expect("restore");

    let WorkspaceTab::Split { panes, .. } = &restore_plan(&read).views[0] else {
        panic!("expected a split");
    };
    assert!(panes[0].broadcast_excluded);
}
