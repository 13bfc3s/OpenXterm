use openxterm::workspace_state::{
    default_workspace_path, TabOrigin, WorkspaceSplitOrientation, WorkspaceState,
    WorkspaceTabLayout, WORKSPACE_FILE_NAME,
};

#[test]
fn workspace_round_trips_through_the_config_directory() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-workspace", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    // The workspace path honors OPENXTERM_CONFIG_DIR like prefs and the
    // session store. This test binary owns the variable.
    std::env::set_var("OPENXTERM_CONFIG_DIR", &dir);
    assert_eq!(
        default_workspace_path(),
        Some(dir.join(WORKSPACE_FILE_NAME))
    );

    // Missing file loads an empty workspace.
    let empty = WorkspaceState::load();
    assert!(empty.is_empty());

    let workspace = WorkspaceState {
        tabs: vec![
            TabOrigin::Local { profile: None },
            TabOrigin::Local {
                profile: Some("ops".to_string()),
            },
            TabOrigin::Session {
                name: "web-01".to_string(),
            },
            TabOrigin::Sftp {
                name: "web-01".to_string(),
            },
        ],
        ..Default::default()
    };
    workspace.save().expect("save workspace");
    assert_eq!(WorkspaceState::load(), workspace);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(dir.join(WORKSPACE_FILE_NAME))
                .expect("workspace metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    // The on-disk format is non-secret metadata only: tab kinds plus
    // profile/session names.
    let raw = std::fs::read_to_string(dir.join(WORKSPACE_FILE_NAME)).expect("read");
    assert!(raw.contains(r#""kind": "session""#));
    assert!(raw.contains(r#""name": "web-01""#));
    assert!(!raw.to_lowercase().contains("password"));

    // Corrupt files fall back to an empty workspace instead of failing.
    std::fs::write(dir.join(WORKSPACE_FILE_NAME), "not json").expect("write");
    assert!(WorkspaceState::load().is_empty());
}

#[test]
fn split_layout_round_trips_pane_origins_direction_and_focus() {
    let workspace = WorkspaceState {
        tabs: vec![TabOrigin::Session {
            name: "production".to_string(),
        }],
        layouts: vec![WorkspaceTabLayout {
            panes: vec![
                TabOrigin::Session {
                    name: "production".to_string(),
                },
                TabOrigin::Local { profile: None },
            ],
            active_pane: 1,
            split_direction: WorkspaceSplitOrientation::Rows,
        }],
        ..WorkspaceState::default()
    };

    let json = serde_json::to_string(&workspace).expect("serialize workspace");
    let restored: WorkspaceState = serde_json::from_str(&json).expect("restore workspace");

    assert_eq!(restored, workspace);
    assert_eq!(restored.layouts[0].active_pane_index(), 1);
}

#[test]
fn a_workspace_saved_before_the_grid_still_restores() {
    // The wire words predate the rename: a split was a direction, so every
    // file in existence says "right"/"down" where the code now says columns
    // and rows. `WorkspaceState::load` falls back to an *empty* workspace on
    // any parse error, so failing to read one of these would lose every tab
    // rather than the one field it could not read.
    let saved = r#"{"layouts":[
        {"panes":[{"kind":"local","profile":null}],"active_pane":0,"split_direction":"right"},
        {"panes":[{"kind":"local","profile":null}],"active_pane":0,"split_direction":"down"}
    ]}"#;
    let restored: WorkspaceState = serde_json::from_str(saved).expect("restore pre-grid workspace");

    assert_eq!(
        restored.layouts[0].split_direction,
        WorkspaceSplitOrientation::Columns
    );
    assert_eq!(
        restored.layouts[1].split_direction,
        WorkspaceSplitOrientation::Rows
    );
}

#[test]
fn the_grid_orientation_survives_a_round_trip_on_disk() {
    let layout = WorkspaceTabLayout {
        panes: vec![TabOrigin::Local { profile: None }],
        active_pane: 0,
        split_direction: WorkspaceSplitOrientation::Grid,
    };
    let json = serde_json::to_string(&layout).expect("serialize layout");
    let restored: WorkspaceTabLayout = serde_json::from_str(&json).expect("restore layout");

    assert_eq!(restored.split_direction, WorkspaceSplitOrientation::Grid);
    // The new spellings read back too, so the wire words can be changed later
    // without stranding anything written in between.
    let renamed = r#"{"panes":[],"active_pane":0,"split_direction":"columns"}"#;
    let restored: WorkspaceTabLayout = serde_json::from_str(renamed).expect("restore renamed");
    assert_eq!(restored.split_direction, WorkspaceSplitOrientation::Columns);
}

#[test]
fn legacy_workspace_without_layouts_remains_usable() {
    let legacy = r#"{"tabs":[{"kind":"session","name":"production"}]}"#;
    let restored: WorkspaceState = serde_json::from_str(legacy).expect("restore legacy workspace");

    assert!(restored.layouts.is_empty());
    assert_eq!(restored.tabs.len(), 1);
    assert_eq!(
        restored.effective_layouts(),
        vec![WorkspaceTabLayout {
            panes: restored.tabs.clone(),
            ..Default::default()
        }]
    );
}

#[test]
fn tab_origins_serialize_with_stable_tags() {
    let json = serde_json::to_string(&TabOrigin::Sftp {
        name: "db".to_string(),
    })
    .expect("serialize");
    assert_eq!(json, r#"{"kind":"sftp","name":"db"}"#);

    let local: TabOrigin =
        serde_json::from_str(r#"{"kind":"local","profile":"ops"}"#).expect("parse");
    assert_eq!(
        local,
        TabOrigin::Local {
            profile: Some("ops".to_string())
        }
    );
}

#[test]
fn local_recovery_id_round_trips_without_changing_legacy_origins() {
    use openxterm::workspace_state::WorkspaceTerminal;
    let mut terminal: WorkspaceTerminal =
        serde_json::from_str(r#"{"id":1,"kind":"local","profile":null}"#).unwrap();
    assert_eq!(terminal.recovery_id, None);
    terminal.recovery_id = Some(u64::MAX);
    let encoded = serde_json::to_string(&terminal).unwrap();
    assert_eq!(
        serde_json::from_str::<WorkspaceTerminal>(&encoded).unwrap(),
        terminal
    );
}
