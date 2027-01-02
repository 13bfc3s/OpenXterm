use std::io;

use openxterm::controllers::command_palette::{build_menu_bar, MenuCommand};
use openxterm::controllers::file_transfer::{
    active_pane_origin, contextual_browser_matches, contextual_remote_session,
    has_remote_file_browser, remote_file_drop_session, remote_file_drop_target_session,
    FileBrowserProvenance,
};
use openxterm::controllers::settings_catalog::SettingsPage;
use openxterm::controllers::split_layout::SplitOrientation;
use openxterm::controllers::terminal_workspace::{
    session_pane_indices, split_direction_for_shortcut, workspace_tab_layout,
    TerminalWorkspaceController, WorkstationShortcut,
};
use openxterm::credentials::{CredentialSecret, CredentialStore, InMemoryCredentialStore};
use openxterm::embedded_terminal::key_to_bytes;
use openxterm::file_browser::{DirEntryInfo, FileBrowser, SftpFileSystem, SftpListingProvider};
use openxterm::native_window::{
    accepts_remote_file_drop, adjust_terminal_font_size, apply_terminal_font_size_shortcut,
    apply_terminal_font_size_shortcut_for_profile, apply_terminal_font_wheel_zoom,
    apply_ui_scale_zoom, bell_flash_alpha, bind_browser_operation_session,
    browser_operation_matches, chrome_palette_for, claim_clipboard_chords,
    contextual_sidebar_visible_for_drop, contrast_text_color, cwd_follow_target, directory_summary,
    drop_allowed, drop_zone, effective_session_color, entry_kind_label, entry_prompt,
    events_request_scroll_to_bottom, file_drop_action, file_entry_icon, font_size_after_wheel_zoom,
    gesture_prefs_save_deadline, gradient_stops, link_dialog_outcome, max_scroll_offset,
    menu_bar_ui, modified_label, new_folder_prompt, new_group_name, pane_size_for_split,
    pending_rename_due, pinned_new_tab_launcher_ui, prefs_save_is_due,
    quick_connect_sidebar_layout, quick_connect_ui, quick_launch_menu_sessions,
    raised_surface_shapes, remote_base_name, remote_child_path, remote_renamed_path,
    rename_stem_chars, reserved_tab_strip_width, resolve_ui_scheme, responsive_toolbar,
    responsive_toolbar_min_height, rounded_vertical_gradient, scroll_offset_after_arrow,
    scroll_offset_from_handle_drag, scroll_pinned_to_bottom, scrollbar_reveal, section_detail_text,
    section_window_size, select_sftp_browser_entry, session_context_actions, session_field_label,
    session_form_blocking_fields, session_form_name, session_kind_icon, session_row_click,
    session_wizard_heading, settings_page_icon, sftp_delete_target, sftp_prompt_operation,
    sftp_prompt_operations, sftp_tab_accessibility_label, sftp_tab_indicator, sftp_tab_title,
    should_apply_osc52_clipboard, should_focus_terminal_search, sidebar_rail_click,
    sidebar_width_to_persist, tab_accessibility_label, tab_indicator, tab_indicator_color,
    tab_indicator_label, tab_kind_badge, tab_kind_for_session, tab_kind_from_origin,
    tab_kind_label, tab_kind_session_kind, tab_label_text, tab_strip_label, tab_strip_reveal_due,
    tab_strip_scroll_area, terminal_grid_cols, terminal_input_events, terminal_scheme_cards,
    terminal_scrollbar_layout, terminal_status_summary, terminal_text_filename,
    toolbar_button_text, toolbar_extra_width, toolbar_labels, ui_scale_percent_label,
    ui_scale_wheel_factor, ui_theme_cards, ui_theme_dark_mode, validate_remote_name, visuals_for,
    visuals_for_scheme, wheel_travel, with_accent_override, workstation_shortcut, CredentialDraft,
    DropZone, NativeWorkstationModel, NetworkDiagnosticAction, NetworkDiagnosticDraft,
    QuickConnectAction, ResolvedUiScheme, SessionAction, SessionForm, SessionLaunch,
    SessionRowAction, SessionWizardStep, SftpOperationAction, SftpOperationDraft, SftpPane,
    SftpPromptAction, TabIndicator, TabKind, ToolbarLabels, BELL_FLASH_SECONDS,
    BUTTON_GRADIENT_STRENGTH, GRADIENT_STRENGTH, HOME_TAB_ACCESSIBLE_NAME,
    NEW_TAB_LAUNCHER_ACCESSIBLE_NAME, RENAME_CLICK_GRACE, TERMINAL_CARD_ANSI,
    TERMINAL_CARD_BACKGROUND, TERMINAL_CARD_FOREGROUND, TERMINAL_SCROLLBAR_ARROW,
    TERMINAL_SCROLLBAR_GUTTER, TERMINAL_SCROLLBAR_MIN_HANDLE,
};
use openxterm::session_store::SessionStore;
use openxterm::sessions::{AuthMethod, SessionKind};
use openxterm::sftp::{
    ConflictPolicy, FileOperationPlan, RemoteEntry, RemoteEntryKind, RemotePath, SftpBatchRunner,
    SftpConnectionPlan,
};
use openxterm::terminal_fonts::UI_ICON_GLYPHS;
use openxterm::ui_prefs::{
    ClipboardBindings, ClipboardChord, MousePaste, Osc52Policy, SidebarMode,
};
use openxterm::workspace_state::{
    TabOrigin, WorkspaceSplitOrientation, WorkspaceState, WorkspaceTabLayout,
};

fn model_with_temp_store(test_name: &str) -> NativeWorkstationModel {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-native-{test_name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = SessionStore::open(dir.join("sessions.json")).expect("open temp store");
    NativeWorkstationModel::with_store(store)
}

#[test]
fn ctrl_shift_t_opens_a_local_terminal_tab() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::T,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::OpenLocalTerminal),
    );
}

#[test]
fn alt_and_a_digit_selects_that_tab() {
    use eframe::egui::{Key, Modifiers};

    assert_eq!(
        workstation_shortcut(Key::Num1, Modifiers::ALT),
        Some(WorkstationShortcut::SelectTerminalTab(1)),
    );
    assert_eq!(
        workstation_shortcut(Key::Num9, Modifiers::ALT),
        Some(WorkstationShortcut::SelectTerminalTab(9)),
    );
    // Alt+0 is left to the shell: there is no tab zero to mean.
    assert_eq!(workstation_shortcut(Key::Num0, Modifiers::ALT), None);
    assert_eq!(workstation_shortcut(Key::Num1, Modifiers::NONE), None);
}

#[test]
fn ctrl_shift_w_closes_the_active_terminal_tab() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::W,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::CloseActiveTerminal),
    );
}

#[test]
fn ctrl_shift_d_splits_the_active_terminal_pane_to_the_right() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::D,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::SplitActiveTerminalPane),
    );
}

#[test]
fn ctrl_shift_e_splits_the_active_terminal_pane_down() {
    let shortcut = workstation_shortcut(
        eframe::egui::Key::E,
        eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
    );

    assert_eq!(
        shortcut,
        Some(WorkstationShortcut::SplitActiveTerminalPaneDown),
    );
    assert_eq!(
        shortcut.and_then(split_direction_for_shortcut),
        Some(SplitOrientation::Rows),
    );
}

#[test]
fn down_split_stacks_equal_height_panes_at_full_width() {
    assert_eq!(
        pane_size_for_split(SplitOrientation::Rows, eframe::egui::vec2(900.0, 600.0), 3,),
        eframe::egui::vec2(900.0, 200.0),
    );
}

#[test]
fn a_grid_divides_both_axes_at_once() {
    // Three panes are a 2x2 with the fourth cell blank, so each cell is half
    // the tab in both directions — smaller than either one-axis answer for the
    // same count, which is why the size has to ask the orientation.
    assert_eq!(
        pane_size_for_split(SplitOrientation::Grid, eframe::egui::vec2(900.0, 600.0), 3,),
        eframe::egui::vec2(450.0, 300.0),
    );
    // A lone pane in a grid is still a quarter of one: the grid has a 2x2
    // floor, so the other three cells are the blanks the feature asks for.
    assert_eq!(
        pane_size_for_split(SplitOrientation::Grid, eframe::egui::vec2(900.0, 600.0), 1,),
        eframe::egui::vec2(450.0, 300.0),
    );
}

#[test]
fn continuous_zoom_restarts_one_deferred_preferences_save() {
    let started = std::time::Instant::now();
    let first = gesture_prefs_save_deadline(started);
    let next_frame = started + std::time::Duration::from_millis(20);
    let restarted = gesture_prefs_save_deadline(next_frame);

    assert!(restarted > first);
    assert!(!prefs_save_is_due(restarted, next_frame));
    assert!(prefs_save_is_due(
        restarted,
        restarted + std::time::Duration::from_millis(1)
    ));
}
#[test]
fn ctrl_shift_right_focuses_the_next_terminal_pane() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::ArrowRight,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::NextTerminalPane),
    );
}

#[test]
fn ctrl_shift_left_focuses_the_previous_terminal_pane() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::ArrowLeft,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::PreviousTerminalPane),
    );
}

#[test]
fn ctrl_shift_f_focuses_terminal_scrollback_search() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::F,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::FocusTerminalSearch),
    );
}

#[test]
fn terminal_search_shortcut_requests_focus_for_an_active_terminal() {
    assert!(should_focus_terminal_search(
        WorkstationShortcut::FocusTerminalSearch,
        true,
    ));
}

#[test]
fn terminal_search_shortcut_does_not_request_focus_without_an_active_terminal() {
    assert!(!should_focus_terminal_search(
        WorkstationShortcut::FocusTerminalSearch,
        false,
    ));
}

#[test]
fn ctrl_plus_increases_terminal_font_size() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Plus, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::IncreaseTerminalFontSize),
    );
}

#[test]
fn ctrl_equals_also_increases_terminal_font_size() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Equals, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::IncreaseTerminalFontSize),
    );
}

#[test]
fn increase_font_size_steps_by_one_point() {
    assert_eq!(
        adjust_terminal_font_size(14.0, WorkstationShortcut::IncreaseTerminalFontSize),
        15.0,
    );
}

#[test]
fn increase_font_size_stops_at_maximum() {
    assert_eq!(
        adjust_terminal_font_size(32.0, WorkstationShortcut::IncreaseTerminalFontSize),
        32.0,
    );
}

#[test]
fn ctrl_minus_decreases_terminal_font_size() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Minus, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::DecreaseTerminalFontSize),
    );
}

#[test]
fn decrease_font_size_steps_by_one_point() {
    assert_eq!(
        adjust_terminal_font_size(14.0, WorkstationShortcut::DecreaseTerminalFontSize),
        13.0,
    );
}

#[test]
fn decrease_font_size_stops_at_minimum() {
    assert_eq!(
        adjust_terminal_font_size(8.0, WorkstationShortcut::DecreaseTerminalFontSize),
        8.0,
    );
}

#[test]
fn font_size_shortcut_updates_global_preferences() {
    let mut prefs = openxterm::ui_prefs::UiPrefs::default();

    assert!(apply_terminal_font_size_shortcut(
        &mut prefs,
        WorkstationShortcut::IncreaseTerminalFontSize,
    ));
    assert_eq!(prefs.font_size, 15.0);
}

#[test]
fn ctrl_zero_resets_the_terminal_font_size() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Num0, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::ResetTerminalFontSize),
    );
    assert_eq!(
        adjust_terminal_font_size(23.0, WorkstationShortcut::ResetTerminalFontSize),
        openxterm::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE,
    );

    // Already at the default: nothing changes, nothing to persist.
    let mut prefs = openxterm::ui_prefs::UiPrefs::default();
    assert!(!apply_terminal_font_size_shortcut(
        &mut prefs,
        WorkstationShortcut::ResetTerminalFontSize,
    ));
}

#[test]
fn ctrl_zero_clears_the_active_profiles_font_override() {
    let mut prefs = openxterm::ui_prefs::UiPrefs {
        font_size: 16.0,
        terminal_profiles: vec![openxterm::ui_prefs::TerminalProfileConfig {
            name: "build".to_string(),
            font_size: Some(24.0),
            ..Default::default()
        }],
        ..Default::default()
    };

    assert!(apply_terminal_font_size_shortcut_for_profile(
        &mut prefs,
        Some("build"),
        WorkstationShortcut::ResetTerminalFontSize,
    ));
    assert_eq!(
        prefs.terminal_profiles[0].font_size,
        Some(openxterm::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE)
    );
    assert_eq!(prefs.font_size, 16.0);
}

#[test]
fn wheel_zoom_scales_the_font_multiplicatively_within_bounds() {
    assert_eq!(font_size_after_wheel_zoom(14.0, 1.25), 17.5);
    assert_eq!(font_size_after_wheel_zoom(30.0, 2.0), 32.0);
    assert_eq!(font_size_after_wheel_zoom(9.0, 0.5), 8.0);
    // Degenerate factors leave the size alone.
    assert_eq!(font_size_after_wheel_zoom(14.0, f32::NAN), 14.0);
    assert_eq!(font_size_after_wheel_zoom(14.0, 0.0), 14.0);
    assert_eq!(font_size_after_wheel_zoom(14.0, -2.0), 14.0);
    // An out-of-range stored size is normalized first.
    assert_eq!(font_size_after_wheel_zoom(100.0, 1.0), 32.0);
}

#[test]
fn wheel_zoom_targets_the_profile_override_when_the_tab_has_one() {
    let mut prefs = openxterm::ui_prefs::UiPrefs::default();
    prefs
        .terminal_profiles
        .push(openxterm::ui_prefs::TerminalProfileConfig {
            name: "big".to_string(),
            font_size: Some(20.0),
            ..Default::default()
        });

    assert!(apply_terminal_font_wheel_zoom(&mut prefs, Some("big"), 1.5));
    assert_eq!(prefs.profile("big").unwrap().font_size, Some(30.0));
    assert_eq!(
        prefs.font_size,
        openxterm::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE,
        "the global size must not move when a profile override is zoomed",
    );

    // A profile without an override inherits the global size, so the
    // global preference is what zooms.
    prefs.terminal_profiles[0].font_size = None;
    assert!(apply_terminal_font_wheel_zoom(&mut prefs, Some("big"), 2.0));
    assert_eq!(prefs.font_size, 28.0);

    // Unknown profile names also fall back to the global size.
    assert!(apply_terminal_font_wheel_zoom(
        &mut prefs,
        Some("gone"),
        0.5
    ));
    assert_eq!(prefs.font_size, 14.0);

    // Report no change when the zoom is fully absorbed by the clamp.
    prefs.font_size = 32.0;
    assert!(!apply_terminal_font_wheel_zoom(&mut prefs, None, 1.5));
}

#[test]
fn ui_scale_wheel_needs_ctrl_shift_wheel_events() {
    use eframe::egui::{vec2, Event, Modifiers, MouseWheelUnit, TouchPhase};

    let wheel = |modifiers: Modifiers| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        phase: TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers,
    };

    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let factor = ui_scale_wheel_factor(&[wheel(ctrl_shift)]);
    assert!((factor - (40.0f32 / 200.0).exp()).abs() < 1e-5);

    // Ctrl alone is the terminal font gesture; Shift alone is horizontal
    // scrolling; a bare wheel scrolls. None of them may touch UI scale.
    assert_eq!(ui_scale_wheel_factor(&[wheel(Modifiers::CTRL)]), 1.0);
    assert_eq!(ui_scale_wheel_factor(&[wheel(Modifiers::SHIFT)]), 1.0);
    assert_eq!(ui_scale_wheel_factor(&[wheel(Modifiers::NONE)]), 1.0);

    // Successive notches multiply; a shifted wheel reported as
    // horizontal motion still counts.
    let horizontal = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(1.0, 0.0),
        phase: TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: ctrl_shift,
    };
    let combined = ui_scale_wheel_factor(&[wheel(ctrl_shift), horizontal]);
    assert!((combined - (80.0f32 / 200.0).exp()).abs() < 1e-5);
}

/// The wheel moves a terminal by whole lines, so its travel is read as it came
/// and not as egui smooths it: all of it at once, and none in later frames.
#[test]
fn the_wheel_moves_a_terminal_by_what_was_turned() {
    use eframe::egui::{vec2, Event, Modifiers, MouseWheelUnit, TouchPhase};

    let context = eframe::egui::Context::default();
    let travel = |events: Vec<(MouseWheelUnit, f32, f32, Modifiers)>| {
        let mut input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        for (unit, x, y, modifiers) in events {
            input.events.push(Event::MouseWheel {
                unit,
                delta: vec2(x, y),
                phase: TouchPhase::Move,
                source: eframe::egui::MouseWheelSource::Unknown,
                modifiers,
            });
        }
        let mut travel = f32::NAN;
        context
            .run_ui(input, |ui| travel = ui.input(wheel_travel))
            .textures_delta
            .clear();
        travel
    };
    let (line, point, page) = (
        MouseWheelUnit::Line,
        MouseWheelUnit::Point,
        MouseWheelUnit::Page,
    );
    let none = Modifiers::NONE;

    assert_eq!(travel(vec![(line, 0.0, 1.0, none)]), 40.0);
    assert_eq!(travel(vec![]), 0.0, "nothing is left for the next frame");
    assert_eq!(travel(vec![(line, 0.0, -1.0, none); 3]), -120.0);
    assert_eq!(travel(vec![(point, 0.0, 7.5, none)]), 7.5);
    assert_eq!(travel(vec![(page, 0.0, 1.0, none)]), 600.0);
    // Sideways travel is not for the terminal, with Shift or by itself.
    assert_eq!(travel(vec![(line, 0.0, 1.0, Modifiers::SHIFT)]), 0.0);
    assert_eq!(travel(vec![(line, 1.0, 0.0, none)]), 0.0);
    // Some desktops turn the wheel sideways while Alt is held.
    assert_eq!(travel(vec![(line, 1.0, 0.0, Modifiers::ALT)]), 40.0);
}

#[test]
fn ui_scale_zoom_clamps_and_snaps_to_whole_percents() {
    assert_eq!(apply_ui_scale_zoom(1.0, 1.5), 1.5);
    assert_eq!(apply_ui_scale_zoom(1.0, 10.0), 2.0);
    assert_eq!(apply_ui_scale_zoom(1.0, 0.01), 0.5);
    assert_eq!(apply_ui_scale_zoom(1.0, f32::NAN), 1.0);
    // A corrupt stored scale is normalized to 100% before zooming.
    assert_eq!(apply_ui_scale_zoom(f32::NAN, 1.5), 1.5);
    // 1.0 * 1.234 = 1.234 -> snapped to 123%.
    assert_eq!(apply_ui_scale_zoom(1.0, 1.234), 1.23);
}

#[test]
fn f11_toggles_fullscreen_without_stealing_modified_f11() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::F11, eframe::egui::Modifiers::NONE),
        Some(WorkstationShortcut::ToggleFullscreen),
    );
    // A modified F11 stays available to terminal applications.
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::F11, eframe::egui::Modifiers::CTRL),
        None,
    );
}

#[test]
fn ctrl_shift_b_toggles_the_contextual_sidebar() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::B,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::ToggleSidebar),
    );
}

#[test]
fn ctrl_comma_opens_settings() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Comma, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::OpenSettings),
    );
}

/// The keyboard-only way into Remote files; plain Ctrl+O stays the
/// terminal's (`^O`).
#[test]
fn ctrl_shift_o_takes_the_keyboard_to_remote_files() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::O,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::FocusRemoteFiles),
    );
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::O, eframe::egui::Modifiers::CTRL),
        None
    );
}

#[test]
fn ctrl_shift_z_toggles_the_maximized_pane() {
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::Z,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::ToggleMaximizedPane),
    );
}

#[test]
fn ctrl_shift_q_quits_but_plain_ctrl_q_reaches_the_terminal() {
    // Ctrl+Q is XON to a shell; only the shifted chord belongs to the window.
    assert_eq!(
        workstation_shortcut(
            eframe::egui::Key::Q,
            eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT,
        ),
        Some(WorkstationShortcut::Quit),
    );
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Q, eframe::egui::Modifiers::CTRL),
        None
    );
}

#[test]
fn every_listened_chord_does_something_and_every_shortcut_is_listened_for() {
    use openxterm::native_window::WORKSTATION_CHORDS;

    for (key, modifiers) in WORKSTATION_CHORDS {
        assert!(
            workstation_shortcut(key, modifiers).is_some(),
            "{key:?} {modifiers:?} is listened for but does nothing"
        );
    }
    // The other direction: try every key under every modifier set the
    // shortcuts use, and any chord that maps to an action must be listed.
    let ctrl_shift = eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT;
    for modifiers in [
        eframe::egui::Modifiers::NONE,
        eframe::egui::Modifiers::CTRL,
        eframe::egui::Modifiers::ALT,
        ctrl_shift,
    ] {
        for key in eframe::egui::Key::ALL {
            if workstation_shortcut(*key, modifiers).is_some() {
                assert!(
                    WORKSTATION_CHORDS.contains(&(*key, modifiers)),
                    "{key:?} {modifiers:?} has an action but is never read from the keyboard"
                );
            }
        }
    }
}

#[test]
fn tab_labels_append_the_pane_count_when_split() {
    assert_eq!(tab_label_text("bash", 1), "bash");
    assert_eq!(tab_label_text("bash", 3), "bash (3)");
}

#[test]
fn ctrl_shift_page_keys_move_the_active_tab() {
    let ctrl_shift = eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT;
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageUp, ctrl_shift),
        Some(WorkstationShortcut::MoveTerminalTabLeft),
    );
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageDown, ctrl_shift),
        Some(WorkstationShortcut::MoveTerminalTabRight),
    );
}

#[test]
fn plain_ctrl_page_keys_navigate_while_shifted_ones_move() {
    // Ctrl+PageUp/PageDown change which session tab is active; adding
    // Shift moves the tab instead. The two must never collide.
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageDown, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::NextTerminalTab),
    );
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageUp, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::PreviousTerminalTab),
    );
    let ctrl_shift = eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT;
    assert_ne!(
        workstation_shortcut(eframe::egui::Key::PageDown, ctrl_shift),
        workstation_shortcut(eframe::egui::Key::PageDown, eframe::egui::Modifiers::CTRL),
    );
}

#[test]
fn pinned_launcher_does_not_advance_the_tab_row_cursor() {
    let ctx = eframe::egui::Context::default();
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(500.0, 40.0),
        )),
        ..Default::default()
    };
    let mut geometry = None;
    ctx.run_ui(input, |ui| {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                let available = ui.available_rect_before_wrap();
                let size = ui.spacing().interact_size;
                let launcher_rect = eframe::egui::Rect::from_min_size(
                    eframe::egui::pos2(available.right() - size.x, available.top()),
                    size,
                );
                let before = ui.next_widget_position();
                let mut launcher_ui = pinned_new_tab_launcher_ui(ui, launcher_rect);
                let launcher = launcher_ui.button("+").rect;
                assert_eq!(ui.next_widget_position(), before);

                let strip_width = reserved_tab_strip_width(
                    available.width(),
                    size.x,
                    ui.spacing().item_spacing.x,
                );
                let tab_rect = eframe::egui::Rect::from_min_size(
                    available.min,
                    eframe::egui::vec2(strip_width, available.height()),
                );
                ui.set_clip_rect(ui.clip_rect().intersect(tab_rect));
                let tab = ui.button("Workspace").rect;
                geometry = Some((launcher, tab, tab_rect));
            });
        });
    })
    .textures_delta
    .clear();
    let (launcher, tab, tab_rect) = geometry.expect("tab-row geometry");
    assert!(tab.intersects(tab_rect));
    assert!(tab.max.x <= launcher.min.x);
}

/// Lay out a 500-point-wide panel whose tab row holds `tabs` buttons inside a
/// 300-point strip, and report the strip's overflow flag plus the width the
/// panel had left for the content below the row.
fn overflowing_strip_geometry(tabs: usize) -> (bool, f32, f32) {
    let ctx = eframe::egui::Context::default();
    let screen = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        eframe::egui::vec2(500.0, 300.0),
    );
    let mut result = None;
    // Two frames: the scroll area measures its content on the first.
    for _ in 0..2 {
        let input = eframe::egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let panel_width = ui.available_width();
                let output = ui
                    .horizontal(|ui| {
                        tab_strip_scroll_area(ui, 300.0, |ui| {
                            for index in 0..tabs {
                                let _ = ui.button(format!("user@host:~ tab {index}"));
                            }
                        })
                    })
                    .inner;
                // What a terminal pane under the strip would be offered.
                result = Some((output.overflowing, panel_width, ui.available_width()));
            });
        })
        .textures_delta
        .clear();
    }
    result.expect("strip geometry")
}

#[test]
fn an_overflowing_tab_strip_scrolls_instead_of_widening_its_panel() {
    let (overflowing, panel_width, below) = overflowing_strip_geometry(30);
    assert!(overflowing, "thirty tabs cannot fit in 300 points");
    // Before the fix the row grew to the width of every tab, and the pane
    // below inherited it: a terminal got columns that were off-screen.
    assert!(
        below <= panel_width,
        "content below the strip was offered {below} of a {panel_width}-point panel"
    );
}

#[test]
fn revealing_the_last_tab_scrolls_it_fully_into_the_strip() {
    let ctx = eframe::egui::Context::default();
    let screen = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        eframe::egui::vec2(500.0, 300.0),
    );
    let mut last = None;
    let mut strip = None;
    for frame in 0..30 {
        let input = eframe::egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(frame) / 10.0),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let left = ui.next_widget_position().x;
                    strip = Some((left, left + 300.0));
                    // The 30th tab opens on frame 5 with no title yet, and its
                    // shell reports one on frame 8 - the tab grows. The gate the
                    // app uses is keyed on the tab count and the selected label.
                    let tabs = if frame < 5 { 29 } else { 30 };
                    let title = if frame < 8 {
                        "~"
                    } else {
                        "user@host:~/src/openxterm"
                    };
                    let reveal = tab_strip_reveal_due(ui, (tabs, title));
                    tab_strip_scroll_area(ui, 300.0, |ui| {
                        for index in 0..tabs {
                            let label = if index + 1 == tabs {
                                title
                            } else {
                                "user@host:~"
                            };
                            let response = ui.button(format!("{label} tab {index}"));
                            if index + 1 == tabs {
                                if reveal {
                                    response.scroll_to_me(None);
                                }
                                last = Some(response.rect);
                            }
                        }
                    });
                });
            });
        })
        .textures_delta
        .clear();
    }
    let (left, right) = strip.expect("strip bounds");
    let last = last.expect("last tab");
    assert!(
        last.min.x >= left - 0.5 && last.max.x <= right + 0.5,
        "last tab spans {:?}..{:?}, strip is {left}..{right}",
        last.min.x,
        last.max.x
    );
}

#[test]
fn a_tab_strip_that_fits_reports_no_overflow() {
    let (overflowing, panel_width, below) = overflowing_strip_geometry(2);
    assert!(!overflowing);
    assert!(below <= panel_width);
}

#[test]
fn tab_strip_reserves_a_visible_launcher_at_every_width() {
    assert_eq!(reserved_tab_strip_width(900.0, 24.0, 8.0), 868.0);
    assert_eq!(reserved_tab_strip_width(28.0, 24.0, 8.0), 0.0);
    assert_eq!(
        NEW_TAB_LAUNCHER_ACCESSIBLE_NAME,
        "Open new terminal or session"
    );
}

#[test]
fn quick_launch_menu_caps_sessions_and_flags_overflow() {
    let names: Vec<String> = (0..12).map(|i| format!("session-{i}")).collect();

    // More sessions than the limit: show the first `limit`, flag overflow.
    let (visible, overflow) = quick_launch_menu_sessions(&names, 8);
    assert_eq!(visible.len(), 8);
    assert_eq!(visible[0], "session-0");
    assert!(overflow);

    // At or under the limit: show them all, no overflow entry.
    let (visible, overflow) = quick_launch_menu_sessions(&names[..8], 8);
    assert_eq!(visible.len(), 8);
    assert!(!overflow);
    let (visible, overflow) = quick_launch_menu_sessions(&names[..3], 8);
    assert_eq!(visible.len(), 3);
    assert!(!overflow);

    // No sessions: nothing to show, no overflow.
    let empty: Vec<String> = Vec::new();
    let (visible, overflow) = quick_launch_menu_sessions(&empty, 8);
    assert!(visible.is_empty());
    assert!(!overflow);
}

#[test]
fn tab_indicator_ranks_exit_over_activity_and_hides_activity_when_active() {
    // An exited pane always wins.
    assert_eq!(tab_indicator(true, true, false), TabIndicator::Exited);
    assert_eq!(tab_indicator(true, false, true), TabIndicator::Exited);
    // Unseen output only matters on background tabs.
    assert_eq!(tab_indicator(false, true, false), TabIndicator::Activity);
    assert_eq!(tab_indicator(false, true, true), TabIndicator::Running);
    assert_eq!(tab_indicator(false, false, false), TabIndicator::Running);
}

#[test]
fn tab_indicator_states_have_distinct_colors_and_labels() {
    let states = [
        TabIndicator::Running,
        TabIndicator::Activity,
        TabIndicator::Exited,
    ];
    for (i, a) in states.iter().enumerate() {
        for b in states.iter().skip(i + 1) {
            assert_ne!(tab_indicator_color(*a), tab_indicator_color(*b));
            assert_ne!(tab_indicator_label(*a), tab_indicator_label(*b));
        }
    }
    assert_eq!(tab_indicator_label(TabIndicator::Exited), "process exited");
}

#[test]
fn a_tab_is_iconed_with_the_same_glyph_as_its_session_row() {
    // The badge used to be a text tag (`ssh`, `sftp`, `$`). It is now the
    // protocol's icon, and it comes from `session_kind_icon` rather than from
    // a table of its own, so a tab and that session's sidebar row cannot drift
    // apart. Asserting against `session_kind_icon` rather than a literal
    // codepoint is the point of the test: it pins the *sharing*, not the glyph.
    let local = TabOrigin::Local { profile: None };
    let session = TabOrigin::Session {
        name: "prod".to_string(),
    };
    let sftp = TabOrigin::Sftp {
        name: "prod".to_string(),
    };
    assert_eq!(
        tab_kind_badge(tab_kind_from_origin(Some(&local), None)).0,
        session_kind_icon(SessionKind::Local)
    );
    assert_eq!(
        tab_kind_badge(tab_kind_from_origin(Some(&session), Some(SessionKind::Ssh))).0,
        session_kind_icon(SessionKind::Ssh),
    );
    assert_eq!(
        tab_kind_badge(tab_kind_from_origin(Some(&sftp), None)).0,
        session_kind_icon(SessionKind::Sftp),
    );
    // An unattributed terminal reads as a local shell, which is what it is.
    assert_eq!(
        tab_kind_badge(TabKind::Terminal).0,
        session_kind_icon(SessionKind::Local)
    );

    assert_eq!(tab_kind_label(TabKind::Local), "local shell");
    assert_eq!(tab_kind_label(TabKind::Ssh), "SSH session");
    assert_eq!(tab_kind_label(TabKind::Terminal), "terminal");
}

#[test]
fn a_saved_session_tab_shows_its_own_protocol_not_sshs() {
    // Every kind that reaches a terminal used to be badged `ssh`, because
    // `TabOrigin::Session` carries only a name. The profile's kind is now
    // looked up and passed in, so telnet, rlogin, a raw socket and a serial
    // console each carry their own icon.
    let session = TabOrigin::Session {
        name: "kit".to_string(),
    };
    for kind in [
        SessionKind::Ssh,
        SessionKind::Telnet,
        SessionKind::Rsh,
        SessionKind::RawSocket,
        SessionKind::Serial,
        SessionKind::Local,
    ] {
        assert_eq!(
            tab_kind_badge(tab_kind_from_origin(Some(&session), Some(kind))).0,
            session_kind_icon(kind),
            "a {kind:?} session must be badged with its own icon"
        );
    }

    // VNC and RDP hand off to an external viewer and never own a tab, so they
    // have no tab identity to offer rather than a misleading one.
    assert_eq!(tab_kind_for_session(SessionKind::Vnc), None);
    assert_eq!(tab_kind_for_session(SessionKind::Rdp), None);

    // A session that has since been deleted still has to draw as something.
    assert_eq!(
        tab_kind_from_origin(Some(&session), None),
        TabKind::Ssh,
        "an unknown session falls back to SSH, which every saved session was \
         before typed sessions existed"
    );
}

#[test]
fn every_tab_kind_has_a_distinct_icon_and_color() {
    // Two protocols that draw identically defeat the point of the badge.
    let kinds = [
        TabKind::Local,
        TabKind::Ssh,
        TabKind::Sftp,
        TabKind::Telnet,
        TabKind::Rsh,
        TabKind::RawSocket,
        TabKind::Serial,
    ];
    let mut glyphs: Vec<&str> = kinds.iter().map(|kind| tab_kind_badge(*kind).0).collect();
    let total = glyphs.len();
    glyphs.sort_unstable();
    glyphs.dedup();
    assert_eq!(glyphs.len(), total, "tab kind icons must be distinct");

    let mut colors: Vec<[u8; 4]> = kinds
        .iter()
        .map(|kind| tab_kind_badge(*kind).1.to_array())
        .collect();
    let total = colors.len();
    colors.sort_unstable();
    colors.dedup();
    assert_eq!(colors.len(), total, "tab kind colors must be distinct");
}

#[test]
fn the_two_tab_kind_mappings_are_inverses() {
    // `tab_kind_for_session` and `tab_kind_session_kind` are a pair, and the
    // glyph a tab shows depends on them agreeing. Adding a TabKind variant and
    // wiring only one direction would silently badge it as something else.
    for kind in SessionKind::ALL {
        match tab_kind_for_session(kind) {
            Some(tab) => assert_eq!(
                tab_kind_session_kind(tab),
                kind,
                "{kind:?} must map back to itself"
            ),
            // Only the two that hand off to an external viewer own no tab.
            None => assert!(
                matches!(kind, SessionKind::Vnc | SessionKind::Rdp),
                "{kind:?} reaches a terminal, so it needs a tab identity"
            ),
        }
    }
}

#[test]
fn runtime_tab_kind_survives_restore_origin_invalidation() {
    let mut origin = Some(TabOrigin::Session {
        name: "prod".to_string(),
    });
    let kind = tab_kind_from_origin(origin.as_ref(), Some(SessionKind::Ssh));
    origin = None;

    assert!(origin.is_none());
    assert_eq!(kind, TabKind::Ssh);
    assert_eq!(tab_kind_badge(kind).0, session_kind_icon(SessionKind::Ssh));
}

#[test]
fn the_sftp_tab_is_named_after_the_connection_it_is_browsing() {
    // The tab was an anonymous folder glyph, which left no way to tell which
    // machine's files were on the remote side.
    assert_eq!(sftp_tab_title(Some("prod"), Some("10.0.0.4")), "prod");

    // "or IP if connection name was not provided": the host answers when there
    // is no name to show.
    assert_eq!(sftp_tab_title(None, Some("10.0.0.4")), "10.0.0.4");
    assert_eq!(sftp_tab_title(Some("   "), Some("10.0.0.4")), "10.0.0.4");

    // The ribbon's SFTP button and the "SFTP Browser" section both open the
    // workspace with nothing bound, and the local pane works on its own, so
    // the unbound tab still needs something truthful to say.
    assert_eq!(sftp_tab_title(None, None), "Files");
    assert_eq!(sftp_tab_title(Some(""), Some("")), "Files");
}

#[test]
fn the_sftp_tab_is_announced_as_a_browser_not_a_shell() {
    // `tab_kind_label(TabKind::Sftp)` is "SFTP terminal", which is the pane you
    // get from running `sftp` in a terminal. Announcing the two-pane file
    // browser that way would tell a screen-reader user the wrong thing about
    // what is on screen.
    assert_eq!(
        sftp_tab_accessibility_label(TabIndicator::Running, "prod"),
        "SFTP browser · running · prod"
    );
    assert_ne!(
        sftp_tab_accessibility_label(TabIndicator::Running, "prod"),
        tab_accessibility_label(TabKind::Sftp, TabIndicator::Running, "prod")
    );
}

#[test]
fn the_sftp_tab_dot_reports_the_remote_side() {
    // A failed listing is as dead as an exited pane; one in flight is the
    // amber that unseen output gets; idle or local-only is not a fault.
    assert_eq!(
        sftp_tab_indicator(false, true),
        TabIndicator::Exited,
        "a failed listing must read as broken"
    );
    assert_eq!(
        sftp_tab_indicator(true, true),
        TabIndicator::Exited,
        "a failure outranks a retry already in flight"
    );
    assert_eq!(sftp_tab_indicator(true, false), TabIndicator::Activity);
    assert_eq!(sftp_tab_indicator(false, false), TabIndicator::Running);
}

#[test]
fn tab_accessibility_text_names_protocol_status_and_title() {
    assert_eq!(
        tab_accessibility_label(TabKind::Ssh, TabIndicator::Activity, "prod"),
        "SSH session · new output · prod"
    );
}

#[test]
fn workstation_toolbar_keeps_fullscreen_visible_at_narrow_scaled_width() {
    let ctx = eframe::egui::Context::default();
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(450.0, 220.0),
        )),
        ..Default::default()
    };
    let mut geometry = None;
    let mut broadcast = false;
    ctx.run_ui(input, |ui| {
        eframe::egui::Panel::top("responsive-toolbar-test")
            .min_size(responsive_toolbar_min_height(450.0))
            .show(ui, |ui| {
                responsive_toolbar(ui, |ui| {
                    ui.heading(eframe::egui::RichText::new("OpenXterm").strong());
                    ui.separator();
                    let _ = ui.button("New session");
                    let _ = ui.button("Local terminal");
                    let _ = ui.button("SFTP");
                    let _ = ui.button("Network tools");
                    let _ = ui.button("Settings");
                    ui.separator();
                    ui.menu_button("Split", |_| {});
                    ui.toggle_value(&mut broadcast, "multi-broadcast");
                    let fullscreen = ui.button("Fullscreen").rect;
                    geometry = Some((fullscreen, ui.clip_rect()));
                });
            });
    })
    .textures_delta
    .clear();
    let (fullscreen, clip) = geometry.expect("toolbar geometry");
    assert!(
        fullscreen.intersects(clip),
        "fullscreen={fullscreen:?}, clip={clip:?}"
    );
    assert!(fullscreen.max.x <= clip.max.x);
}

#[test]
fn system_ui_theme_resolves_immediately_from_the_platform_theme() {
    assert!(!ui_theme_dark_mode(
        openxterm::ui_prefs::UiTheme::System,
        Some(eframe::egui::Theme::Light),
    ));
    assert!(ui_theme_dark_mode(
        openxterm::ui_prefs::UiTheme::System,
        Some(eframe::egui::Theme::Dark),
    ));
    assert!(!ui_theme_dark_mode(
        openxterm::ui_prefs::UiTheme::Light,
        Some(eframe::egui::Theme::Dark),
    ));
    // A named dark scheme ignores the desktop preference.
    assert!(ui_theme_dark_mode(
        openxterm::ui_prefs::UiTheme::SlateDark,
        Some(eframe::egui::Theme::Light),
    ));
}

#[test]
fn named_ui_schemes_produce_distinct_chrome_colors() {
    use openxterm::ui_prefs::UiTheme;

    // System follows the resolved desktop mode and matches egui's stock
    // palettes, so switching to it is a true reset.
    assert_eq!(
        visuals_for(UiTheme::System, true).window_fill,
        eframe::egui::Visuals::dark().window_fill,
    );
    assert_eq!(
        visuals_for(UiTheme::System, false).window_fill,
        eframe::egui::Visuals::light().window_fill,
    );

    // Each scheme repaints the window and panel fills, so the chrome visibly
    // changes. Derived from ALL rather than listed out, so a newly added
    // palette is covered the moment it exists.
    let named: Vec<UiTheme> = UiTheme::ALL
        .into_iter()
        .filter(|theme| !matches!(theme, UiTheme::System | UiTheme::Dark | UiTheme::Light))
        .collect();
    let fills: Vec<_> = named
        .iter()
        .map(|t| visuals_for(*t, true).window_fill)
        .collect();
    for (i, a) in fills.iter().enumerate() {
        // Distinct from egui's stock windows and from each other.
        assert_ne!(
            *a,
            eframe::egui::Visuals::dark().window_fill,
            "{:?}",
            named[i]
        );
        assert_ne!(
            *a,
            eframe::egui::Visuals::light().window_fill,
            "{:?}",
            named[i]
        );
        for (j, b) in fills.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "{:?} and {:?}", named[i], named[j]);
        }
    }

    // A palette's own dark/light flag must agree with what the enum reports,
    // since the two are set in different files and only the enum's answer
    // reaches the gradient and system-theme logic.
    for theme in UiTheme::ALL
        .into_iter()
        .filter(|theme| !matches!(theme, UiTheme::System | UiTheme::Dark | UiTheme::Light))
    {
        let visuals = visuals_for(theme, true);
        assert_eq!(visuals.dark_mode, theme.is_dark(), "{theme:?}");
        assert!(visuals.override_text_color.is_some(), "{theme:?}");
    }

    // In the Legacy Look a scheme's page is the window, and its panels are a
    // step off that.
    let slate = visuals_for(UiTheme::SlateDark, true);
    let scheme = openxterm::color_schemes::scheme_of(UiTheme::SlateDark).expect("a scheme");
    let [r, g, b] = scheme.page;
    assert_eq!(slate.window_fill, eframe::egui::Color32::from_rgb(r, g, b));
    assert_ne!(slate.panel_fill, slate.window_fill);
}

#[test]
fn a_schemes_surfaces_step_away_from_its_page() {
    use openxterm::ui_prefs::{UiTheme, UiThemeGroup};

    let luma = |color: eframe::egui::Color32| {
        0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b())
    };
    for theme in UiTheme::ALL {
        if theme.group() == UiThemeGroup::Standard {
            continue;
        }
        let visuals = visuals_for(theme, true);
        // A ramp in whichever direction the scheme runs.
        let window = luma(visuals.window_fill);
        let panel = luma(visuals.panel_fill);
        let widget = luma(visuals.widgets.inactive.weak_bg_fill);
        let hovered = luma(visuals.widgets.hovered.weak_bg_fill);
        let separated = if theme.is_dark() {
            panel > window && widget > panel && hovered > widget
        } else {
            panel < window && widget < panel && hovered < widget
        };
        assert!(
            separated,
            "{theme:?} surfaces do not separate: window {window}, panel {panel}, \
             widget {widget}, hovered {hovered}"
        );
    }
}

#[test]
fn the_dark_palettes_span_warm_and_cool() {
    use openxterm::ui_prefs::UiTheme;

    // The complaint this guards: a picker full of dark themes that all read as
    // the same blue-gray. Warmth is red versus blue, measured on the idle widget
    // fill rather than the panel - it is the lightest of the greys, so its hue
    // is where a palette's temperature actually shows. The surfaces are near
    // grey on purpose, so the limits are low; how different two schemes look as
    // a whole is measured in tests/color_schemes.rs.
    let warmth = |theme: UiTheme| {
        let fill = visuals_for(theme, true).widgets.inactive.weak_bg_fill;
        fill.r() as i32 - fill.b() as i32
    };
    // Only the named palettes: System/Dark/Light are egui's own and neutral by
    // design, so they are not the set's job to make interesting.
    let named: Vec<UiTheme> = UiTheme::ALL
        .into_iter()
        .filter(|theme| {
            theme.is_dark() && !matches!(theme, UiTheme::System | UiTheme::Dark | UiTheme::Light)
        })
        .collect();
    let warmest = named.iter().copied().max_by_key(|t| warmth(*t)).unwrap();
    let coolest = named.iter().copied().min_by_key(|t| warmth(*t)).unwrap();
    assert!(
        warmth(warmest) >= 12,
        "no dark palette is meaningfully warm; warmest is {warmest:?} at {}",
        warmth(warmest)
    );
    assert!(
        warmth(coolest) <= -12,
        "no dark palette is meaningfully cool; coolest is {coolest:?} at {}",
        warmth(coolest)
    );
}

#[test]
fn link_dialog_outcome_opens_only_on_follow_and_gates_the_warning() {
    // Follow without the checkbox: open, keep warning.
    assert_eq!(link_dialog_outcome(true, false), (true, true));
    // Follow with "don't ask again": open, stop warning.
    assert_eq!(link_dialog_outcome(true, true), (true, false));
    // Cancel: never open; the preference is left unchanged (keep warning)
    // even if the box was ticked, since the user did not proceed.
    assert_eq!(link_dialog_outcome(false, false), (false, true));
    assert_eq!(link_dialog_outcome(false, true), (false, true));
}

#[test]
fn osc52_clipboard_requires_explicit_active_pane_policy() {
    assert!(!should_apply_osc52_clipboard(
        Osc52Policy::Disabled,
        true,
        true,
    ));
    assert!(!should_apply_osc52_clipboard(
        Osc52Policy::ActivePane,
        false,
        true,
    ));
    assert!(!should_apply_osc52_clipboard(
        Osc52Policy::ActivePane,
        true,
        false,
    ));
    assert!(should_apply_osc52_clipboard(
        Osc52Policy::ActivePane,
        true,
        true,
    ));
}

#[test]
fn osc52_parser_authorization_is_restored_after_pointer_focus_changes() {
    // The frame loop closes the window, draws the central panel (where a
    // click moves pointer focus), then reopens it for the final focus.
    let frame = include_str!("../src/native_window/app_frame.rs");
    let central = include_str!("../src/native_window/app_central.rs");
    let disable = frame
        .find("self.sync_osc52_authorization(false);")
        .expect("frame start must close OSC 52 authorization");
    let draw = frame
        .find("self.show_central_panel(")
        .expect("the frame must draw the central panel");
    let enable = frame
        .find("self.sync_osc52_authorization(true);")
        .expect("frame end must restore OSC 52 authorization");
    assert!(
        central.contains("} else if let Some(tab) = select_tab {"),
        "tab clicks must remain explicit in the central panel"
    );

    assert!(disable < draw);
    assert!(
        draw < enable,
        "OSC 52 authorization must use final pointer-updated focus"
    );
}

#[test]
fn bell_flash_alpha_fades_from_full_to_zero_only_when_visual() {
    use openxterm::ui_prefs::TerminalBell;

    // Off never flashes, regardless of timing.
    assert_eq!(bell_flash_alpha(TerminalBell::Off, 0.0), 0.0);
    assert_eq!(
        bell_flash_alpha(TerminalBell::Off, BELL_FLASH_SECONDS / 2.0),
        0.0
    );

    // The border bell never covers the terminal.
    assert_eq!(bell_flash_alpha(TerminalBell::Border, 0.0), 0.0);

    // Visual: full at the ring, fading linearly to zero across the window.
    assert_eq!(bell_flash_alpha(TerminalBell::Visual, 0.0), 1.0);
    let half = bell_flash_alpha(TerminalBell::Visual, BELL_FLASH_SECONDS / 2.0);
    assert!((half - 0.5).abs() < 1e-6, "half-way alpha was {half}");

    // At or past the end of the window, and before the ring, it is off.
    assert_eq!(
        bell_flash_alpha(TerminalBell::Visual, BELL_FLASH_SECONDS),
        0.0
    );
    assert_eq!(
        bell_flash_alpha(TerminalBell::Visual, BELL_FLASH_SECONDS + 1.0),
        0.0
    );
    assert_eq!(bell_flash_alpha(TerminalBell::Visual, -1.0), 0.0);
}

/// Collect every runnable palette command a menu bar exposes (flattening
/// `MenuCommand::Run`), ignoring info lines, separators, and chrome-only
/// actions like opening the palette.
#[test]
fn menu_bar_renders_headlessly_without_panicking() {
    // A smoke test that the menu bar lays out in a real egui frame (the
    // pure builder is covered separately). With no pointer interaction it
    // reports no chosen command.
    let ctx = eframe::egui::Context::default();
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(800.0, 40.0),
        )),
        ..Default::default()
    };
    let menus = build_menu_bar(
        true,
        &["prod".to_string()],
        &["deploy".to_string()],
        "9.9.9",
    );
    let mut chosen = Some(MenuCommand::OpenPalette);
    ctx.run_ui(input, |ui| {
        eframe::egui::Panel::top("menu_bar_test").show(ui, |ui| {
            chosen = menu_bar_ui(ui, &menus, false);
        });
    })
    .textures_delta
    .clear();
    assert_eq!(chosen, None);
}

#[test]
fn session_context_menu_offers_edit_and_the_core_actions() {
    // The saved-session right-click menu must expose Edit (the reported
    // gap) alongside connect/SFTP/duplicate/delete, each carrying the
    // session name it acts on.
    let actions = session_context_actions("prod");
    let labels: Vec<&str> = actions.iter().map(SessionAction::label).collect();
    assert_eq!(
        labels,
        [
            "Connect",
            "Connect in split",
            "SFTP session",
            "Copy SSH command",
            "Copy address",
            "Test X11 forwarding",
            "Edit session\u{2026}",
            "Rename  F2",
            "Duplicate session",
            "Delete session",
        ]
    );
    assert!(actions.contains(&SessionAction::Edit("prod".to_string())));
    // Every action targets the right session.
    for action in &actions {
        let named = match action {
            SessionAction::Connect(n)
            | SessionAction::ConnectInSplit(n)
            | SessionAction::Rename(n)
            | SessionAction::Sftp(n)
            | SessionAction::CopyCommand(n)
            | SessionAction::CopyAddress(n)
            | SessionAction::TestX11(n)
            | SessionAction::Edit(n)
            | SessionAction::Duplicate(n)
            | SessionAction::Delete(n)
            | SessionAction::MoveToGroup(n, _)
            | SessionAction::MoveToNewGroup(n)
            | SessionAction::RenameCommit(n, _) => n.as_str(),
        };
        assert_eq!(named, "prod");
    }
}

#[test]
fn quick_connect_field_renders_headlessly_and_preserves_its_filter() {
    // The persistent quick-connect field lays out in a real egui frame and,
    // with no keyboard interaction, reports no connect request while leaving
    // the caller's filter text intact.
    let ctx = eframe::egui::Context::default();
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(220.0, 200.0),
        )),
        ..Default::default()
    };
    let mut filter = String::from("prod");
    let mut action = QuickConnectAction {
        submit: true,
        local_terminal: true,
        into_list: true,
    };
    ctx.run_ui(input, |ui| {
        eframe::egui::Panel::left("quick_connect_test").show(ui, |ui| {
            // Requesting focus without an Enter press must not activate.
            action = quick_connect_ui(ui, &mut filter, true);
        });
    })
    .textures_delta
    .clear();
    assert!(!action.submit, "focus alone must not open a session");
    // The local-terminal button is drawn but not pressed, so it must not fire
    // either — a shell opening itself on every frame would be worse than none.
    assert!(!action.local_terminal);
    assert!(!action.into_list, "no Down was pressed");
    assert_eq!(filter, "prod");
}

#[test]
fn custom_ui_scheme_is_selected_when_present_and_falls_back_otherwise() {
    use openxterm::ui_prefs::{CustomUiThemeConfig, UiPrefs, UiTheme};

    let custom = CustomUiThemeConfig {
        name: "Mine".to_string(),
        background: [1, 2, 3],
        ..CustomUiThemeConfig::default()
    };

    let mut prefs = UiPrefs {
        ui_theme: UiTheme::SlateDark,
        custom_ui_themes: vec![custom.clone()],
        ui_theme_custom: Some("Mine".to_string()),
        ..UiPrefs::default()
    };

    // Selected custom scheme wins over the built-in preset...
    assert_eq!(
        resolve_ui_scheme(&prefs),
        ResolvedUiScheme::Custom(custom.clone())
    );
    // ...and it drives the actual chrome color.
    let visuals = visuals_for_scheme(&resolve_ui_scheme(&prefs), true);
    assert_eq!(
        visuals.window_fill,
        eframe::egui::Color32::from_rgb(1, 2, 3)
    );

    // A stale custom name falls back to the built-in preset.
    prefs.ui_theme_custom = Some("Deleted".to_string());
    assert_eq!(
        resolve_ui_scheme(&prefs),
        ResolvedUiScheme::Builtin(UiTheme::SlateDark)
    );

    // No custom selection uses the built-in preset directly.
    prefs.ui_theme_custom = None;
    assert_eq!(
        resolve_ui_scheme(&prefs),
        ResolvedUiScheme::Builtin(UiTheme::SlateDark)
    );
}

#[test]
fn tab_strip_labels_carry_dot_badge_and_title_sections() {
    let style = eframe::egui::Style::default();
    let badge = tab_kind_badge(TabKind::Ssh);
    let job = tab_strip_label(&style, TabIndicator::Activity, Some(badge), "prod (2)");
    // Status shape, then the protocol icon, then the name — which is the
    // order the three sections have to be in for the strip to read left to
    // right. The shape is the state's own, not only a colored dot.
    assert_eq!(
        job.text,
        format!(
            "{} {} prod (2)",
            egui_phosphor::regular::DOTS_THREE_CIRCLE,
            session_kind_icon(SessionKind::Ssh)
        )
    );
    assert_eq!(job.sections.len(), 3);
    assert_eq!(
        job.sections[0].format.color,
        tab_indicator_color(TabIndicator::Activity),
    );
    assert_eq!(job.sections[1].format.color, badge.1);

    // Without a badge the label is the status shape + title only.
    let plain = tab_strip_label(&style, TabIndicator::Running, None, "telnet host");
    assert_eq!(plain.text, "\u{25cf} telnet host");
    assert_eq!(plain.sections.len(), 2);
}

#[test]
fn status_bar_labels_are_compact() {
    assert_eq!(
        terminal_status_summary(80, 24, 14.0),
        "80\u{d7}24 \u{b7} 14pt",
    );
    assert_eq!(ui_scale_percent_label(1.25), "UI 125%");
    assert_eq!(ui_scale_percent_label(f32::NAN), "UI 100%");
}

#[test]
fn ctrl_page_down_selects_the_next_terminal_tab() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageDown, eframe::egui::Modifiers::CTRL,),
        Some(WorkstationShortcut::NextTerminalTab),
    );
}

#[test]
fn ctrl_page_up_selects_the_previous_terminal_tab() {
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::PageUp, eframe::egui::Modifiers::CTRL,),
        Some(WorkstationShortcut::PreviousTerminalTab),
    );
}

#[test]
fn native_workstation_model_exposes_persistent_workstation_regions() {
    let model = model_with_temp_store("regions");

    assert_eq!(model.title(), "OpenXterm");
    assert_eq!(model.sidebar_title(), "Sessions");
    assert!(model.sections().contains(&"Network Tools"));
    assert!(model.status().contains("Ready"));

    // The ribbon labels come off the same table the toolbar draws, in the
    // order it draws them, so this cannot pass while the toolbar differs.
    assert_eq!(
        model.toolbar_actions(),
        vec!["Session", "Local", "SFTP", "Tools", "Tunneling", "Settings"]
    );

    // Every ribbon entry that opens a section must name one the model will
    // actually accept -- a typo here used to be invisible because nothing
    // read the label list.
    for action in model.toolbar_actions() {
        if let Some(section) = match action {
            "SFTP" => Some("SFTP Browser"),
            "Tools" => Some("Network Tools"),
            "Tunneling" => Some("Port Forwarding"),
            "Settings" => Some("Settings"),
            _ => None,
        } {
            assert!(
                model.sections().contains(&section),
                "ribbon '{action}' opens unknown section '{section}'"
            );
        }
    }
}

#[test]
fn quick_connect_reopens_the_sessions_sidebar() {
    assert_eq!(
        quick_connect_sidebar_layout(SidebarMode::RemoteFiles, true, true),
        (SidebarMode::Sessions, false),
    );
    assert_eq!(
        quick_connect_sidebar_layout(SidebarMode::Tools, true, false),
        (SidebarMode::Tools, true),
    );
}

#[test]
fn selected_activity_rail_item_collapses_and_reopens_sidebar() {
    assert_eq!(
        sidebar_rail_click(SidebarMode::Tools, false, SidebarMode::Tools),
        (SidebarMode::Tools, true),
    );
    assert_eq!(
        sidebar_rail_click(SidebarMode::Tools, true, SidebarMode::Tools),
        (SidebarMode::Tools, false),
    );
}

#[test]
fn different_activity_rail_item_selects_and_reopens_sidebar() {
    assert_eq!(
        sidebar_rail_click(SidebarMode::Tools, true, SidebarMode::Sessions),
        (SidebarMode::Sessions, false),
    );
}

#[test]
fn sidebar_width_persists_only_for_meaningful_drag_progress_or_release() {
    assert_eq!(sidebar_width_to_persist(240.0, 243.0, true, true), None);
    assert_eq!(
        sidebar_width_to_persist(240.0, 248.0, true, true),
        Some(248.0),
    );
    assert_eq!(
        sidebar_width_to_persist(248.0, 251.0, true, false),
        Some(251.0),
    );
    assert_eq!(sidebar_width_to_persist(251.0, 251.0, false, false), None);
}

#[test]
fn sidebar_resize_policy_clamps_sampled_width() {
    assert_eq!(
        sidebar_width_to_persist(240.0, 900.0, true, true),
        Some(openxterm::ui_prefs::MAX_SIDEBAR_WIDTH),
    );
    assert_eq!(
        sidebar_width_to_persist(240.0, 12.0, true, true),
        Some(openxterm::ui_prefs::MIN_SIDEBAR_WIDTH),
    );
}

#[test]
fn contextual_remote_files_require_remote_browser_provenance() {
    assert!(!has_remote_file_browser(None));
    assert!(!has_remote_file_browser(Some(FileBrowserProvenance::Local)));
    assert!(has_remote_file_browser(Some(FileBrowserProvenance::Remote)));
}

#[test]
fn workspace_tab_layout_preserves_pane_origins_direction_and_focus() {
    let origins = vec![
        Some(TabOrigin::Session {
            name: "production".to_string(),
        }),
        Some(TabOrigin::Local { profile: None }),
    ];

    let layout = workspace_tab_layout(&origins, 1, SplitOrientation::Rows)
        .expect("all panes are restorable");

    assert_eq!(layout.panes.len(), 2);
    assert_eq!(layout.active_pane, 1);
    assert_eq!(layout.split_direction, WorkspaceSplitOrientation::Rows);
    assert!(workspace_tab_layout(
        &[Some(TabOrigin::Local { profile: None }), None],
        0,
        SplitOrientation::Columns,
    )
    .is_none());
}

#[test]
fn a_restore_offer_is_consumed_exactly_once() {
    let layout = WorkspaceTabLayout {
        panes: vec![TabOrigin::Local { profile: None }],
        ..WorkspaceTabLayout::default()
    };
    let mut controller = TerminalWorkspaceController::new(WorkspaceState {
        tabs: vec![TabOrigin::Local { profile: None }],
        layouts: vec![layout],
        ..WorkspaceState::default()
    });

    assert_eq!(controller.take_restore_plan().tab_count(), 1);
    assert!(
        controller.take_restore_plan().is_empty(),
        "a restore is offered once, not once per attempt"
    );
}

#[test]
fn tunnel_sessions_remain_paired_with_their_terminal_panes() {
    let origins = vec![
        Some(TabOrigin::Local { profile: None }),
        Some(TabOrigin::Session {
            name: "production".to_string(),
        }),
        Some(TabOrigin::Session {
            name: "staging".to_string(),
        }),
    ];

    assert_eq!(
        session_pane_indices(&origins),
        vec![(1, "production"), (2, "staging")],
    );
}

#[test]
fn contextual_remote_session_tracks_the_focused_split_pane() {
    let origins = vec![
        Some(TabOrigin::Session {
            name: "production".to_string(),
        }),
        Some(TabOrigin::Local { profile: None }),
    ];

    assert_eq!(
        contextual_remote_session(active_pane_origin(&origins, 0), false, None, None),
        Some("production")
    );
    assert_eq!(
        contextual_remote_session(active_pane_origin(&origins, 1), false, None, None),
        None
    );
}

#[test]
fn active_remote_terminal_selects_its_saved_session_for_contextual_files() {
    let ssh = TabOrigin::Session {
        name: "production".to_string(),
    };
    let sftp = TabOrigin::Sftp {
        name: "uploads".to_string(),
    };
    let local = TabOrigin::Local { profile: None };

    assert_eq!(
        contextual_remote_session(
            Some(&ssh),
            false,
            Some("stale"),
            Some(FileBrowserProvenance::Remote),
        ),
        Some("production"),
    );
    assert_eq!(
        contextual_remote_session(Some(&sftp), false, None, None),
        Some("uploads"),
    );
    assert_eq!(
        contextual_remote_session(
            Some(&local),
            false,
            Some("stale"),
            Some(FileBrowserProvenance::Remote),
        ),
        None,
    );
    assert_eq!(
        contextual_remote_session(
            None,
            false,
            Some("stale"),
            Some(FileBrowserProvenance::Remote),
        ),
        None,
    );
}

#[test]
fn workspace_keeps_only_its_connected_remote_browser_context() {
    assert_eq!(
        contextual_remote_session(
            None,
            true,
            Some("production"),
            Some(FileBrowserProvenance::Remote),
        ),
        Some("production"),
    );
    assert_eq!(
        contextual_remote_session(
            None,
            true,
            Some("local"),
            Some(FileBrowserProvenance::Local),
        ),
        None,
    );
}

#[test]
fn contextual_remote_files_reuse_only_the_active_sessions_browser() {
    assert!(contextual_browser_matches(
        "production",
        Some("production"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert!(!contextual_browser_matches(
        "staging",
        Some("production"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert!(!contextual_browser_matches(
        "production",
        Some("production"),
        Some(FileBrowserProvenance::Local),
    ));
}

#[test]
fn collapsed_remote_files_sidebar_is_not_a_visible_drop_surface() {
    assert!(contextual_sidebar_visible_for_drop(
        true,
        SidebarMode::RemoteFiles,
        false,
    ));
    assert!(!contextual_sidebar_visible_for_drop(
        true,
        SidebarMode::RemoteFiles,
        true,
    ));
    assert!(!contextual_sidebar_visible_for_drop(
        true,
        SidebarMode::Sessions,
        false,
    ));
    assert!(!contextual_sidebar_visible_for_drop(
        false,
        SidebarMode::RemoteFiles,
        false,
    ));
}

#[test]
fn remote_file_drops_require_a_visible_matching_browser_surface() {
    let remote = Some(FileBrowserProvenance::Remote);
    assert!(accepts_remote_file_drop(
        true,
        false,
        None,
        Some("production"),
        remote,
    ));
    assert!(!accepts_remote_file_drop(
        false,
        false,
        Some("production"),
        Some("production"),
        remote,
    ));
    assert!(accepts_remote_file_drop(
        false,
        true,
        Some("production"),
        Some("production"),
        remote,
    ));
    assert!(!accepts_remote_file_drop(
        false,
        true,
        Some("staging"),
        Some("production"),
        remote,
    ));
    assert!(!accepts_remote_file_drop(
        true,
        true,
        Some("production"),
        Some("production"),
        Some(FileBrowserProvenance::Local),
    ));
}

#[test]
fn dropped_upload_session_always_comes_from_the_remote_browser_owner() {
    assert_eq!(
        remote_file_drop_session(Some("production"), Some(FileBrowserProvenance::Remote),),
        Some("production"),
    );
    assert_eq!(
        remote_file_drop_session(Some("staging"), Some(FileBrowserProvenance::Local)),
        None,
    );
    assert_eq!(
        remote_file_drop_session(Some("   "), Some(FileBrowserProvenance::Remote)),
        None,
    );
}

#[test]
fn dropped_upload_targets_the_hovered_panes_session_not_the_active_pane() {
    use openxterm::workspace_state::TabOrigin;

    let origins = vec![
        Some(TabOrigin::Session {
            name: "production".to_string(),
        }),
        Some(TabOrigin::Session {
            name: "staging".to_string(),
        }),
        Some(TabOrigin::Local { profile: None }),
    ];

    let staging_target = remote_file_drop_target_session(&origins, 1);
    assert_eq!(staging_target, Some("staging"));
    assert!(!accepts_remote_file_drop(
        false,
        true,
        staging_target,
        Some("production"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert_eq!(remote_file_drop_target_session(&origins, 2), None);
}

#[test]
fn browser_actions_override_the_shared_operation_draft_with_the_browser_owner() {
    let mut operation = SftpOperationDraft {
        session_name: "staging".to_string(),
        ..Default::default()
    };

    assert!(bind_browser_operation_session(
        &mut operation,
        Some("production"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert_eq!(operation.session_name, "production");
    assert!(browser_operation_matches(
        &operation,
        Some("production"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert!(!browser_operation_matches(
        &operation,
        Some("staging"),
        Some(FileBrowserProvenance::Remote),
    ));
    assert!(!bind_browser_operation_session(
        &mut operation,
        Some("local"),
        Some(FileBrowserProvenance::Local),
    ));
    assert_eq!(operation.session_name, "production");
}

#[test]
fn selecting_a_section_moves_the_model_and_its_detail_text() {
    let mut model = model_with_temp_store("sections");

    model.select_section("SSH Sessions");

    assert_eq!(model.active_section(), "SSH Sessions");
    assert!(model.detail_text().contains("Saved SSH sessions"));

    // A name the section list does not contain is ignored rather than
    // stored, so `active_section` is always something detail_text can
    // describe.
    model.select_section("Nonexistent");
    assert_eq!(model.active_section(), "SSH Sessions");
}

#[test]
fn network_tools_section_builds_safe_bounded_diagnostic_argv() {
    let mut model = model_with_temp_store("network_tools");

    model.select_section("Network Tools");
    assert_eq!(model.active_section(), "Network Tools");
    assert!(model.detail_text().contains("bounded"));

    let ping = model
        .network_diagnostic_argv(&NetworkDiagnosticDraft {
            target: "example.com".to_string(),
            ping_count: "3".to_string(),
            ..NetworkDiagnosticDraft::default()
        })
        .expect("ping plan should build");
    assert_eq!(ping, ["ping", "-c", "3", "-W", "2", "example.com"]);

    let port_check = model
        .network_diagnostic_argv(&NetworkDiagnosticDraft {
            action: NetworkDiagnosticAction::TcpPortCheck,
            target: "example.com".to_string(),
            port: "443".to_string(),
            ..NetworkDiagnosticDraft::default()
        })
        .expect("single port check should build");
    assert_eq!(port_check, ["nc", "-vz", "-w", "3", "example.com", "443"]);
}

#[test]
fn network_tools_reject_unsafe_targets_ranges_and_unbounded_ping() {
    let model = model_with_temp_store("network_tools_reject");

    let unsafe_target = model
        .network_diagnostic_argv(&NetworkDiagnosticDraft {
            target: "example.com;rm".to_string(),
            ..NetworkDiagnosticDraft::default()
        })
        .expect_err("shell metacharacters must be rejected");
    assert!(unsafe_target.contains("UnsafeTarget"));

    let unsafe_range = model
        .network_diagnostic_argv(&NetworkDiagnosticDraft {
            target: "192.0.2.1-192.0.2.254".to_string(),
            ..NetworkDiagnosticDraft::default()
        })
        .expect_err("target ranges should look like scans");
    assert!(unsafe_range.contains("UnsafeTarget"));

    let unsafe_count = model
        .network_diagnostic_argv(&NetworkDiagnosticDraft {
            target: "example.com".to_string(),
            ping_count: "11".to_string(),
            ..NetworkDiagnosticDraft::default()
        })
        .expect_err("ping count should be bounded");
    assert!(unsafe_count.contains("UnsafeBound"));
}

#[test]
fn session_form_saves_profiles_and_lists_them() {
    let mut model = model_with_temp_store("form_save");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.port = "2222".to_string();
    model.form.username = "deploy".to_string();
    model.form.identity_file = "/home/alice/.ssh/prod_ed25519".to_string();

    model.add_session_from_form().expect("form should save");

    assert_eq!(model.session_names(), vec!["prod".to_string()]);
    assert_eq!(
        model.session("prod").map(|profile| profile.port),
        Some(2222)
    );
    assert!(model.status().contains("Saved session 'prod'"));
    // The form resets so the next session starts blank.
    assert!(model.form.name.is_empty());
}

#[test]
fn session_form_defaults_port_and_rejects_bad_input() {
    let mut model = model_with_temp_store("form_validation");

    model.form.name = "default-port".to_string();
    model.form.host = "example.com".to_string();
    model.form.username = "alice".to_string();
    model
        .add_session_from_form()
        .expect("blank port defaults to 22");
    assert_eq!(
        model.session("default-port").map(|profile| profile.port),
        Some(22)
    );

    model.form.name = "bad-port".to_string();
    model.form.host = "example.com".to_string();
    model.form.port = "not-a-port".to_string();
    model.form.username = "alice".to_string();
    let error = model
        .add_session_from_form()
        .expect_err("bad port rejected");
    assert!(error.contains("invalid port"));

    model.form.clear();
    model.form.name = "no-host".to_string();
    let error = model
        .add_session_from_form()
        .expect_err("missing fields rejected");
    assert!(error.contains("invalid session"));
}

#[test]
fn session_form_saves_password_auth_with_credential_reference_not_secret() {
    let mut model = model_with_temp_store("password_auth");

    model.form.name = "password-prod".to_string();
    model.form.host = "password.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.auth_method = "password".to_string();
    model.form.credential_ref = "keyring://openxterm/password-prod".to_string();

    model.save_form().expect("password profile should save");

    let profile = model.session("password-prod").expect("saved profile");
    assert_eq!(profile.auth_method, AuthMethod::Password);
    assert_eq!(
        profile
            .credential_ref
            .as_ref()
            .map(|reference| reference.as_str()),
        Some("keyring://openxterm/password-prod")
    );
    assert_eq!(profile.identity_file, None);
    model.select_section("SSH Sessions");
    assert!(model.detail_text().contains("credential references"));
}

#[test]
fn session_form_auto_generates_keyring_reference_for_password_auth() {
    let mut model = model_with_temp_store("password_auth_generated_ref");

    model.form.name = "Password Prod!".to_string();
    model.form.host = "password.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.auth_method = "password".to_string();

    model
        .save_form()
        .expect("blank password credential ref should auto-generate");

    let profile = model.session("Password Prod!").expect("saved profile");
    assert_eq!(profile.auth_method, AuthMethod::Password);
    assert_eq!(
        profile
            .credential_ref
            .as_ref()
            .map(|reference| reference.as_str()),
        Some("keyring://openxterm/password-prod")
    );
}

#[test]
fn credential_draft_stores_password_in_keyring_store_for_saved_session_without_persisting_secret() {
    let mut model = model_with_temp_store("credential_draft_store");
    model.form.name = "password-prod".to_string();
    model.form.host = "password.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.auth_method = "password".to_string();
    model.form.credential_ref = "keyring://openxterm/password-prod".to_string();
    model.save_form().expect("password profile should save");

    let mut store = InMemoryCredentialStore::available();
    let mut draft = CredentialDraft {
        session_name: "password-prod".to_string(),
        secret: "typed-password".to_string(),
    };

    model
        .store_credential_from_draft(&mut draft, &mut store)
        .expect("secret should be stored in keyring store");

    let reference = model
        .credential_reference_for_session("password-prod")
        .expect("credential ref should resolve");
    let stored = store
        .lookup(&reference)
        .expect("lookup should succeed")
        .expect("secret should exist");
    assert_eq!(stored, CredentialSecret::new("typed-password"));
    assert!(
        draft.secret.is_empty(),
        "draft secret is cleared after storing"
    );
    assert!(model
        .status()
        .contains("Stored credential for 'password-prod'"));
    assert!(!format!("{:?}", model.session("password-prod")).contains("typed-password"));
}

#[test]
fn credential_draft_deletes_stored_password_by_saved_session_reference() {
    let mut model = model_with_temp_store("credential_draft_delete");
    model.form.name = "password-prod".to_string();
    model.form.host = "password.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.auth_method = "password".to_string();
    model.form.credential_ref = "keyring://openxterm/password-prod".to_string();
    model.save_form().expect("password profile should save");

    let mut store = InMemoryCredentialStore::available();
    let reference = model
        .credential_reference_for_session("password-prod")
        .expect("credential ref should resolve");
    store
        .store(&reference, CredentialSecret::new("temporary-password"))
        .expect("seed secret");
    let draft = CredentialDraft {
        session_name: "password-prod".to_string(),
        ..CredentialDraft::default()
    };

    assert!(model
        .delete_credential_from_draft(&draft, &mut store)
        .expect("delete should succeed"));
    assert!(store
        .lookup(&reference)
        .expect("lookup should work")
        .is_none());
    assert!(model
        .status()
        .contains("Deleted credential for 'password-prod'"));
}

#[test]
fn session_form_rejects_identity_auth_without_identity_file() {
    let mut model = model_with_temp_store("identity_auth_missing_file");

    model.form.name = "identity-prod".to_string();
    model.form.host = "identity.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.auth_method = "identity".to_string();

    let error = model.save_form().expect_err("identity file is required");

    assert!(error.contains("identity file is required"));
}

#[test]
fn connect_plan_wraps_ssh_command_in_a_terminal_emulator() {
    let mut model = model_with_temp_store("connect_plan");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.port = "2222".to_string();
    model.form.username = "deploy".to_string();
    model.add_session_from_form().expect("save");

    let plan = model.connect_plan("prod").expect("plan should build");
    let described = plan.describe();
    assert!(described.contains("ssh"));
    assert!(described.contains("-p 2222"));
    assert!(described.contains("deploy@api.internal"));

    let missing = model.connect_plan("nope").expect_err("unknown session");
    assert!(missing.contains("no saved session named 'nope'"));
}

#[test]
fn sftp_plan_uses_saved_session_identity_and_structured_argv() {
    let mut model = model_with_temp_store("sftp_plan");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.port = "2022".to_string();
    model.form.username = "deploy".to_string();
    model.form.identity_file = "/home/alice/.ssh/files_ed25519".to_string();
    model.save_form().expect("save");

    let argv = model.sftp_argv("files").expect("sftp argv");

    assert_eq!(argv[0], "sftp");
    assert_eq!(
        argv[1..],
        [
            "-P",
            "2022",
            "-i",
            "/home/alice/.ssh/files_ed25519",
            // A dead peer is noticed in seconds, not after TCP's timeout.
            "-o",
            "ServerAliveInterval=15",
            "--",
            "deploy@files.internal"
        ]
    );
    assert!(argv.iter().all(|arg| !arg.contains(';')));
    model.select_section("SFTP Browser");
    assert!(model
        .detail_text()
        .contains("Browse a saved session's files over SFTP"));
}

#[test]
fn sftp_browser_plan_uses_saved_session_for_live_remote_listing() {
    let mut model = model_with_temp_store("sftp_browser_plan");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.port = "2022".to_string();
    model.form.username = "deploy".to_string();
    model.form.identity_file = "/home/alice/.ssh/files_ed25519".to_string();
    model.save_form().expect("save");

    let plan = model
        .sftp_browser_plan("files")
        .expect("browser plan should build");

    assert_eq!(plan.session_name(), "files");
    assert_eq!(plan.home().as_str(), "/");
    assert_eq!(plan.connection().argv()[0], "sftp");
    assert!(plan
        .connection()
        .argv()
        .contains(&"deploy@files.internal".to_string()));
    model.select_section("SFTP Browser");
    assert!(model
        .detail_text()
        .contains("Browse a saved session's files over SFTP"));
}

struct RecordingHomeRunner;

impl SftpBatchRunner for RecordingHomeRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        assert_eq!(plan.program(), "sftp");
        assert!(plan.argv().contains(&"deploy@files.internal".to_string()));
        assert_eq!(batch, "pwd\n");
        Ok("Remote working directory: /home/deploy\n".to_string())
    }
}

#[test]
fn live_sftp_browser_plan_resolves_remote_home_when_start_directory_is_not_saved() {
    let mut model = model_with_temp_store("sftp_resolve_home");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let plan = model
        .live_sftp_browser_plan_with_runner("files", RecordingHomeRunner)
        .expect("browser plan should resolve remote pwd");

    assert_eq!(plan.session_name(), "files");
    assert_eq!(plan.home().as_str(), "/home/deploy");
    assert_eq!(plan.connection().program(), "sftp");
}

#[test]
fn live_sftp_operation_plan_resolves_relative_paths_against_remote_home() {
    let mut model = model_with_temp_store("sftp_operation_live_home");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let operation = model
        .live_sftp_operation_plan_with_runner(
            &SftpOperationDraft {
                session_name: "files".to_string(),
                action: SftpOperationAction::Mkdir,
                remote_path: "uploads/2026".to_string(),
                ..SftpOperationDraft::default()
            },
            RecordingHomeRunner,
        )
        .expect("relative operation should resolve against live remote home");

    assert_eq!(
        operation,
        FileOperationPlan::mkdir(RemotePath::new("/home/deploy/uploads/2026").unwrap())
    );
}

#[test]
fn live_sftp_operation_preview_resolves_relative_paths_against_remote_home() {
    let mut model = model_with_temp_store("sftp_operation_preview_live_home");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let preview = model
        .live_sftp_operation_preview_with_runner(
            &SftpOperationDraft {
                session_name: "files".to_string(),
                action: SftpOperationAction::Mkdir,
                remote_path: "uploads/2026".to_string(),
                ..SftpOperationDraft::default()
            },
            RecordingHomeRunner,
        )
        .expect("preview should resolve relative operation against live remote home");

    assert_eq!(preview, "mkdir /home/deploy/uploads/2026");
}

#[test]
fn sftp_browser_plan_starts_in_saved_remote_directory() {
    let mut model = model_with_temp_store("sftp_start_directory");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www/releases/../current".to_string();
    model.save_form().expect("save remote start directory");

    let profile = model.session("files").expect("saved profile");
    assert_eq!(
        profile.remote_directory.as_deref(),
        Some("/srv/www/current")
    );

    let plan = model
        .sftp_browser_plan("files")
        .expect("browser plan should build");
    assert_eq!(plan.home().as_str(), "/srv/www/current");

    model.begin_edit("files").expect("edit");
    assert_eq!(model.form.remote_directory, "/srv/www/current");
}

struct SingleListingSftpProvider(Vec<RemoteEntry>);

impl SftpListingProvider for SingleListingSftpProvider {
    fn list_dir(&self, _path: &RemotePath) -> io::Result<Vec<RemoteEntry>> {
        Ok(self.0.clone())
    }
}

#[test]
fn sftp_operation_draft_can_target_selected_browser_entry() {
    let provider = SingleListingSftpProvider(vec![RemoteEntry::new(
        RemotePath::new("/srv/www/app.log").expect("remote path"),
        RemoteEntryKind::File,
    )
    .with_size(4096)]);
    let fs = SftpFileSystem::new(
        "files".to_string(),
        RemotePath::new("/srv/www").expect("home"),
        Box::new(provider),
    );
    let mut browser = FileBrowser::new(Box::new(fs));
    let mut draft = SftpOperationDraft {
        session_name: "files".to_string(),
        action: SftpOperationAction::Delete,
        ..SftpOperationDraft::default()
    };

    select_sftp_browser_entry(&mut browser, &mut draft, "app.log")
        .expect("entry can be selected and applied");

    assert_eq!(
        browser.selected_path().unwrap(),
        std::path::Path::new("/srv/www/app.log")
    );
    assert_eq!(draft.remote_path, "/srv/www/app.log");
}

#[test]
fn sftp_operation_drafts_build_safe_plans_from_saved_session_context() {
    let mut model = model_with_temp_store("sftp_operation_drafts");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    let mkdir = model
        .sftp_operation_plan(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "releases/2026".to_string(),
            ..SftpOperationDraft::default()
        })
        .expect("mkdir plan");
    assert_eq!(
        mkdir,
        FileOperationPlan::mkdir(RemotePath::new("/srv/www/releases/2026").unwrap())
    );

    let upload = model
        .sftp_operation_plan(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Upload,
            local_path: "/home/alice/app.tar.gz".to_string(),
            remote_path: "app.tar.gz".to_string(),
            conflict_policy: ConflictPolicy::Overwrite,
            ..SftpOperationDraft::default()
        })
        .expect("upload plan");
    assert_eq!(
        upload,
        FileOperationPlan::upload(
            "/home/alice/app.tar.gz",
            RemotePath::new("/srv/www/app.tar.gz").unwrap(),
            ConflictPolicy::Overwrite,
        )
    );
}

#[test]
fn live_sftp_operation_execution_plan_carries_live_home_operation_and_connection() {
    let mut model = model_with_temp_store("sftp_operation_execution_live_home");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.port = "2022".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let execution = model
        .live_sftp_operation_execution_plan_with_runner(
            &SftpOperationDraft {
                session_name: "files".to_string(),
                action: SftpOperationAction::Mkdir,
                remote_path: "releases/2026".to_string(),
                ..SftpOperationDraft::default()
            },
            RecordingHomeRunner,
        )
        .expect("execution plan should resolve live remote home");

    assert_eq!(execution.session_name(), "files");
    assert_eq!(
        execution.operation().to_sftp_batch_command().unwrap(),
        "mkdir /home/deploy/releases/2026\n"
    );
    assert!(execution
        .connection()
        .argv()
        .contains(&"deploy@files.internal".to_string()));
}

#[test]
fn sftp_operation_execution_plan_carries_connection_and_batch_command() {
    let mut model = model_with_temp_store("sftp_operation_execution");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.port = "2022".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    let execution = model
        .sftp_operation_execution_plan(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "releases/2026".to_string(),
            ..SftpOperationDraft::default()
        })
        .expect("execution plan");

    assert_eq!(execution.session_name(), "files");
    assert_eq!(
        execution.operation().to_sftp_batch_command().unwrap(),
        "mkdir /srv/www/releases/2026\n"
    );
    assert_eq!(
        execution.batch_command().unwrap(),
        "mkdir /srv/www/releases/2026\n"
    );
    assert_eq!(execution.connection().argv()[0], "sftp");
    assert!(execution
        .connection()
        .argv()
        .contains(&"deploy@files.internal".to_string()));
}

struct RecordingExecutionRunner;

impl SftpBatchRunner for RecordingExecutionRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        assert_eq!(plan.program(), "sftp");
        assert!(plan.argv().contains(&"deploy@files.internal".to_string()));
        assert_eq!(batch, "mkdir /srv/www/releases/2026\n");
        Ok(String::new())
    }
}

#[test]
fn sftp_operation_execution_plan_runs_through_batch_runner() {
    let mut model = model_with_temp_store("sftp_operation_execute");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    let execution = model
        .sftp_operation_execution_plan(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "releases/2026".to_string(),
            ..SftpOperationDraft::default()
        })
        .expect("execution plan");

    execution
        .execute_with_runner(RecordingExecutionRunner)
        .expect("runner should execute mkdir batch");
}

#[test]
fn model_records_completed_sftp_execution_in_transfer_queue_summary() {
    let mut model = model_with_temp_store("sftp_operation_queue");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    model
        .execute_sftp_operation_with_runner(
            &SftpOperationDraft {
                session_name: "files".to_string(),
                action: SftpOperationAction::Mkdir,
                remote_path: "releases/2026".to_string(),
                ..SftpOperationDraft::default()
            },
            RecordingExecutionRunner,
        )
        .expect("runner should execute mkdir batch");

    assert_eq!(
        model.transfer_queue_summary_label(),
        "Transfers: 1 complete"
    );
    assert!(model.status().contains("File operation done for 'files'"));
}

#[test]
fn sftp_operation_drafts_require_confirmation_for_destructive_actions() {
    let mut model = model_with_temp_store("sftp_operation_confirm");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    let unconfirmed = SftpOperationDraft {
        session_name: "files".to_string(),
        action: SftpOperationAction::Delete,
        remote_path: "old.log".to_string(),
        confirmed: false,
        ..SftpOperationDraft::default()
    };
    let error = model
        .sftp_operation_plan(&unconfirmed)
        .expect_err("delete must be confirmed");
    assert!(error.contains("requires confirmation"));

    let delete = model
        .sftp_operation_plan(&SftpOperationDraft {
            confirmed: true,
            ..unconfirmed
        })
        .expect("confirmed delete plan");
    assert_eq!(
        delete,
        FileOperationPlan::delete(RemotePath::new("/srv/www/old.log").unwrap())
    );
}

#[test]
fn sftp_plan_rejects_unknown_session() {
    let model = model_with_temp_store("sftp_missing");

    let error = model.sftp_argv("missing").expect_err("missing session");

    assert!(error.contains("no saved session named 'missing'"));
    let error = model
        .sftp_browser_plan("missing")
        .expect_err("missing browser session");
    assert!(error.contains("no saved session named 'missing'"));
}

#[test]
fn removing_a_session_updates_the_list_and_status() {
    let mut model = model_with_temp_store("remove");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.add_session_from_form().expect("save");

    model.remove_session("prod").expect("remove");

    assert!(model.session_names().is_empty());
    assert!(model.status().contains("Removed session 'prod'"));
}

#[test]
fn editing_a_session_round_trips_through_the_form() {
    let mut model = model_with_temp_store("edit");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.port = "2222".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("initial save");

    model.begin_edit("prod").expect("begin edit");
    assert_eq!(model.editing(), Some("prod"));
    assert_eq!(model.form.host, "api.internal");
    assert_eq!(model.form.port, "2222");

    model.form.host = "api2.internal".to_string();
    model.form.name = "production".to_string();
    model.save_form().expect("update");

    assert_eq!(model.editing(), None);
    assert_eq!(model.session_names(), vec!["production".to_string()]);
    assert_eq!(
        model.session("production").map(|p| p.host.clone()),
        Some("api2.internal".to_string())
    );
    assert!(model.status().contains("Updated session 'production'"));
}

#[test]
fn editing_preserves_fields_the_form_does_not_expose() {
    use openxterm::tunnels::PortForward;

    let mut model = model_with_temp_store("edit_preserve");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save");

    // Simulate a richer profile saved by other tooling: re-add with a forward.
    model.remove_session("prod").expect("remove");
    let rich = openxterm::sessions::SessionProfile::ssh("prod", "api.internal", "deploy")
        .with_keepalive_seconds(30)
        .with_port_forward(PortForward::local(8080, "localhost", 80));
    // Reuse the form path to keep the model in charge of persistence.
    model.form.name = "temp".to_string();
    model.form.host = "x".to_string();
    model.form.username = "u".to_string();
    model.save_form().expect("placeholder");
    model.remove_session("temp").expect("cleanup");

    // Insert the rich profile through a fresh store handle, then reload.
    let mut model = {
        let dir = std::env::temp_dir()
            .join("openxterm-tests")
            .join(format!("{}-native-edit_preserve2", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = SessionStore::open(dir.join("sessions.json")).expect("open");
        store.add(rich).expect("add rich");
        NativeWorkstationModel::with_store(store)
    };

    model.begin_edit("prod").expect("edit");
    model.form.host = "api2.internal".to_string();
    model.save_form().expect("update");

    let profile = model.session("prod").expect("still present");
    assert_eq!(profile.host, "api2.internal");
    assert_eq!(profile.keepalive_seconds, Some(30));
    assert_eq!(profile.port_forwards.len(), 1);
}

#[test]
fn cancel_edit_clears_the_form_and_editing_state() {
    let mut model = model_with_temp_store("edit_cancel");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save");

    model.begin_edit("prod").expect("edit");
    model.form.host = "changed.internal".to_string();
    model.cancel_edit();

    assert_eq!(model.editing(), None);
    assert!(model.form.host.is_empty());
    assert_eq!(
        model.session("prod").map(|p| p.host.clone()),
        Some("api.internal".to_string())
    );
}

fn save_session(
    model: &mut NativeWorkstationModel,
    name: &str,
    host: &str,
    folder: &str,
    favorite: bool,
) {
    model.form.name = name.to_string();
    model.form.host = host.to_string();
    model.form.username = "user".to_string();
    model.form.folder = folder.to_string();
    model.form.favorite = favorite;
    model.save_form().expect("save session");
}

#[test]
fn form_round_trips_folder_and_favorite() {
    let mut model = model_with_temp_store("folder_fav");

    save_session(&mut model, "prod", "api.internal", "Work", true);

    let profile = model.session("prod").expect("saved");
    assert_eq!(profile.folder.as_deref(), Some("Work"));
    assert!(profile.favorite);

    model.begin_edit("prod").expect("edit");
    assert_eq!(model.form.folder, "Work");
    assert!(model.form.favorite);

    // Clearing the folder removes it entirely.
    model.form.folder = "  ".to_string();
    model.form.favorite = false;
    model.save_form().expect("update");
    let profile = model.session("prod").expect("still saved");
    assert_eq!(profile.folder, None);
    assert!(!profile.favorite);
}

#[test]
fn form_normalizes_and_round_trips_session_tags() {
    let mut model = model_with_temp_store("session_tags");
    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.tags = " Production, db, production, urgent ".to_string();

    model.save_form().expect("save tagged session");
    assert_eq!(
        model.session("prod").expect("saved").tags,
        ["Production", "db", "urgent"]
    );

    model.begin_edit("prod").expect("edit");
    assert_eq!(model.form.tags, "Production, db, urgent");
    model.form.tags = "  ".to_string();
    model.save_form().expect("clear tags");
    assert!(model.session("prod").expect("updated").tags.is_empty());
}

#[test]
fn sidebar_filter_matches_form_managed_tags_case_insensitively() {
    let mut model = model_with_temp_store("tag_filter");
    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.tags = "Critical, Database".to_string();
    model.save_form().expect("save tagged session");

    model.sidebar_filter = "database".to_string();
    let matches: Vec<String> = model
        .grouped_sessions()
        .into_iter()
        .flat_map(|(_, sessions)| sessions.into_iter().map(|(name, _)| name))
        .collect();
    assert_eq!(matches, ["prod"]);
}

#[test]
fn sidebar_groups_by_folder_with_favorites_first_and_unfoldered_last() {
    let mut model = model_with_temp_store("grouping");

    save_session(&mut model, "loose", "a.internal", "", false);
    save_session(&mut model, "w1", "b.internal", "Work", false);
    save_session(&mut model, "w2", "c.internal", "Work", true);
    save_session(&mut model, "h1", "d.internal", "Home", false);

    let groups = model.grouped_sessions();
    let names: Vec<&str> = groups.iter().map(|(folder, _)| folder.as_str()).collect();
    // Folders alphabetical, unfoldered group last.
    assert_eq!(names, vec!["Home", "Work", ""]);

    // Favorite w2 sorts before w1 inside the Work folder.
    let work = &groups[1].1;
    assert_eq!(
        work.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["w2", "w1"]
    );
    assert!(work[0].1, "w2 is a favorite");
}

#[test]
fn sidebar_filter_matches_name_host_folder_and_is_case_insensitive() {
    let mut model = model_with_temp_store("filtering");

    save_session(&mut model, "alpha", "db.internal", "Work", false);
    save_session(&mut model, "beta", "web.internal", "Home", false);

    let all_names = |model: &NativeWorkstationModel| -> Vec<String> {
        model
            .grouped_sessions()
            .into_iter()
            .flat_map(|(_, members)| members.into_iter().map(|(name, _)| name))
            .collect()
    };

    model.sidebar_filter = "ALPHA".to_string();
    assert_eq!(all_names(&model), vec!["alpha"]);

    model.sidebar_filter = "web".to_string();
    assert_eq!(all_names(&model), vec!["beta"]);

    model.sidebar_filter = "work".to_string();
    assert_eq!(all_names(&model), vec!["alpha"]);

    model.sidebar_filter = "nomatch".to_string();
    assert!(all_names(&model).is_empty());

    model.sidebar_filter.clear();
    assert_eq!(all_names(&model).len(), 2);
}

#[test]
fn quick_connect_prefers_an_exact_session_name_over_other_matches() {
    let mut model = model_with_temp_store("quick_connect_exact");
    save_session(&mut model, "prod backup", "backup.internal", "", true);
    save_session(&mut model, "prod", "api.internal", "", false);
    model.sidebar_filter = "PROD".to_string();

    assert_eq!(model.quick_connect_session().as_deref(), Some("prod"));
}

#[test]
fn quick_connect_uses_the_first_visible_match_for_partial_queries() {
    let mut model = model_with_temp_store("quick_connect_partial");
    save_session(&mut model, "primary", "prod-a.internal", "", false);
    save_session(&mut model, "backup", "prod-b.internal", "", true);
    model.sidebar_filter = "prod".to_string();

    assert_eq!(model.quick_connect_session().as_deref(), Some("backup"));
}

#[test]
fn connecting_by_quick_connect_clears_the_query_that_filtered_the_list() {
    let mut model = model_with_temp_store("quick_connect_clears");
    save_session(&mut model, "box", "box.internal", "", false);
    save_session(&mut model, "kbtest", "kb.internal", "", false);
    model.sidebar_filter = "box".to_string();

    assert_eq!(model.take_quick_connect_session().as_deref(), Some("box"));
    assert!(model.sidebar_filter.is_empty());
    // Every session is listed again, the one saved later included.
    let listed: usize = model
        .grouped_sessions()
        .iter()
        .map(|(_, sessions)| sessions.len())
        .sum();
    assert_eq!(listed, 2);

    // A query that names nothing is left for the user to correct.
    model.sidebar_filter = "nomatch".to_string();
    assert_eq!(model.take_quick_connect_session(), None);
    assert_eq!(model.sidebar_filter, "nomatch");
}

#[test]
fn quick_connect_does_not_open_a_session_for_an_empty_query() {
    let mut model = model_with_temp_store("quick_connect_empty");
    save_session(&mut model, "prod", "api.internal", "", true);

    assert_eq!(model.quick_connect_session(), None);
}

#[test]
fn terminal_profile_binding_round_trips_through_the_session_form() {
    let mut model = model_with_temp_store("session_terminal_profile");
    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.terminal_profile = "ops".to_string();

    model.save_form().expect("save profile binding");
    assert_eq!(
        model
            .session("prod")
            .and_then(|profile| profile.terminal_profile.as_deref()),
        Some("ops")
    );

    model.begin_edit("prod").expect("edit");
    assert_eq!(model.form.terminal_profile, "ops");
    model.form.terminal_profile.clear();
    model.save_form().expect("clear profile binding");
    assert_eq!(
        model
            .session("prod")
            .and_then(|profile| profile.terminal_profile.as_deref()),
        None
    );
}

#[test]
fn jump_host_settings_round_trip_through_the_session_form() {
    let mut model = model_with_temp_store("jump_host_form");
    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.jump_host = "bastion.internal".to_string();
    model.form.jump_username = "ops".to_string();
    model.form.jump_port = "2200".to_string();

    model.save_form().expect("save session with jump host");
    let jump = model
        .session("prod")
        .and_then(|profile| profile.jump_host.as_deref())
        .expect("saved jump host");
    assert_eq!(jump.host, "bastion.internal");
    assert_eq!(jump.username, "ops");
    assert_eq!(jump.port, 2200);

    model.begin_edit("prod").expect("edit");
    assert_eq!(model.form.jump_host, "bastion.internal");
    assert_eq!(model.form.jump_username, "ops");
    assert_eq!(model.form.jump_port, "2200");

    model.form.jump_host.clear();
    model.form.jump_username.clear();
    model.form.jump_port.clear();
    model.save_form().expect("remove jump host");
    assert!(model.session("prod").expect("updated").jump_host.is_none());
}

#[test]
fn jump_host_form_rejects_partial_or_invalid_configuration() {
    let mut model = model_with_temp_store("jump_host_invalid");
    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.jump_host = "bastion.internal".to_string();

    assert!(model
        .save_form()
        .unwrap_err()
        .contains("jump host username"));
    model.form.jump_username = "ops".to_string();
    model.form.jump_port = "not-a-port".to_string();
    assert!(model.save_form().unwrap_err().contains("jump host port"));
}

#[test]
fn advanced_ssh_settings_round_trip_and_reach_the_ssh_command() {
    let mut model = model_with_temp_store("advanced");

    model.form.name = "gui".to_string();
    model.form.host = "ws.internal".to_string();
    model.form.username = "alice".to_string();
    model.form.keepalive_seconds = "30".to_string();
    model.form.x11_forwarding = "trusted".to_string();
    model.form.port_forwards = "local 8080 db.internal 5432\ndynamic 1080".to_string();
    model.save_form().expect("save");

    let profile = model.session("gui").expect("saved");
    assert_eq!(profile.keepalive_seconds, Some(30));
    assert_eq!(profile.port_forwards.len(), 2);

    // Editing loads the settings back into the form.
    model.begin_edit("gui").expect("edit");
    assert_eq!(model.form.keepalive_seconds, "30");
    assert_eq!(model.form.x11_forwarding, "trusted");
    assert!(model
        .form
        .port_forwards
        .contains("local 8080 db.internal 5432"));
    model.cancel_edit();

    // The generated ssh argv includes all of it.
    let argv = model.ssh_argv("gui").expect("argv");
    let joined = argv.join(" ");
    assert!(joined.contains("ServerAliveInterval=30"));
    assert!(joined.contains("-Y"));
    assert!(joined.contains("-L 127.0.0.1:8080:db.internal:5432"));
    assert!(joined.contains("-D 127.0.0.1:1080"));
}

#[test]
fn invalid_advanced_settings_are_rejected_with_clear_errors() {
    let mut model = model_with_temp_store("advanced_invalid");

    model.form.name = "x".to_string();
    model.form.host = "h".to_string();
    model.form.username = "u".to_string();

    model.form.keepalive_seconds = "zero".to_string();
    let error = model.save_form().expect_err("bad keepalive");
    assert!(error.contains("invalid keepalive"));

    model.form.keepalive_seconds = "0".to_string();
    assert!(model.save_form().is_err());

    model.form.keepalive_seconds.clear();
    model.form.x11_forwarding = "sideways".to_string();
    let error = model.save_form().expect_err("bad x11 mode");
    assert!(error.contains("invalid X11 mode"));

    model.form.x11_forwarding.clear();
    model.form.port_forwards = "local 8080".to_string();
    let error = model.save_form().expect_err("bad forward");
    assert!(error.contains("invalid forward"));
}

#[test]
fn duplicating_a_session_creates_unique_copy_names() {
    let mut model = model_with_temp_store("duplicate");

    model.form.name = "prod".to_string();
    model.form.host = "api.internal".to_string();
    model.form.port = "2222".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save");

    let first = model.duplicate_session("prod").expect("first copy");
    assert_eq!(first, "prod (copy)");
    let second = model.duplicate_session("prod").expect("second copy");
    assert_eq!(second, "prod (copy 2)");

    // Copies carry the original's settings.
    assert_eq!(model.session(&first).map(|p| p.port), Some(2222));
    assert_eq!(
        model.session(&second).map(|p| p.host.clone()),
        Some("api.internal".to_string())
    );

    let missing = model.duplicate_session("ghost").expect_err("unknown");
    assert!(missing.contains("no saved session named 'ghost'"));
}

struct NetworkForbiddenRunner;

impl SftpBatchRunner for NetworkForbiddenRunner {
    fn run_batch(&self, _plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        panic!("no network call expected while building this plan, got batch: {batch}");
    }
}

#[test]
fn sftp_transfer_job_builds_absolute_path_operations_without_network() {
    let mut model = model_with_temp_store("sftp_job_absolute");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let job = model
        .sftp_transfer_job(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "/srv/www/releases".to_string(),
            ..SftpOperationDraft::default()
        })
        .expect("job should build");

    // Absolute paths never need the remote home, so no pwd round-trip.
    let operation = job
        .build_operation_with_runner(NetworkForbiddenRunner)
        .expect("absolute-path operation should build offline");
    assert_eq!(
        operation,
        FileOperationPlan::mkdir(RemotePath::new("/srv/www/releases").unwrap())
    );
}

#[test]
fn sftp_transfer_job_resolves_remote_home_for_relative_paths() {
    let mut model = model_with_temp_store("sftp_job_relative");

    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save remote session");

    let job = model
        .sftp_transfer_job(&SftpOperationDraft {
            session_name: "files".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "uploads/2026".to_string(),
            ..SftpOperationDraft::default()
        })
        .expect("job should build");

    assert_eq!(job.session_name(), "files");
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert_eq!(
        job.build_operation_cancellable(&cancelled)
            .expect("pre-cancelled home resolution should not spawn SFTP"),
        None
    );
    let operation = job
        .build_operation_with_runner(RecordingHomeRunner)
        .expect("relative path should resolve against the live remote home");
    assert_eq!(
        operation,
        FileOperationPlan::mkdir(RemotePath::new("/home/deploy/uploads/2026").unwrap())
    );
}

#[test]
fn background_transfer_lifecycle_tracks_running_completed_and_failed() {
    let mut model = model_with_temp_store("background_transfer_lifecycle");

    let upload = model.begin_queued_transfer(FileOperationPlan::upload(
        "/tmp/a.txt",
        RemotePath::new("/srv/a.txt").unwrap(),
        ConflictPolicy::Overwrite,
    ));
    assert_eq!(model.transfer_queue_summary_label(), "Transfers: 1 running");

    model.finish_queued_transfer(upload, "files", Ok(()));
    assert_eq!(
        model.transfer_queue_summary_label(),
        "Transfers: 1 complete"
    );
    assert!(model.status().contains("File operation done for 'files'"));

    let download = model.begin_queued_transfer(FileOperationPlan::download(
        RemotePath::new("/srv/b.txt").unwrap(),
        "/tmp/b.txt",
        ConflictPolicy::Overwrite,
    ));
    model.finish_queued_transfer(download, "files", Err("connection reset".to_string()));
    assert_eq!(
        model.transfer_queue_summary_label(),
        "Transfers: 1 complete, 1 failed"
    );
}

#[test]
fn transfer_panel_entries_expose_status_and_cancellation() {
    let mut model = model_with_temp_store("transfer_panel_entries");

    let upload = model.begin_queued_transfer(FileOperationPlan::upload(
        "/tmp/a.txt",
        RemotePath::new("/srv/a.txt").unwrap(),
        ConflictPolicy::Overwrite,
    ));
    // The panel can read the running transfer with a human description.
    let entries = model.transfer_entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id(), upload);
    assert!(entries[0].describe().starts_with("Upload /tmp/a.txt"));

    // Cancelling flips the entry to Cancelled and is reflected in the
    // summary, without needing the background process.
    model.cancel_queued_transfer(upload);
    assert_eq!(
        model
            .transfer_entries()
            .first()
            .map(openxterm::transfer_queue::Transfer::status),
        Some(openxterm::transfer_queue::TransferStatus::Cancelled)
    );
    assert_eq!(
        model.transfer_queue_summary_label(),
        "Transfers: 1 cancelled"
    );
}

#[test]
fn network_tools_workspace_is_selectable() {
    let mut model = model_with_temp_store("network_tools_section");

    model.select_section("Network Tools");

    assert_eq!(model.active_section(), "Network Tools");
    assert!(model.detail_text().contains("ping, DNS lookup, traceroute"));
}

#[test]
fn sessions_with_port_forwards_lists_only_tunneled_sessions_with_specs() {
    let mut model = model_with_temp_store("port_forward_listing");

    model.form.name = "plain".to_string();
    model.form.host = "plain.internal".to_string();
    model.form.username = "deploy".to_string();
    model.save_form().expect("save plain session");

    model.form.name = "tunneled".to_string();
    model.form.host = "tunnel.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.port_forwards = "local 8080 localhost 80\ndynamic 1080".to_string();
    model.save_form().expect("save tunneled session");

    let sessions = model.sessions_with_port_forwards();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].0, "tunneled");
    assert_eq!(
        sessions[0].1,
        vec![
            "-L 127.0.0.1:8080:localhost:80".to_string(),
            "-D 127.0.0.1:1080".to_string(),
        ]
    );
}

#[test]
fn x11_diagnostic_report_always_states_display_and_session() {
    let model = model_with_temp_store("x11_report");

    let report = model.x11_diagnostic_report();
    assert!(report.iter().any(|line| line.starts_with("DISPLAY:")));
    assert!(report.iter().any(|line| line.starts_with("XAUTHORITY:")));
    assert!(report
        .iter()
        .any(|line| line.starts_with("Desktop session:")));
}

#[test]
fn model_exports_and_imports_sessions_with_status_feedback() {
    let mut source = model_with_temp_store("session_export_source");
    source.form.name = "gamma".to_string();
    source.form.host = "gamma.internal".to_string();
    source.form.username = "deploy".to_string();
    source.save_form().expect("save gamma");

    let export_path = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-model-export.json", std::process::id()));
    source
        .export_sessions(export_path.to_str().unwrap())
        .expect("export should succeed");
    assert!(source.status().contains("Exported 1 session(s)"));

    let mut destination = model_with_temp_store("session_import_dest");
    destination
        .import_sessions(export_path.to_str().unwrap())
        .expect("import should succeed");
    assert!(destination.status().contains("Imported 1 session(s)"));
    assert_eq!(destination.session_names(), vec!["gamma".to_string()]);

    // Blank paths are rejected before touching the filesystem.
    assert!(destination.export_sessions("  ").is_err());
    assert!(destination.import_sessions("").is_err());
}

#[test]
fn model_imports_mobaxterm_sessions_and_reports_what_it_could_not() {
    let path = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-sessions.mxtsessions", std::process::id()));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        "[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\n\
         web=#109#0%web.internal%22%deploy%#MobaFont#0# #-1\r\n\
         [Bookmarks_1]\r\nSubRep=Lab\r\nImgNum=41\r\n\
         wsl=#151#14%Ubuntu%#MobaFont#0# #-1\r\n",
    )
    .unwrap();

    let mut model = model_with_temp_store("mobaxterm_import");
    model
        .import_mobaxterm_sessions(path.to_str().unwrap())
        .expect("import should succeed");

    assert_eq!(model.session_names(), vec!["web".to_string()]);
    assert!(model.status().contains("Imported 1 MobaXterm session(s)"));
    assert!(
        model.status().contains("1 without an OpenXterm equivalent"),
        "{}",
        model.status()
    );
    assert!(model.status().contains("wsl: WSL"));
    assert!(model.import_mobaxterm_sessions("  ").is_err());
}

#[test]
fn model_exports_sessions_for_mobaxterm_and_they_come_back() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-moba-export", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("in.mxtsessions");
    std::fs::write(
        &source,
        "[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\n\
         web=#109#0%web.internal%22%deploy%#MobaFont#0# #-1\r\n",
    )
    .unwrap();
    let mut model = model_with_temp_store("mobaxterm_export");
    model
        .import_mobaxterm_sessions(source.to_str().unwrap())
        .expect("import");

    let target = dir.join("out.mxtsessions");
    model
        .export_mobaxterm_sessions(target.to_str().unwrap())
        .expect("export should succeed");

    assert!(
        model.status().contains("Exported 1 session(s)"),
        "{}",
        model.status()
    );
    let mut again = model_with_temp_store("mobaxterm_export_again");
    again
        .import_mobaxterm_sessions(target.to_str().unwrap())
        .expect("re-import");
    assert_eq!(again.session_names(), vec!["web".to_string()]);
    assert!(model.export_mobaxterm_sessions(" ").is_err());
}

#[test]
fn word_span_selects_identifier_like_runs() {
    use openxterm::native_window::word_span;
    use openxterm::term_screen::TerminalBuffer;

    let mut buffer = TerminalBuffer::new(40, 1);
    buffer.feed(b"cd /var/log; tail -f app.log");
    let row = buffer.screen().styled_lines()[0].clone();
    let text: String = row.iter().map(|c| c.character).collect();

    let at = |needle: &str| text.find(needle).unwrap();
    // Path characters group into one word.
    assert_eq!(
        word_span(&row, at("/var") + 2),
        Some((at("/var"), at("log;") + 2))
    );
    // Clicking whitespace selects nothing.
    assert_eq!(word_span(&row, 2), None);
    // Punctuation like ';' is excluded from the neighboring word.
    assert_eq!(word_span(&row, at(";")), None);
    // Out of range is safe.
    assert_eq!(word_span(&row, 999), None);
}

#[test]
fn session_env_wires_askpass_only_for_password_sessions() {
    let mut model = model_with_temp_store("askpass_env");

    model.form.name = "keyed".to_string();
    model.form.host = "keyed.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.identity_file = "/home/a/.ssh/id".to_string();
    model.save_form().expect("save keyed");

    model.form.name = "pw".to_string();
    model.form.host = "pw.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.auth_method = "password".to_string();
    model.form.credential_ref = "keyring://openxterm/pw".to_string();
    model.save_form().expect("save pw");

    assert!(model.session_env("keyed").is_empty());
    assert!(model.session_env("missing").is_empty());

    let env = model.session_env("pw");
    let get = |key: &str| env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    assert!(get("SSH_ASKPASS").is_some_and(|exe| !exe.is_empty()));
    assert_eq!(get("SSH_ASKPASS_REQUIRE"), Some("force"));
    assert_eq!(get("OPENXTERM_ASKPASS_REF"), Some("keyring://openxterm/pw"));
}

#[test]
fn settings_workspace_is_selectable() {
    let mut model = model_with_temp_store("settings_section");

    model.select_section("Settings");

    assert_eq!(model.active_section(), "Settings");
    assert!(model.detail_text().contains("prefs.json"));
}

#[test]
fn conflict_free_names_suffix_before_the_extension() {
    use openxterm::native_window::conflict_free_name;

    let taken = |names: &'static [&'static str]| move |candidate: &str| names.contains(&candidate);

    // First free suffix wins; the extension stays put.
    assert_eq!(
        conflict_free_name("report.txt", taken(&[])),
        "report (1).txt"
    );
    assert_eq!(
        conflict_free_name("report.txt", taken(&["report (1).txt", "report (2).txt"])),
        "report (3).txt"
    );

    // Directories / extensionless names get a plain suffix; only the
    // last dot counts as the extension; a leading dot is a hidden file,
    // not an extension.
    assert_eq!(conflict_free_name("backups", taken(&[])), "backups (1)");
    assert_eq!(
        conflict_free_name("archive.tar.gz", taken(&[])),
        "archive.tar (1).gz"
    );
    assert_eq!(conflict_free_name(".bashrc", taken(&[])), ".bashrc (1)");
}

#[test]
fn remote_edit_local_path_stays_inside_the_edit_dir_and_is_deterministic() {
    use openxterm::native_window::remote_edit_local_path;
    use std::path::Path;

    let base = Path::new("/tmp/openxterm-test-base");
    let p1 = remote_edit_local_path(base, "prod", "/etc/nginx/nginx.conf");
    // Deterministic for the same inputs.
    assert_eq!(
        p1,
        remote_edit_local_path(base, "prod", "/etc/nginx/nginx.conf")
    );
    // Always under base/openxterm-edits/<session>/.
    let prefix = base.join("openxterm-edits").join("prod");
    assert!(p1.starts_with(&prefix), "got {p1:?}");
    // The basename is preserved (after a disambiguating hash prefix).
    let file = p1.file_name().unwrap().to_string_lossy();
    assert!(file.ends_with("-nginx.conf"), "got {file}");

    // Same basename in different remote dirs maps to distinct local files.
    let other = remote_edit_local_path(base, "prod", "/opt/app/nginx.conf");
    assert_ne!(p1, other);

    // A hostile remote path cannot escape the edit directory, and a
    // hostile session name cannot climb out either.
    let hostile = remote_edit_local_path(base, "../../etc", "../../../etc/shadow");
    assert!(
        hostile.starts_with(base.join("openxterm-edits")),
        "got {hostile:?}"
    );
    for component in hostile.strip_prefix(base).unwrap().components() {
        if let std::path::Component::Normal(part) = component {
            assert_ne!(part, "..");
        } else if matches!(component, std::path::Component::ParentDir) {
            panic!("edit path escaped with ..: {hostile:?}");
        }
    }
}

#[test]
fn transfer_progress_updates_bytes_and_percent_for_running_downloads() {
    let mut model = model_with_temp_store("transfer_progress");

    let download = model.begin_queued_transfer(FileOperationPlan::download(
        RemotePath::new("/srv/big.bin").unwrap(),
        "/tmp/big.bin",
        ConflictPolicy::Overwrite,
    ));
    // Sample progress against a known total (remote file size).
    model.update_queued_transfer_progress(download, 512, Some(2048));

    let entry = &model.transfer_entries()[0];
    let progress = entry.progress();
    assert_eq!(progress.bytes_transferred, 512);
    assert_eq!(progress.total_bytes, Some(2048));

    // Once the transfer leaves the running state, further samples are
    // ignored (no panic, no stale overwrite).
    model.finish_queued_transfer(download, "files", Ok(()));
    model.update_queued_transfer_progress(download, 999, Some(2048));
    assert_eq!(
        model.transfer_entries()[0].progress().bytes_transferred,
        512
    );
}

#[test]
fn dropped_upload_targets_map_basenames_into_the_remote_dir() {
    use openxterm::native_window::dropped_upload_targets;
    use std::path::PathBuf;

    let paths = vec![
        PathBuf::from("/home/alice/report.txt"),
        PathBuf::from("/var/log/app.log"),
    ];
    // A trailing slash on the remote dir is normalized to one separator.
    let targets = dropped_upload_targets(&paths, "/srv/incoming/");
    assert_eq!(
        targets,
        vec![
            (
                "/home/alice/report.txt".to_string(),
                "/srv/incoming/report.txt".to_string()
            ),
            (
                "/var/log/app.log".to_string(),
                "/srv/incoming/app.log".to_string()
            ),
        ]
    );

    // Paths without a usable basename (root, empty) are skipped.
    let skipped = dropped_upload_targets(&[PathBuf::from("/")], "/srv");
    assert!(skipped.is_empty());
}

#[test]
fn agent_forwarding_and_compression_round_trip_through_the_session_form() {
    let mut model = model_with_temp_store("ssh_connection_options");

    model.form.name = "opts".to_string();
    model.form.host = "host.example.com".to_string();
    model.form.username = "alice".to_string();
    model.form.agent_forwarding = true;
    model.form.compression = true;
    model.save_form().expect("save options");

    let profile = model.session("opts").expect("saved profile");
    assert!(profile.agent_forwarding);
    assert!(profile.compression);
    // The launch argv carries the flags.
    let argv = model.ssh_argv("opts").expect("argv");
    assert!(argv.contains(&"-A".to_string()));
    assert!(argv.contains(&"-C".to_string()));

    // Editing shows the state; clearing removes the flags.
    model.begin_edit("opts").expect("edit");
    assert!(model.form.agent_forwarding);
    assert!(model.form.compression);
    model.form.agent_forwarding = false;
    model.form.compression = false;
    model.save_form().expect("clear options");
    let argv = model.ssh_argv("opts").expect("argv");
    assert!(!argv.contains(&"-A".to_string()));
    assert!(!argv.contains(&"-C".to_string()));

    // Legacy profiles without the fields load with both off.
    let legacy: openxterm::sessions::SessionProfile =
        serde_json::from_str(r#"{"name":"old","host":"h","username":"u"}"#).expect("legacy");
    assert!(!legacy.agent_forwarding);
    assert!(!legacy.compression);
}

#[test]
fn known_host_removal_rewrites_the_file_atomically_with_a_backup() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-known-hosts-removal", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .expect("secure known_hosts directory fixture");
    }
    let path = dir.join("known_hosts");
    let contents = "\
stale.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
keep.example.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGt0st4Co5zY7V2Nu5irsCwG1CqsxDrdG9RmSp8Ii+ph
";
    std::fs::write(&path, contents).expect("write known_hosts");
    // The model reads the path from OPENXTERM_KNOWN_HOSTS (test hook).
    std::env::set_var("OPENXTERM_KNOWN_HOSTS", &path);

    let mut model = model_with_temp_store("known_hosts_removal");
    assert_eq!(model.known_hosts().len(), 2);

    let removed = model
        .remove_known_host_entries("stale.example.com")
        .expect("removal succeeds");
    assert_eq!(removed, 1);

    // The stale entry is gone, the other remains, and the previous file
    // is preserved as a .old backup.
    let updated = std::fs::read_to_string(&path).expect("read updated");
    assert!(!updated.contains("stale.example.com"));
    assert!(updated.contains("keep.example.com"));
    let backup_path = path.with_extension("old");
    let backup = std::fs::read_to_string(&backup_path).expect("read backup");
    assert_eq!(backup, contents);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for state_path in [&path, &backup_path] {
            assert_eq!(
                std::fs::metadata(state_path)
                    .expect("known_hosts metadata")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        assert_eq!(
            std::fs::metadata(&dir)
                .expect("known_hosts directory metadata")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
    assert_eq!(model.known_hosts().len(), 1);

    // Removing a host with no entries reports zero and leaves the file
    // (and backup) untouched.
    assert_eq!(
        model.remove_known_host_entries("missing.example.com"),
        Ok(0)
    );
    assert!(std::fs::read_to_string(&path)
        .expect("read")
        .contains("keep.example.com"));

    std::env::remove_var("OPENXTERM_KNOWN_HOSTS");
}

#[test]
fn draft_from_plan_rebuilds_every_operation_kind_for_retry() {
    use openxterm::native_window::draft_from_plan;

    let upload = FileOperationPlan::upload(
        "/tmp/a.txt",
        RemotePath::new("/srv/a.txt").unwrap(),
        ConflictPolicy::Overwrite,
    )
    .with_recursive();
    let draft = draft_from_plan("files", &upload);
    assert_eq!(draft.session_name, "files");
    assert_eq!(draft.action, SftpOperationAction::Upload);
    assert_eq!(draft.local_path, "/tmp/a.txt");
    assert_eq!(draft.remote_path, "/srv/a.txt");
    assert!(draft.recursive);
    assert_eq!(draft.conflict_policy, ConflictPolicy::Overwrite);
    // Destructive retries are pre-confirmed: the user confirmed the
    // original run.
    assert!(draft.confirmed);

    let rename = FileOperationPlan::rename(
        RemotePath::new("/srv/old").unwrap(),
        RemotePath::new("/srv/new").unwrap(),
        ConflictPolicy::Overwrite,
    );
    let draft = draft_from_plan("files", &rename);
    assert_eq!(draft.action, SftpOperationAction::Rename);
    assert_eq!(draft.remote_path, "/srv/old");
    assert_eq!(draft.new_remote_path, "/srv/new");

    let delete = FileOperationPlan::delete(RemotePath::new("/srv/gone").unwrap());
    let draft = draft_from_plan("files", &delete);
    assert_eq!(draft.action, SftpOperationAction::Delete);
    assert_eq!(draft.remote_path, "/srv/gone");
    assert!(!draft.recursive);

    // A directory delete has to keep saying so, or retrying it would reissue
    // `rm` against a directory and fail at the remote end.
    let rmdir = FileOperationPlan::delete_directory(RemotePath::new("/srv/empty").unwrap());
    let draft = draft_from_plan("files", &rmdir);
    assert_eq!(draft.action, SftpOperationAction::Delete);
    assert!(draft.recursive);
}

#[test]
fn a_remote_name_must_be_one_path_component() {
    // Whitespace is trimmed, since a trailing space in a filename is almost
    // always a typo rather than an intention.
    assert_eq!(validate_remote_name("  report.txt "), Ok("report.txt"));
    assert_eq!(validate_remote_name(".bashrc"), Ok(".bashrc"));

    for rejected in ["", "   ", "a/b", "/abs", ".", "..", "with\nnewline"] {
        assert!(
            validate_remote_name(rejected).is_err(),
            "{rejected:?} should be rejected"
        );
    }
}

#[test]
fn a_row_action_takes_its_path_from_the_row() {
    use std::path::Path;

    // The whole point of the context menu: the path is the row's, not something
    // retyped into a form that already knew it.
    let rename = entry_prompt(
        "files",
        SftpPromptAction::Rename,
        Path::new("/srv/www/old.log"),
        false,
    );
    assert_eq!(rename.session_name, "files");
    assert_eq!(rename.remote_path, "/srv/www/old.log");
    assert!(!rename.directory);
    // Seeded with the current name, so the common case is a small edit.
    assert_eq!(rename.name, "old.log");

    // A delete asks a yes/no, so there is no name to seed.
    let delete = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/logs"),
        true,
    );
    assert!(delete.name.is_empty());
    assert!(delete.directory);

    // A new folder targets the listed directory, which is what makes it land
    // beside its siblings rather than inside whichever row was right-clicked.
    let folder = new_folder_prompt("files", Path::new("/srv/www"));
    assert_eq!(folder.remote_path, "/srv/www");
    assert_eq!(folder.action, SftpPromptAction::NewFolder);
    assert!(folder.name.is_empty());
}

#[test]
fn a_rename_stays_in_its_own_directory() {
    assert_eq!(
        remote_renamed_path("/srv/www/old.log", "new.log"),
        "/srv/www/new.log"
    );
    // Directly under the root: the parent is the leading slash itself, and
    // naive prefix-slicing would produce "/new.log" only by accident.
    assert_eq!(remote_renamed_path("/old.log", "new.log"), "/new.log");
    // A trailing slash on a directory must not leave the new name nested inside
    // the directory being renamed.
    assert_eq!(
        remote_renamed_path("/srv/www/logs/", "archive"),
        "/srv/www/archive"
    );
    // A bare name stays relative, and so still resolves against the remote home.
    assert_eq!(remote_renamed_path("old.log", "new.log"), "new.log");

    assert_eq!(remote_base_name("/srv/www/old.log"), "old.log");
    assert_eq!(remote_base_name("/srv/www/logs/"), "logs");
    assert_eq!(remote_base_name("bare"), "bare");
}

#[test]
fn joining_a_remote_directory_never_doubles_the_separator() {
    assert_eq!(remote_child_path("/srv/www", "logs"), "/srv/www/logs");
    assert_eq!(remote_child_path("/srv/www/", "logs"), "/srv/www/logs");
    // The root directory is nothing but a separator, which is exactly where an
    // inline format! produces "//logs".
    assert_eq!(remote_child_path("/", "logs"), "/logs");
}

#[test]
fn deleting_a_selection_deletes_each_entry_and_recurses_only_into_directories() {
    use std::path::Path;

    let mut delete = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/a.log"),
        false,
    );
    delete.more = vec![("/srv/cache".to_string(), true)];
    delete.recursive_delete = true;
    let drafts = sftp_prompt_operations(&delete).expect("drafts");
    let paths: Vec<_> = drafts.iter().map(|d| d.remote_path.as_str()).collect();
    assert_eq!(paths, ["/srv/a.log", "/srv/cache"]);
    assert!(!drafts[0].recursive_delete);
    assert!(drafts[1].recursive_delete);
    assert!(drafts.iter().all(|d| d.confirmed));

    // Only a delete fans out.
    let mut rename = entry_prompt(
        "files",
        SftpPromptAction::Rename,
        Path::new("/srv/a.log"),
        false,
    );
    rename.name = "b.log".to_string();
    rename.more = vec![("/srv/cache".to_string(), true)];
    assert_eq!(sftp_prompt_operations(&rename).expect("rename").len(), 1);
}

#[test]
fn answering_a_prompt_is_itself_the_confirmation() {
    use std::path::Path;

    // Reaching a dialog that named the exact path *is* the confirmation the plan
    // builder asks for, so nothing else has to be ticked first.
    let mut delete = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/old.log"),
        false,
    );
    let draft = sftp_prompt_operation(&delete).expect("delete draft");
    assert_eq!(draft.action, SftpOperationAction::Delete);
    assert_eq!(draft.remote_path, "/srv/www/old.log");
    assert_eq!(draft.session_name, "files");
    assert!(draft.confirmed);
    assert!(!draft.recursive);

    // Deleting a directory has to become `rmdir` rather than `rm`.
    delete.directory = true;
    assert!(
        sftp_prompt_operation(&delete)
            .expect("directory delete draft")
            .recursive
    );

    // A rename keeps the parent directory and never silently clobbers: a rename
    // is a rename, and overwriting is a separate decision.
    let mut rename = entry_prompt(
        "files",
        SftpPromptAction::Rename,
        Path::new("/srv/www/old.log"),
        false,
    );
    rename.name = "new.log".to_string();
    let draft = sftp_prompt_operation(&rename).expect("rename draft");
    assert_eq!(draft.action, SftpOperationAction::Rename);
    assert_eq!(draft.remote_path, "/srv/www/old.log");
    assert_eq!(draft.new_remote_path, "/srv/www/new.log");
    assert_eq!(draft.conflict_policy, ConflictPolicy::FailIfExists);

    // A new folder becomes a mkdir inside the listed directory.
    let mut folder = new_folder_prompt("files", Path::new("/srv/www"));
    folder.name = "2026".to_string();
    let draft = sftp_prompt_operation(&folder).expect("mkdir draft");
    assert_eq!(draft.action, SftpOperationAction::Mkdir);
    assert_eq!(draft.remote_path, "/srv/www/2026");

    // A name that would escape the directory is refused before any plan exists,
    // rather than being resolved away into a path the user never named.
    folder.name = "../elsewhere".to_string();
    assert!(sftp_prompt_operation(&folder).is_err());
    rename.name = "..".to_string();
    assert!(sftp_prompt_operation(&rename).is_err());

    // And an unbound browser cannot act on any session.
    folder.session_name = String::new();
    folder.name = "2026".to_string();
    assert!(sftp_prompt_operation(&folder).is_err());
}

#[test]
fn a_prompted_delete_plans_without_any_further_confirmation() {
    use std::path::Path;

    let mut model = model_with_temp_store("sftp_prompt_plan");
    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    // End to end: right-click a row, answer the dialog, get a plan. The old form
    // needed a separate "Confirmed destructive action" tickbox before this
    // would build at all.
    let prompt = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/old.log"),
        false,
    );
    let draft = sftp_prompt_operation(&prompt).expect("delete draft");
    assert_eq!(
        model.sftp_operation_plan(&draft).expect("delete plan"),
        FileOperationPlan::delete(RemotePath::new("/srv/www/old.log").unwrap())
    );

    let directory = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/empty"),
        true,
    );
    let draft = sftp_prompt_operation(&directory).expect("rmdir draft");
    assert_eq!(
        model.sftp_operation_plan(&draft).expect("rmdir plan"),
        FileOperationPlan::delete_directory(RemotePath::new("/srv/www/empty").unwrap())
    );
}

#[test]
fn effective_session_color_prefers_own_then_group() {
    use std::collections::BTreeMap;
    let mut groups = BTreeMap::new();
    groups.insert("prod".to_string(), [10, 20, 30]);

    // A session's own color always wins.
    assert_eq!(
        effective_session_color(Some([1, 2, 3]), Some("prod"), &groups),
        Some([1, 2, 3])
    );
    // With no own color, inherit the group's color.
    assert_eq!(
        effective_session_color(None, Some("prod"), &groups),
        Some([10, 20, 30])
    );
    // Unknown, empty, or absent folder inherits nothing.
    assert_eq!(
        effective_session_color(None, Some("staging"), &groups),
        None
    );
    assert_eq!(effective_session_color(None, Some(""), &groups), None);
    assert_eq!(effective_session_color(None, None, &groups), None);
}

#[test]
fn contrast_text_color_picks_readable_ink() {
    use eframe::egui::Color32;
    assert_eq!(contrast_text_color([255, 255, 255]), Color32::BLACK);
    assert_eq!(contrast_text_color([0, 0, 0]), Color32::WHITE);
    assert_eq!(contrast_text_color([20, 30, 40]), Color32::WHITE);
}

#[test]
fn drop_zone_splits_row_into_before_onto_after() {
    // Row spanning y in [100, 120): top/bottom quarters reorder, middle groups.
    assert_eq!(drop_zone(102.0, 100.0, 20.0), DropZone::Before);
    assert_eq!(drop_zone(110.0, 100.0, 20.0), DropZone::Onto);
    assert_eq!(drop_zone(118.0, 100.0, 20.0), DropZone::After);
    // Degenerate height never divides by zero (rel == 0 -> Before).
    assert_eq!(drop_zone(100.0, 100.0, 0.0), DropZone::Before);
}

#[test]
fn new_group_name_avoids_collisions() {
    assert_eq!(new_group_name(&[]), "New group");
    assert_eq!(new_group_name(&["New group".to_string()]), "New group 2");
    assert_eq!(
        new_group_name(&["New group".to_string(), "New group 2".to_string()]),
        "New group 3"
    );
    // Unrelated names don't shift the base.
    assert_eq!(new_group_name(&["prod".to_string()]), "New group");
}

#[test]
fn rename_session_updates_name_and_rejects_bad_names() {
    let mut model = model_with_temp_store("rename_session");
    save_session(&mut model, "prod", "api.internal", "Work", true);
    save_session(&mut model, "staging", "s.internal", "Work", false);

    // Rename succeeds, preserving the session's other fields.
    model.rename_session("prod", "production").expect("rename");
    assert!(model.session("prod").is_none());
    let renamed = model.session("production").expect("renamed present");
    assert_eq!(renamed.folder.as_deref(), Some("Work"));
    assert!(renamed.favorite);

    // Empty or duplicate names are rejected.
    assert!(model.rename_session("production", "   ").is_err());
    assert!(model.rename_session("production", "staging").is_err());

    // Renaming to the same name is a no-op success.
    model
        .rename_session("production", "production")
        .expect("noop");
}

#[test]
fn drop_allowed_honors_group_locks() {
    use openxterm::ui_prefs::GroupLocks;
    let unlocked = GroupLocks::default();
    assert!(drop_allowed(unlocked, true));
    assert!(drop_allowed(unlocked, false));

    let no_reorder = GroupLocks {
        reorder: true,
        additions: false,
    };
    assert!(!drop_allowed(no_reorder, true)); // reordering within is blocked
    assert!(drop_allowed(no_reorder, false)); // adding from outside is fine

    let no_additions = GroupLocks {
        reorder: false,
        additions: true,
    };
    assert!(drop_allowed(no_additions, true)); // reordering within is fine
    assert!(!drop_allowed(no_additions, false)); // adding from outside blocked

    assert!(!GroupLocks::default().any());
    assert!(no_reorder.any());
}

#[test]
fn the_text_grid_reserves_a_gutter_for_the_scrollbar() {
    // Regression: `cols` used to be derived from the pane's full width, so
    // the text grid ran under egui's floating scrollbar (which allocates no
    // width of its own). The selection hit-test's right-edge bound therefore
    // excluded nothing and dragging the bar selected text.
    let char_width = 8.0;
    let full = terminal_grid_cols(800.0, char_width, 0.0);
    let gutted = terminal_grid_cols(800.0, char_width, TERMINAL_SCROLLBAR_GUTTER);
    assert!(
        gutted < full,
        "the gutter must cost at least one column ({gutted} vs {full})"
    );
    assert_eq!(gutted, ((800.0 - TERMINAL_SCROLLBAR_GUTTER) / 8.0) as usize);

    // The PTY resize path only accepts 20..=400 columns.
    assert_eq!(
        terminal_grid_cols(0.0, char_width, TERMINAL_SCROLLBAR_GUTTER),
        20
    );
    assert_eq!(terminal_grid_cols(10.0, char_width, 40.0), 20);
    assert_eq!(terminal_grid_cols(100_000.0, char_width, 0.0), 400);
    // A degenerate char width must not divide by zero.
    assert_eq!(terminal_grid_cols(800.0, 0.0, 0.0), 400);
}

#[test]
fn scrollbar_layout_is_absent_until_there_is_something_to_scroll() {
    let gutter = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(100.0, 0.0),
        eframe::egui::pos2(112.0, 400.0),
    );
    let layout = |content: f32, viewport: f32| {
        terminal_scrollbar_layout(
            gutter,
            8.0,
            0.0,
            content,
            viewport,
            TERMINAL_SCROLLBAR_ARROW,
            TERMINAL_SCROLLBAR_MIN_HANDLE,
        )
    };
    // Content fits, or is shorter than, the viewport: no bar at all.
    assert!(layout(400.0, 400.0).is_none());
    assert!(layout(200.0, 400.0).is_none());
    assert!(layout(1000.0, 0.0).is_none());
    assert!(layout(1000.0, 400.0).is_some());

    // A gutter too short for two arrows plus a usable handle draws nothing
    // rather than a degenerate sliver.
    let tiny = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(100.0, 0.0),
        eframe::egui::pos2(112.0, 30.0),
    );
    assert!(terminal_scrollbar_layout(
        tiny,
        8.0,
        0.0,
        1000.0,
        20.0,
        TERMINAL_SCROLLBAR_ARROW,
        TERMINAL_SCROLLBAR_MIN_HANDLE,
    )
    .is_none());
}

#[test]
fn scrollbar_handle_spans_the_track_from_top_to_bottom() {
    let gutter = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(100.0, 0.0),
        eframe::egui::pos2(112.0, 400.0),
    );
    let (content, viewport) = (2000.0, 400.0);
    let max = max_scroll_offset(content, viewport);
    assert_eq!(max, 1600.0);

    let at = |offset: f32| {
        terminal_scrollbar_layout(
            gutter,
            8.0,
            offset,
            content,
            viewport,
            TERMINAL_SCROLLBAR_ARROW,
            TERMINAL_SCROLLBAR_MIN_HANDLE,
        )
        .expect("scrollable")
    };

    let top = at(0.0);
    let bottom = at(max);

    // Arrows bracket the track, and the track never overlaps them.
    assert_eq!(top.up.top(), gutter.top());
    assert_eq!(top.down.bottom(), gutter.bottom());
    assert_eq!(top.track.top(), gutter.top() + TERMINAL_SCROLLBAR_ARROW);
    assert_eq!(
        top.track.bottom(),
        gutter.bottom() - TERMINAL_SCROLLBAR_ARROW
    );

    // At offset 0 the handle sits flush with the track top; at max it sits
    // flush with the track bottom. Both stay inside the track.
    assert_eq!(top.handle.top(), top.track.top());
    assert!((bottom.handle.bottom() - bottom.track.bottom()).abs() < 0.01);
    assert!(top.handle.height() >= TERMINAL_SCROLLBAR_MIN_HANDLE);

    // The handle advances monotonically with the offset.
    let mut previous = f32::NEG_INFINITY;
    for step in 0..=10 {
        let handle_top = at(max * step as f32 / 10.0).handle.top();
        assert!(handle_top > previous, "handle must advance with the offset");
        previous = handle_top;
    }

    // A short viewport over a huge scrollback still leaves a grabbable handle.
    let huge = terminal_scrollbar_layout(
        gutter,
        8.0,
        0.0,
        400_000.0,
        400.0,
        TERMINAL_SCROLLBAR_ARROW,
        TERMINAL_SCROLLBAR_MIN_HANDLE,
    )
    .expect("scrollable");
    assert!(huge.handle.height() >= TERMINAL_SCROLLBAR_MIN_HANDLE);

    // The bar is centered in the gutter and honors the animated width.
    assert!((top.handle.center().x - gutter.center().x).abs() < 0.01);
    assert!((top.handle.width() - 8.0).abs() < 0.01);
}

#[test]
fn dragging_the_handle_maps_the_pointer_to_a_scroll_offset() {
    let (content, viewport) = (2000.0, 400.0);
    let max = max_scroll_offset(content, viewport);
    let (track_top, track_height, handle_height) = (11.0, 378.0, 75.6);
    let offset_at = |pointer_y: f32, grab: f32| {
        scroll_offset_from_handle_drag(
            pointer_y,
            grab,
            track_top,
            track_height,
            handle_height,
            content,
            viewport,
        )
    };

    // Grabbing the handle's top edge and holding still must not move it.
    assert_eq!(offset_at(track_top, 0.0), 0.0);
    // Dragging past either end clamps instead of overscrolling.
    assert_eq!(offset_at(-500.0, 0.0), 0.0);
    assert_eq!(offset_at(10_000.0, 0.0), max);
    // Dragging to the track bottom reaches exactly the maximum offset.
    assert!((offset_at(track_top + track_height - handle_height, 0.0) - max).abs() < 0.01);
    // The grab point is honored: pointer 20pt lower with a 20pt grab offset
    // is the same offset, so the handle does not jump to center on grab.
    assert_eq!(offset_at(track_top + 20.0, 20.0), offset_at(track_top, 0.0));
    // Monotonic in the pointer position.
    assert!(offset_at(200.0, 0.0) > offset_at(100.0, 0.0));

    // Degenerate track (handle fills it) cannot scroll.
    assert_eq!(
        scroll_offset_from_handle_drag(500.0, 0.0, 0.0, 100.0, 100.0, content, viewport),
        0.0
    );
    // Nothing to scroll at all.
    assert_eq!(
        scroll_offset_from_handle_drag(500.0, 0.0, 0.0, 100.0, 10.0, 100.0, 400.0),
        0.0
    );
}

#[test]
fn arrow_buttons_step_the_offset_and_clamp_at_the_ends() {
    let max = 1600.0;
    assert_eq!(scroll_offset_after_arrow(800.0, 50.0, true, max), 750.0);
    assert_eq!(scroll_offset_after_arrow(800.0, 50.0, false, max), 850.0);
    // Clamped at both ends.
    assert_eq!(scroll_offset_after_arrow(10.0, 50.0, true, max), 0.0);
    assert_eq!(scroll_offset_after_arrow(max - 10.0, 50.0, false, max), max);
    // A pane with nothing to scroll stays put.
    assert_eq!(scroll_offset_after_arrow(0.0, 50.0, false, 0.0), 0.0);
}

#[test]
fn pinning_tracks_whether_the_viewport_sits_at_the_bottom() {
    // This is what replaces an unconditional stick_to_bottom(true): egui
    // re-pins to the end before honoring a programmatic offset, so dragging
    // the handle up would otherwise snap straight back down.
    let (content, viewport) = (2000.0, 400.0);
    let max = max_scroll_offset(content, viewport);
    assert!(scroll_pinned_to_bottom(max, content, viewport, 1.0));
    assert!(scroll_pinned_to_bottom(max - 0.5, content, viewport, 1.0));
    assert!(!scroll_pinned_to_bottom(max - 50.0, content, viewport, 1.0));
    assert!(!scroll_pinned_to_bottom(0.0, content, viewport, 1.0));
    // A pane whose content fits is always pinned - there is nowhere to scroll.
    assert!(scroll_pinned_to_bottom(0.0, 100.0, 400.0, 1.0));
}

#[test]
fn the_scrollbar_is_invisible_at_rest_and_reveals_arrows_on_hover() {
    // The user likes the auto-hide, so t == 0 must be fully transparent and
    // the arrows must not be sensed until the bar is actually showing.
    let (width_rest, alpha_rest, arrows_rest) = scrollbar_reveal(0.0);
    assert_eq!(alpha_rest, 0.0, "the bar must be invisible at rest");
    assert!(!arrows_rest, "arrows must stay hidden at rest");

    let (width_hover, alpha_hover, arrows_hover) = scrollbar_reveal(1.0);
    assert_eq!(alpha_hover, 1.0);
    assert!(arrows_hover, "arrows appear on mouseover");
    assert!(
        width_hover > width_rest,
        "the bar widens as it reveals ({width_rest} -> {width_hover})"
    );

    // Out-of-range animation values are clamped, not extrapolated.
    assert_eq!(scrollbar_reveal(-1.0), scrollbar_reveal(0.0));
    assert_eq!(scrollbar_reveal(2.0), scrollbar_reveal(1.0));
}

#[test]
fn typing_and_pasting_refocus_the_active_line() {
    use eframe::egui::{Event, Key, Modifiers};

    let key = |key: Key, modifiers: Modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };

    // Typing follows the prompt back down.
    assert!(events_request_scroll_to_bottom(&[Event::Text("a".into())]));
    assert!(events_request_scroll_to_bottom(&[Event::Paste(
        "hello".into()
    )]));
    // So does cursor-key navigation and line editing.
    for arrow in [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ] {
        assert!(
            events_request_scroll_to_bottom(&[key(arrow, Modifiers::NONE)]),
            "{arrow:?} should refocus the active line"
        );
    }
    for editing in [Key::Enter, Key::Backspace, Key::Home, Key::End, Key::Tab] {
        assert!(
            events_request_scroll_to_bottom(&[key(editing, Modifiers::NONE)]),
            "{editing:?} should refocus the active line"
        );
    }
    // Control chords reach the shell too (^C, ^D, ^Z), so they refocus.
    assert!(events_request_scroll_to_bottom(&[key(
        Key::C,
        Modifiers::CTRL
    )]));
}

#[test]
fn copying_and_paging_do_not_refocus_the_active_line() {
    use eframe::egui::{Event, Key, Modifiers};

    let key = |key: Key, modifiers: Modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };

    // Reading scrollback must not yank the view to the bottom. egui-winit
    // turns the copy chord into Event::Copy and emits no matching Key event.
    assert!(!events_request_scroll_to_bottom(&[Event::Copy]));
    assert!(!events_request_scroll_to_bottom(&[Event::Cut]));
    assert!(!events_request_scroll_to_bottom(&[key(
        Key::PageUp,
        Modifiers::NONE
    )]));
    assert!(!events_request_scroll_to_bottom(&[key(
        Key::PageDown,
        Modifiers::NONE
    )]));
    // Shifted paging (some apps' "page" chord) is still paging.
    assert!(!events_request_scroll_to_bottom(&[key(
        Key::PageUp,
        Modifiers::SHIFT
    )]));

    // Key releases are not input, and neither is an empty frame.
    assert!(!events_request_scroll_to_bottom(&[]));
    assert!(!events_request_scroll_to_bottom(&[Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]));
    // Pointer motion and wheel scrolling are reading gestures.
    assert!(!events_request_scroll_to_bottom(&[Event::PointerMoved(
        eframe::egui::pos2(1.0, 1.0)
    )]));
    assert!(!events_request_scroll_to_bottom(&[Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Line,
        delta: eframe::egui::vec2(0.0, -3.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }]));
    // Keys that produce no terminal input at all (F13+, unmapped) stay put.
    assert!(!events_request_scroll_to_bottom(&[key(
        Key::F20,
        Modifiers::NONE
    )]));

    // A frame that mixes paging with real typing still refocuses: the
    // keystroke is the stronger intent.
    assert!(events_request_scroll_to_bottom(&[
        key(Key::PageUp, Modifiers::NONE),
        Event::Text("x".into()),
    ]));
}

#[test]
fn each_section_describes_itself_rather_than_the_selected_one() {
    // Regression: every section view opened with `self.model.detail_text()`,
    // which read the model's *active* section. The toolbar Settings button
    // opened the Settings pop-over without changing that, so the pop-over
    // showed the Local Terminal blurb.
    assert!(section_detail_text("Settings", 0).starts_with("Settings"));
    assert!(section_detail_text("SFTP Browser", 0).starts_with("SFTP Browser"));
    assert!(section_detail_text("Network Tools", 0).contains("bounded"));
    assert!(section_detail_text("Secure Credentials", 0).contains("keyring"));
    assert!(section_detail_text("Port Forwarding", 0).contains("tunnel"));
    assert!(section_detail_text("X11 / Remote GUI", 0).contains("DISPLAY"));
    assert!(section_detail_text("Local Terminal", 0).contains("Local terminal"));
    assert_eq!(section_detail_text("nope", 0), "Unknown workspace section");

    // The session count is interpolated, and is per-call rather than global.
    assert!(section_detail_text("SSH Sessions", 3).contains("Saved SSH sessions (3)"));
    assert!(section_detail_text("SSH Sessions", 0).contains("(0)"));

    // Content-heavy sections get a roomier pop-over than the diagnostics.
    let (sessions_w, _) = section_window_size("SSH Sessions");
    let (tools_w, _) = section_window_size("Network Tools");
    assert!(sessions_w > tools_w);
    assert_eq!(
        section_window_size("SFTP Browser"),
        section_window_size("SSH Sessions")
    );
}

#[test]
fn a_local_session_needs_only_a_name_before_it_can_be_saved() {
    let mut form = SessionForm {
        kind: SessionKind::Local,
        ..Default::default()
    };

    assert_eq!(session_form_blocking_fields(&form), vec!["Name"]);
    form.name = "scratch".to_string();
    assert!(
        session_form_blocking_fields(&form).is_empty(),
        "a named local shell has nothing left to fill in"
    );
}

#[test]
fn blocking_fields_follow_the_chosen_kind() {
    let mut form = SessionForm {
        name: "box".to_string(),
        kind: SessionKind::Ssh,
        ..Default::default()
    };

    // SSH wants an endpoint; the login can come from ~/.ssh/config.
    assert_eq!(session_form_blocking_fields(&form), vec!["Host"]);

    // Telnet lets the far end prompt for the login, and its port is prefilled.
    form.kind = SessionKind::Telnet;
    assert_eq!(session_form_blocking_fields(&form), vec!["Host"]);

    // A serial console wants a device, not a host.
    form.kind = SessionKind::Serial;
    assert_eq!(session_form_blocking_fields(&form), vec!["Serial device"]);

    // A raw socket has no conventional port, so it must be told one.
    form.kind = SessionKind::RawSocket;
    form.host = "10.0.0.9".to_string();
    form.port.clear();
    assert_eq!(session_form_blocking_fields(&form), vec!["Port"]);
}

#[test]
fn the_wizard_never_blocks_on_a_field_it_does_not_show() {
    // Blocking on a hidden input would be a dead end for the user.
    for kind in SessionKind::ALL {
        let form = SessionForm {
            kind,
            ..Default::default()
        };
        let shown: Vec<&'static str> = kind
            .fields()
            .iter()
            .map(|field| session_field_label(*field))
            .collect();
        for blocking in session_form_blocking_fields(&form) {
            assert!(
                blocking == "Name" || shown.contains(&blocking),
                "{kind:?} blocks on {blocking:?}, which it never renders"
            );
        }
    }
}

#[test]
fn the_wizard_heading_names_the_step() {
    assert_eq!(
        session_wizard_heading(SessionWizardStep::ChooseKind, None),
        "Choose a session type\u{2026}"
    );
    assert_eq!(
        session_wizard_heading(SessionWizardStep::Configure(SessionKind::Serial), None),
        "New Serial session"
    );
    assert_eq!(
        session_wizard_heading(
            SessionWizardStep::Configure(SessionKind::Local),
            Some("scratch")
        ),
        "Edit Local shell session 'scratch'"
    );
}

#[test]
fn every_session_kind_has_its_own_chooser_icon() {
    // A duplicated glyph would make two rows of the chooser indistinguishable.
    let mut icons: Vec<&str> = SessionKind::ALL
        .iter()
        .map(|kind| session_kind_icon(*kind))
        .collect();
    let total = icons.len();
    icons.sort_unstable();
    icons.dedup();
    assert_eq!(icons.len(), total, "session kind icons must be distinct");
}

#[test]
fn a_saved_local_session_launches_its_own_command_and_directory() {
    let mut model = model_with_temp_store("local-session-launch");
    model.form.kind = SessionKind::Local;
    model.form.name = "build shell".to_string();
    model.form.command = "/bin/bash -l".to_string();
    model.form.working_directory = "/tmp".to_string();
    model.add_session_from_form().expect("save local session");

    match model.session_launch("build shell").expect("launch plan") {
        SessionLaunch::Terminal { argv, cwd } => {
            assert_eq!(argv, vec!["/bin/bash".to_string(), "-l".to_string()]);
            assert_eq!(cwd.as_deref(), Some("/tmp"));
        }
        other => panic!("a local session should open a terminal, got {other:?}"),
    }
}

#[test]
fn a_local_session_without_a_command_falls_back_to_the_login_shell() {
    let mut model = model_with_temp_store("local-session-default");
    model.form.kind = SessionKind::Local;
    model.form.name = "plain".to_string();
    model.add_session_from_form().expect("save local session");

    match model.session_launch("plain").expect("launch plan") {
        SessionLaunch::Terminal { argv, cwd } => {
            assert_eq!(argv, openxterm::launchers::local_shell_argv());
            assert_eq!(cwd, None);
        }
        other => panic!("expected a terminal launch, got {other:?}"),
    }
}

#[test]
fn saving_a_session_drops_settings_its_kind_does_not_use() {
    // Retyping an SSH session as a local shell must not leave its old endpoint
    // and tunnels on disk, invisible in the wizard yet still serialized.
    let mut model = model_with_temp_store("kind-normalizes");
    model.form.kind = SessionKind::Local;
    model.form.name = "scratch".to_string();
    model.form.host = "left.over.example.com".to_string();
    model.form.username = "stale".to_string();
    model.form.port_forwards = "local 8080 127.0.0.1 80".to_string();
    model.form.command = "/bin/sh".to_string();
    model.add_session_from_form().expect("save");

    let profile = model.session("scratch").expect("saved");
    assert_eq!(profile.kind, SessionKind::Local);
    assert!(profile.host.is_empty(), "host should not survive");
    assert!(profile.username.is_empty(), "username should not survive");
    assert!(
        profile.port_forwards.is_empty(),
        "forwards should not survive"
    );
    assert_eq!(profile.command.as_deref(), Some("/bin/sh"));
}

#[test]
fn an_sftp_session_opens_the_browser_rather_than_a_shell() {
    let mut model = model_with_temp_store("sftp-kind-launch");
    model.form.kind = SessionKind::Sftp;
    model.form.name = "files".to_string();
    model.form.host = "api.example.com".to_string();
    model.form.username = "deploy".to_string();
    model.add_session_from_form().expect("save");

    assert_eq!(
        model.session_launch("files").expect("launch plan"),
        SessionLaunch::Browser
    );
}

#[test]
fn the_icon_only_home_tab_carries_a_readable_accessible_name() {
    assert_eq!(HOME_TAB_ACCESSIBLE_NAME, "Home");
    // The whole point of the constant: the tab's visible label is a Phosphor
    // glyph in the private-use area, so its accessible name has to be real
    // text or assistive tech announces the raw codepoint.
    assert!(
        !HOME_TAB_ACCESSIBLE_NAME.is_empty()
            && HOME_TAB_ACCESSIBLE_NAME
                .chars()
                .all(|character| !('\u{e000}'..='\u{f8ff}').contains(&character)),
        "the Home tab's accessible name must not be an icon glyph"
    );
}

/// The shipped clipboard bindings: Ctrl+Shift+C/V for the clipboard, so Ctrl+C
/// stays free to interrupt, plus right-click paste and select-to-copy.
fn defaults() -> ClipboardBindings {
    ClipboardBindings::default()
}

/// Build the frame modifier state for a chord.
fn chord(ctrl: bool, shift: bool) -> eframe::egui::Modifiers {
    eframe::egui::Modifiers {
        ctrl,
        command: ctrl,
        shift,
        ..Default::default()
    }
}

#[test]
fn ctrl_c_reaches_the_shell_as_an_interrupt() {
    use eframe::egui::{Event, Key};

    // egui-winit swallows the copy chord into Event::Copy and emits no key
    // event, so without the rewrite a terminal never sees Ctrl+C at all.
    let rewritten = terminal_input_events(&[Event::Copy], chord(true, false), defaults());

    match rewritten.as_slice() {
        [Event::Key {
            key: Key::C,
            pressed: true,
            modifiers,
            ..
        }] => {
            assert!(modifiers.ctrl, "the synthetic press must carry ctrl");
            assert!(!modifiers.shift);
            // The byte the foreground process actually receives: ^C.
            assert_eq!(
                key_to_bytes(Key::C, *modifiers),
                Some(vec![0x03]),
                "Ctrl+C must send ^C to the pty"
            );
        }
        other => panic!("expected a synthetic Ctrl+C key press, got {other:?}"),
    }
}

/// The letter's release, which egui-winit still reports after swallowing
/// the press, with the modifiers held at that moment.
fn released(key: eframe::egui::Key, held: eframe::egui::Modifiers) -> eframe::egui::Event {
    eframe::egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: held,
    }
}

/// A chord pressed and let go within one frame (a quick tap while busy, a
/// remote desktop, xdotool) ends the frame with nothing held. Ctrl+C was
/// then lost; the letter's release says what was held.
#[test]
fn a_ctrl_c_tapped_within_one_frame_still_interrupts() {
    use eframe::egui::{Event, Key, Modifiers};

    let frame = [Event::Copy, released(Key::C, chord(true, false))];
    let rewritten = terminal_input_events(&frame, Modifiers::default(), defaults());

    match rewritten.first() {
        Some(Event::Key {
            key: Key::C,
            pressed: true,
            modifiers,
            ..
        }) => assert_eq!(key_to_bytes(Key::C, *modifiers), Some(vec![0x03])),
        other => panic!("expected a synthetic Ctrl+C key press, got {other:?}"),
    }
}

#[test]
fn a_ctrl_shift_c_tapped_within_one_frame_still_copies() {
    use eframe::egui::{Event, Key, Modifiers};

    let frame = [Event::Copy, released(Key::C, chord(true, true))];
    let rewritten = terminal_input_events(&frame, Modifiers::default(), defaults());

    assert_eq!(rewritten.first(), Some(&Event::Copy));
}

/// Only the release of the chord's own letter counts: another key let go in
/// the same frame says nothing about it.
#[test]
fn another_keys_release_does_not_decide_the_chord() {
    use eframe::egui::{Event, Key};

    let frame = [Event::Copy, released(Key::A, chord(true, true))];
    let rewritten = terminal_input_events(&frame, chord(true, false), defaults());

    assert!(matches!(
        rewritten.first(),
        Some(Event::Key {
            key: Key::C,
            pressed: true,
            ..
        })
    ));
}

#[test]
fn ctrl_x_reaches_the_shell_as_its_control_byte() {
    use eframe::egui::{Event, Key};

    let rewritten = terminal_input_events(&[Event::Cut], chord(true, false), defaults());

    match rewritten.as_slice() {
        [Event::Key {
            key: Key::X,
            modifiers,
            ..
        }] => assert_eq!(key_to_bytes(Key::X, *modifiers), Some(vec![0x18])),
        other => panic!("expected a synthetic Ctrl+X key press, got {other:?}"),
    }
}

#[test]
fn ctrl_shift_c_stays_a_copy_request() {
    use eframe::egui::Event;

    // The shifted chord is how you copy from a terminal (GNOME Terminal and
    // Konsole both use it), so it must survive as Event::Copy for the pane to
    // turn into a clipboard write.
    assert_eq!(
        terminal_input_events(&[Event::Copy], chord(true, true), defaults()),
        vec![Event::Copy]
    );
    assert_eq!(
        terminal_input_events(&[Event::Cut], chord(true, true), defaults()),
        vec![Event::Cut]
    );
}

#[test]
fn a_command_only_copy_chord_is_left_alone() {
    use eframe::egui::{Event, Modifiers};

    // macOS sends Cmd+C with `command` but not `ctrl`; rewriting that would
    // break copying there while fixing nothing on Linux.
    let mac = Modifiers {
        command: true,
        mac_cmd: true,
        ..Default::default()
    };
    assert_eq!(
        terminal_input_events(&[Event::Copy], mac, defaults()),
        vec![Event::Copy]
    );
}

#[test]
fn the_rewrite_leaves_every_other_event_untouched() {
    use eframe::egui::{Event, Key};

    // Only the three clipboard events are ever rewritten; ordinary typing and
    // key presses pass through byte for byte, in order.
    let original = vec![
        Event::Text("ls".to_string()),
        Event::Key {
            key: Key::ArrowUp,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        },
        Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        },
    ];

    for shift in [false, true] {
        for binding in [ClipboardChord::Plain, ClipboardChord::Shifted] {
            let bindings = ClipboardBindings {
                copy: binding,
                paste: binding,
                ..ClipboardBindings::default()
            };
            assert_eq!(
                terminal_input_events(&original, chord(true, shift), bindings),
                original,
                "non-clipboard events must survive {binding:?} with shift={shift}"
            );
        }
    }
}

#[test]
fn an_interrupt_follows_the_prompt_but_a_copy_does_not() {
    use eframe::egui::Event;

    // Ctrl+C makes the shell print ^C and draw a fresh prompt, so following it
    // back down is right. Ctrl+Shift+C is a read gesture mid-scrollback and
    // must leave the viewport where it is.
    let interrupt = terminal_input_events(&[Event::Copy], chord(true, false), defaults());
    assert!(
        events_request_scroll_to_bottom(&interrupt),
        "an interrupt is input to the shell, so the view should follow it"
    );

    let copy = terminal_input_events(&[Event::Copy], chord(true, true), defaults());
    assert!(
        !events_request_scroll_to_bottom(&copy),
        "copying must not yank the viewport away from what is being read"
    );
}

#[test]
fn the_shipped_clipboard_defaults_are_the_terminal_conventional_ones() {
    let shipped = ClipboardBindings::default();

    assert_eq!(shipped.copy, ClipboardChord::Shifted, "Ctrl+Shift+C copies");
    assert_eq!(
        shipped.paste,
        ClipboardChord::Shifted,
        "Ctrl+Shift+V pastes"
    );
    assert_eq!(shipped.mouse_paste, MousePaste::Right);
    assert!(shipped.copy_on_select, "select to copy is on by default");
}

#[test]
fn binding_copy_to_the_plain_chord_moves_the_interrupt_to_the_shifted_one() {
    use eframe::egui::{Event, Key};

    // What the user asked for: choosing Ctrl+C to copy has to put ^C somewhere,
    // and that somewhere is Ctrl+Shift+C.
    let plain = ClipboardBindings {
        copy: ClipboardChord::Plain,
        ..ClipboardBindings::default()
    };

    // Ctrl+C is now the clipboard action.
    assert_eq!(
        terminal_input_events(&[Event::Copy], chord(true, false), plain),
        vec![Event::Copy]
    );

    // ...and Ctrl+Shift+C carries the interrupt.
    match terminal_input_events(&[Event::Copy], chord(true, true), plain).as_slice() {
        [Event::Key {
            key: Key::C,
            modifiers,
            ..
        }] => assert_eq!(key_to_bytes(Key::C, *modifiers), Some(vec![0x03])),
        other => panic!("Ctrl+Shift+C should carry the interrupt, got {other:?}"),
    }
}

#[test]
fn the_paste_chord_is_configurable_and_its_partner_sends_quoted_insert() {
    use eframe::egui::{Event, Key};

    let text = || Event::Paste("payload".to_string());

    // Default: Ctrl+Shift+V pastes, so bare Ctrl+V is readline's quoted insert.
    assert_eq!(
        terminal_input_events(&[text()], chord(true, true), defaults()),
        vec![text()]
    );
    match terminal_input_events(&[text()], chord(true, false), defaults()).as_slice() {
        [Event::Key {
            key: Key::V,
            modifiers,
            ..
        }] => assert_eq!(key_to_bytes(Key::V, *modifiers), Some(vec![0x16])),
        other => panic!("Ctrl+V should send ^V by default, got {other:?}"),
    }

    // Bound the other way round, the two swap.
    let plain = ClipboardBindings {
        paste: ClipboardChord::Plain,
        ..ClipboardBindings::default()
    };
    assert_eq!(
        terminal_input_events(&[text()], chord(true, false), plain),
        vec![text()]
    );
    assert!(matches!(
        terminal_input_events(&[text()], chord(true, true), plain).as_slice(),
        [Event::Key { key: Key::V, .. }]
    ));
}

/// A terminal program can take an image from the clipboard itself, and is told
/// to by ^V. egui reads the image first, so the key must not end there.
#[test]
fn ctrl_v_reaches_the_shell_with_an_image_on_the_clipboard() {
    use eframe::egui::{Color32, ColorImage, Event, Key};

    let image = ColorImage::filled([1, 1], Color32::RED);
    let paste = [Event::PasteImage(std::sync::Arc::new(image))];
    match terminal_input_events(&paste, chord(true, false), defaults()).as_slice() {
        [Event::Key {
            key: Key::V,
            modifiers,
            ..
        }] => assert_eq!(key_to_bytes(Key::V, *modifiers), Some(vec![0x16])),
        other => panic!("Ctrl+V should send ^V, got {other:?}"),
    }
}

/// egui-winit makes a clipboard event of the bare Ctrl+C, X and V only. With
/// Shift they are the clipboard chords of a terminal, and came as plain keys.
#[test]
fn the_shifted_clipboard_chords_are_clipboard_events() {
    use eframe::egui::{Event, Key, Modifiers};

    let pressed = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let claimed = |event: Event, clipboard: Option<&str>| {
        let mut events = vec![event];
        claim_clipboard_chords(&mut events, || clipboard.map(str::to_string));
        events
    };
    let shifted = chord(true, true);

    assert_eq!(claimed(pressed(Key::C, shifted), None), [Event::Copy]);
    assert_eq!(claimed(pressed(Key::X, shifted), None), [Event::Cut]);
    assert_eq!(
        claimed(pressed(Key::V, shifted), Some("one\r\ntwo")),
        [Event::Paste("one\ntwo".to_string())]
    );
    // Nothing to paste: no ^V for the shell either.
    assert_eq!(claimed(pressed(Key::V, shifted), None), []);

    // Everything else is left alone, and the clipboard is not read for it.
    for event in [
        pressed(Key::T, shifted),
        pressed(Key::V, Modifiers::SHIFT),
        pressed(Key::V, Modifiers::NONE),
        released(Key::V, shifted),
        Event::Text("v".to_string()),
    ] {
        let mut events = vec![event.clone()];
        claim_clipboard_chords(&mut events, || panic!("read for {event:?}"));
        assert_eq!(events, [event]);
    }

    // And from there on as before: by default the shifted chord is the
    // clipboard's, and bound the other way round it is the shell's.
    let frame = claimed(pressed(Key::V, shifted), Some("payload"));
    assert_eq!(terminal_input_events(&frame, shifted, defaults()), frame);
    let plain = ClipboardBindings {
        paste: ClipboardChord::Plain,
        ..ClipboardBindings::default()
    };
    assert!(matches!(
        terminal_input_events(&frame, shifted, plain).as_slice(),
        [Event::Key { key: Key::V, .. }]
    ));
}

#[test]
fn each_chord_pair_always_offers_both_the_clipboard_and_the_control_byte() {
    // The invariant behind the setting: whichever way a pair is bound, exactly
    // one half is the clipboard action and the other reaches the terminal.
    // Neither choice can leave a key doing nothing.
    for chord_binding in ClipboardChord::ALL {
        let shifted = chord_binding.is_clipboard(true);
        let plain = chord_binding.is_clipboard(false);
        assert_ne!(
            shifted, plain,
            "{chord_binding:?} must split the pair, not claim or drop both"
        );
    }
}

#[test]
fn the_copy_chord_setting_does_not_disturb_pasting() {
    use eframe::egui::Event;

    // The two pairs are independent settings; rebinding copy must not move
    // paste along with it.
    let swapped_copy = ClipboardBindings {
        copy: ClipboardChord::Plain,
        ..ClipboardBindings::default()
    };
    let text = Event::Paste("payload".to_string());

    assert_eq!(
        terminal_input_events(std::slice::from_ref(&text), chord(true, true), swapped_copy),
        vec![text],
        "paste is still bound to the shifted chord"
    );
}

#[test]
fn the_first_click_of_a_double_click_does_not_start_a_rename() {
    // The bug: egui reports clicked() on the first press and double_clicked()
    // on the second, on *different frames*. A rename fired straight from
    // clicked() therefore opened the editor before anything could know a
    // second click was coming.
    let selected = true;

    // Frame 1 - first press of a double-click on the already-selected row.
    let first = session_row_click(true, false, selected, 10.0);
    assert_eq!(
        first,
        SessionRowAction::DeferRename(10.0),
        "the click must only be remembered, never rename immediately"
    );

    // Frame 2 - the second press lands well inside the double-click window.
    let second = session_row_click(false, true, selected, 10.12);
    assert_eq!(second, SessionRowAction::Open, "a double-click opens");

    // The remembered click never came due, so no rename was ever started.
    assert!(
        !pending_rename_due(10.0, 10.12),
        "the deferred rename must still be waiting when the second click lands"
    );
}

#[test]
fn a_slow_second_click_on_the_selected_row_renames_it() {
    // Deliberate slow click: press, wait past the double-click window, and the
    // remembered click is promoted to an inline rename.
    let action = session_row_click(true, false, true, 4.0);
    assert_eq!(action, SessionRowAction::DeferRename(4.0));

    assert!(!pending_rename_due(4.0, 4.0), "not due on the same frame");
    assert!(
        !pending_rename_due(4.0, 4.2),
        "still inside egui's 0.3s window"
    );
    // Just past the grace rather than exactly on it: `4.0 + 0.35` does not
    // subtract back to exactly 0.35 in f64, and a frame landing precisely on
    // the boundary would simply come due one frame later anyway.
    assert!(
        pending_rename_due(4.0, 4.0 + RENAME_CLICK_GRACE + 0.01),
        "due once the window has passed"
    );
    assert!(pending_rename_due(4.0, 5.0));
}

#[test]
// Deliberately an assertion between two constants: it pins the relationship
// the whole fix depends on, so lowering RENAME_CLICK_GRACE below egui's window
// fails here rather than silently reintroducing the race.
#[allow(clippy::assertions_on_constants)]
fn the_rename_grace_outlasts_eguis_double_click_window() {
    // If the grace were shorter than egui's own 0.3s double-click delay, a
    // slightly slow double-click would still land on a rename box.
    const EGUI_MAX_DOUBLE_CLICK_DELAY: f64 = 0.3;
    assert!(
        RENAME_CLICK_GRACE > EGUI_MAX_DOUBLE_CLICK_DELAY,
        "a deferred rename must not come due while a double-click is still possible"
    );
}

#[test]
fn clicking_an_unselected_row_selects_it_without_arming_a_rename() {
    assert_eq!(
        session_row_click(true, false, false, 1.0),
        SessionRowAction::Select,
        "the first click on a row only selects it"
    );
}

#[test]
fn a_double_click_opens_the_session_whether_or_not_it_was_selected() {
    // The user's ask: double-clicking a saved session opens it. That must hold
    // on the unselected row too, not just the already-selected one.
    for selected in [false, true] {
        assert_eq!(
            session_row_click(false, true, selected, 2.0),
            SessionRowAction::Open,
            "double-click should open (selected={selected})"
        );
    }
}

#[test]
fn an_idle_frame_leaves_a_deferred_rename_alone() {
    // Frames with no click at all must not cancel the pending rename, or the
    // very next repaint would discard it before it could come due.
    assert_eq!(
        session_row_click(false, false, true, 3.0),
        SessionRowAction::Nothing
    );
}

#[test]
fn repeated_click_then_double_click_never_gets_stuck_renaming() {
    // The reported symptom: alternating single and double clicks fell into a
    // loop where the double-click's first press was read as a rename. Replay
    // several rounds and assert no round ever produces an immediate rename.
    let mut time = 0.0;
    for round in 0..5 {
        // Single click selects (row starts unselected each round).
        assert_eq!(
            session_row_click(true, false, false, time),
            SessionRowAction::Select,
            "round {round}"
        );
        time += 0.05;

        // Now double-click the selected row: first press defers, second opens.
        let deferred = session_row_click(true, false, true, time);
        assert_eq!(
            deferred,
            SessionRowAction::DeferRename(time),
            "round {round}"
        );
        let armed_at = time;
        time += 0.1;
        assert_eq!(
            session_row_click(false, true, true, time),
            SessionRowAction::Open,
            "round {round}"
        );
        assert!(
            !pending_rename_due(armed_at, time),
            "round {round}: the deferred rename must not have fired"
        );
        time += 1.0;
    }
}

#[test]
fn every_theme_has_a_palette_to_preview_stock_ones_included() {
    use openxterm::ui_prefs::UiTheme;

    // The gallery draws every scheme from the same ten slots, so a theme that
    // could not answer for its own colors would be a card-shaped hole.
    for theme in UiTheme::ALL {
        let palette = chrome_palette_for(theme, true);
        // Not all-black: that is what an unanswered palette would look like.
        assert_ne!(
            palette.swatches(),
            [[0, 0, 0]; 5],
            "{} previews as nothing",
            theme.label()
        );
    }
    // `System` is read off the desktop rather than from `is_dark`'s neutral
    // default, so the card shows what the window will actually look like.
    assert!(chrome_palette_for(UiTheme::System, true).dark);
    assert!(!chrome_palette_for(UiTheme::System, false).dark);
    // A theme with a palette of its own ignores the desktop entirely.
    assert_eq!(
        chrome_palette_for(UiTheme::SlateDark, true),
        chrome_palette_for(UiTheme::SlateDark, false)
    );
}

#[test]
fn the_chrome_gallery_offers_every_theme_and_knows_the_old_names() {
    use openxterm::ui_prefs::{UiPrefs, UiTheme};

    let mut prefs = UiPrefs::default();
    let cards = ui_theme_cards(&prefs, true);
    assert_eq!(cards.len(), UiTheme::ALL.len());

    // Every key resolves back to the theme it names, which is what makes a
    // click on a card selectable at all.
    for (card, theme) in cards.iter().zip(UiTheme::ALL) {
        assert_eq!(UiTheme::from_stored_name(&card.key), theme);
        assert_eq!(card.label, theme.label());
        assert_eq!(card.section, theme.group().label());
        assert!(!card.custom);
        assert_eq!(card.swatches.len(), 5);
    }
    // Someone who looks for a scheme that is gone finds what it became.
    let plum = cards
        .iter()
        .find(|card| card.label == "Plum Dark")
        .expect("Plum Dark");
    assert!(plum.formerly.iter().any(|name| name == "Dracula"));
    assert!(cards.iter().any(|card| !card.dark));

    // A user's own schemes land in their own section, marked as theirs.
    prefs
        .custom_ui_themes
        .push(openxterm::ui_prefs::CustomUiThemeConfig {
            name: "Mine".to_string(),
            ..openxterm::ui_prefs::CustomUiThemeConfig::default()
        });
    let cards = ui_theme_cards(&prefs, true);
    let mine = cards.last().expect("a card");
    assert!(mine.custom);
    assert_eq!(mine.label, "Mine");
    assert_eq!(mine.section, "Your schemes");
    assert_eq!(mine.key, "custom:Mine");
}

#[test]
fn a_custom_chrome_scheme_cannot_be_mistaken_for_a_built_in() {
    use openxterm::ui_prefs::{CustomUiThemeConfig, UiPrefs, UiTheme};

    // The editor refuses a name clashing with a built-in's *label*
    // ("Slate Dark"), which leaves its on-disk name ("SlateDark") free
    // to be taken - and that is what a gallery key would otherwise be. Without
    // the prefix, clicking this card would select the built-in and outline the
    // wrong one.
    let clashing = UiTheme::SlateDark.stored_name();
    assert_ne!(clashing, UiTheme::SlateDark.label());
    let prefs = UiPrefs {
        custom_ui_themes: vec![CustomUiThemeConfig {
            name: clashing.to_string(),
            ..CustomUiThemeConfig::default()
        }],
        ..UiPrefs::default()
    };
    let cards = ui_theme_cards(&prefs, true);
    let keys: Vec<&str> = cards.iter().map(|card| card.key.as_str()).collect();
    assert_eq!(
        keys.iter().filter(|key| **key == clashing).count(),
        1,
        "the built-in's key is no longer unique"
    );
    assert!(keys.contains(&"custom:SlateDark"));
    // Every key in the gallery is unique, which is what makes a click and the
    // selection outline resolve to one card.
    let unique: std::collections::HashSet<&str> = keys.iter().copied().collect();
    assert_eq!(unique.len(), keys.len());
}

#[test]
fn the_terminal_gallery_previews_the_whole_palette() {
    use openxterm::ui_prefs::UiPrefs;

    let mut prefs = UiPrefs::default();
    let cards = terminal_scheme_cards(&prefs);
    assert_eq!(cards.len(), openxterm::term_render::builtin_themes().len());

    for card in &cards {
        // Background, foreground, then the sixteen slots - the layout the card
        // painter reads by the same constants.
        assert_eq!(card.swatches.len(), TERMINAL_CARD_ANSI + 16);
        assert!(!card.custom);
    }
    // A card previews the scheme itself, under the section its window scheme is
    // in, and the default comes first.
    let scheme = &openxterm::color_schemes::COLOR_SCHEMES[0];
    let default = cards.first().expect("a card");
    assert_eq!(default.label, UiPrefs::default().terminal_theme);
    assert_eq!(default.section, "Standard");
    assert_eq!(default.swatches[TERMINAL_CARD_BACKGROUND], scheme.page);
    assert_eq!(default.swatches[TERMINAL_CARD_FOREGROUND], scheme.text);
    assert_eq!(default.swatches[TERMINAL_CARD_ANSI..], scheme.ansi);

    prefs
        .custom_themes
        .push(openxterm::ui_prefs::CustomThemeConfig {
            name: "Mine".to_string(),
            ..openxterm::ui_prefs::CustomThemeConfig::default()
        });
    let cards = terminal_scheme_cards(&prefs);
    let mine = cards.last().expect("a card");
    assert!(mine.custom);
    assert_eq!(mine.section, "Your schemes");
    // The gallery's key is what `prefs.terminal_theme` stores, so picking a
    // card is a direct assignment.
    assert_eq!(mine.key, "Mine");
}

#[test]
fn an_accent_override_moves_the_pressed_state_with_it() {
    use eframe::egui;
    use openxterm::ui_prefs::UiTheme;

    let base = visuals_for(UiTheme::SlateDark, true);
    // No override is the identity, so an install that never sets one is
    // untouched by the feature existing.
    let untouched = with_accent_override(visuals_for(UiTheme::SlateDark, true), None);
    assert_eq!(untouched.hyperlink_color, base.hyperlink_color);
    assert_eq!(
        untouched.widgets.active.weak_bg_fill,
        base.widgets.active.weak_bg_fill
    );

    let pink = [255, 0, 128];
    let recolored = with_accent_override(visuals_for(UiTheme::SlateDark, true), Some(pink));
    let expected = egui::Color32::from_rgb(255, 0, 128);
    assert_eq!(recolored.hyperlink_color, expected);
    assert_eq!(recolored.selection.stroke.color, expected);
    // The pressed fill is derived from the accent everywhere else. Leaving it
    // behind would make the override read as a bug: links and selection change
    // and the button you just pressed does not.
    assert_ne!(
        recolored.widgets.active.weak_bg_fill,
        base.widgets.active.weak_bg_fill
    );
    // But it is pulled *toward* the accent, not replaced by it, so a label
    // still reads on a pressed button.
    assert_ne!(recolored.widgets.active.weak_bg_fill, expected);
    // Everything not about the accent is left alone.
    assert_eq!(recolored.panel_fill, base.panel_fill);
    assert_eq!(recolored.window_fill, base.window_fill);
    assert_eq!(
        recolored.widgets.inactive.weak_bg_fill,
        base.widgets.inactive.weak_bg_fill
    );

    // It reaches the stock themes too, which have no palette to override.
    let stock = with_accent_override(visuals_for(UiTheme::Dark, true), Some(pink));
    assert_eq!(stock.hyperlink_color, expected);
}

#[test]
fn every_settings_page_has_a_distinct_icon_covered_by_the_font_test() {
    // The pages, their labels and their summaries are the catalog's - see
    // `tests/settings_catalog.rs`. What is left here is the glyph, which is
    // the only part of a page that is a drawing decision.
    //
    // Each icon must be listed in UI_ICON_GLYPHS, or nothing proves it
    // rasterizes as an icon rather than as a Powerline separator - which is
    // exactly how the Fullscreen padlock slipped through.
    let mut icons = std::collections::HashSet::new();
    for page in SettingsPage::ALL {
        let icon = settings_page_icon(page);
        assert!(!icon.is_empty(), "{page:?} has no icon");
        assert!(icons.insert(icon), "duplicate icon on {page:?}");
        assert!(
            UI_ICON_GLYPHS.iter().any(|(_, glyph)| *glyph == icon),
            "{page:?}'s icon is not covered by the font resolution test"
        );
    }
}

#[test]
fn every_listing_kind_has_a_distinct_icon_covered_by_the_font_test() {
    use openxterm::file_browser::EntryKind;

    let kinds = [
        EntryKind::Directory,
        EntryKind::File,
        EntryKind::Symlink,
        EntryKind::Other,
    ];
    let mut icons = std::collections::HashSet::new();
    for kind in kinds {
        let icon = file_entry_icon(kind);
        assert!(icons.insert(icon), "{kind:?} reuses another kind's icon");
        assert!(
            UI_ICON_GLYPHS.iter().any(|(_, glyph)| *glyph == icon),
            "{kind:?}'s icon is not covered by the font resolution test"
        );
        assert!(!entry_kind_label(kind).is_empty());
    }
}

/// Build a listing entry for summary tests.
fn entry(name: &str, kind: openxterm::file_browser::EntryKind, size: u64) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_string(),
        kind,
        size,
        permissions: None,
        symlink_target: None,
        modified: None,
    }
}

#[test]
fn a_directory_summary_distinguishes_empty_from_populated() {
    use openxterm::file_browser::EntryKind;

    // The reason this exists: an empty directory and a failed listing both
    // render as nothing but column headers, so the footer has to say which.
    assert_eq!(directory_summary(&[]), "empty directory");

    let dir = entry("src", EntryKind::Directory, 0);
    let one = entry("a.txt", EntryKind::File, 512);
    assert_eq!(directory_summary(&[&dir]), "1 folder");
    assert_eq!(directory_summary(&[&one]), "1 file \u{b7} 512 B");
}

#[test]
fn a_directory_summary_counts_folders_files_and_total_size() {
    use openxterm::file_browser::EntryKind;

    let a = entry("src", EntryKind::Directory, 0);
    let b = entry("docs", EntryKind::Directory, 0);
    let c = entry("a.txt", EntryKind::File, 1024);
    let d = entry("b.bin", EntryKind::File, 1024);
    let e = entry("link", EntryKind::Symlink, 0);
    let summary = directory_summary(&[&a, &b, &c, &d, &e]);

    // Folders first, then files, then the size of the non-directory entries.
    assert!(summary.starts_with("2 folders"), "{summary}");
    assert!(summary.contains("3 files"), "{summary}");
    assert!(summary.contains("2.0 KiB"), "{summary}");
    // Directories contribute no bytes, so their size never inflates the total.
    let without_dirs = directory_summary(&[&c, &d, &e]);
    assert!(without_dirs.contains("2.0 KiB"), "{without_dirs}");
}

#[test]
fn a_missing_modified_time_shows_a_dash_not_just_now() {
    use std::time::{Duration, SystemTime};

    // Some SFTP servers omit mtime. Falling back to the epoch would label
    // every such file with a decades-old age; falling back to `now` would
    // claim it was just touched. Neither is honest.
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000);
    assert_eq!(modified_label(None, now), "\u{2014}");

    let recent = now - Duration::from_secs(30);
    assert_eq!(modified_label(Some(recent), now), "just now");
    let hours = now - Duration::from_secs(7_200);
    assert_eq!(modified_label(Some(hours), now), "2h ago");
    // A timestamp in the future must not panic or underflow.
    let future = now + Duration::from_secs(3_600);
    assert_eq!(modified_label(Some(future), now), "just now");
}

#[test]
fn a_saved_transcript_filename_is_a_single_safe_path_component() {
    // A tab title is arbitrary text from the remote host's window-title escape
    // sequence, so it must never be able to steer where the file lands.
    for hostile in [
        "../../etc/passwd",
        "/etc/shadow",
        "..",
        "a/b/c",
        "with spaces",
        "tab\tand\nnewline",
        "nul\0byte",
    ] {
        let name = terminal_text_filename(hostile, 1_700_000_000);
        assert!(!name.contains('/'), "{hostile:?} produced {name:?}");
        assert!(!name.contains('\0'), "{hostile:?} produced {name:?}");
        assert!(!name.contains(".."), "{hostile:?} produced {name:?}");
        assert!(name.starts_with("openxterm-"), "{name:?}");
        assert!(name.ends_with(".txt"), "{name:?}");
        assert_eq!(
            std::path::Path::new(&name).components().count(),
            1,
            "{name:?} must be one path component"
        );
    }
}

#[test]
fn a_saved_transcript_filename_keeps_the_title_and_a_timestamp() {
    let name = terminal_text_filename("prod-api", 1_700_000_000);
    assert_eq!(name, "openxterm-prod-api-1700000000.txt");

    // Two saves of the same tab at different seconds cannot collide.
    assert_ne!(
        terminal_text_filename("prod-api", 1_700_000_000),
        terminal_text_filename("prod-api", 1_700_000_001)
    );

    // An unnamed or fully-stripped title still yields a usable name.
    assert_eq!(terminal_text_filename("", 7), "openxterm-terminal-7.txt");
    assert_eq!(terminal_text_filename("///", 7), "openxterm-terminal-7.txt");
}

#[test]
fn a_saved_transcript_filename_is_length_bounded() {
    // Filesystems cap a single component at 255 bytes; a long window title
    // must not push the name past that.
    let name = terminal_text_filename(&"x".repeat(500), 1_700_000_000);
    assert!(name.len() < 120, "{} chars", name.len());
}

#[test]
fn a_gradient_is_lighter_at_the_top_than_the_bottom() {
    use eframe::egui::Color32;

    // Lit from above is the cue that makes a surface read as raised; inverting
    // it would make every panel look pressed in.
    let base = Color32::from_rgb(40, 42, 48);
    let (top, bottom) = gradient_stops(base, true, GRADIENT_STRENGTH);
    assert!(top.r() > base.r() && top.g() > base.g() && top.b() > base.b());
    assert!(bottom.r() < base.r() && bottom.g() < base.g() && bottom.b() < base.b());
}

#[test]
fn a_gradient_stays_subtle_and_shallower_on_light_themes() {
    use eframe::egui::Color32;

    // The same delta that reads as subtle against a dark panel reads as dirty
    // against a near-white one, so light themes get a shallower ramp.
    let base = Color32::from_rgb(128, 128, 128);
    let (dark_top, dark_bottom) = gradient_stops(base, true, GRADIENT_STRENGTH);
    let (light_top, light_bottom) = gradient_stops(base, false, GRADIENT_STRENGTH);

    let spread = |top: Color32, bottom: Color32| top.r() as i32 - bottom.r() as i32;
    assert!(
        spread(light_top, light_bottom) < spread(dark_top, dark_bottom),
        "light themes should ramp less"
    );
    // Subtle means subtle: a surface gradient must never span more than a few
    // percent of the range, or it stops looking like lighting.
    assert!(
        spread(dark_top, dark_bottom) < 40,
        "gradient spread {} is too strong",
        spread(dark_top, dark_bottom)
    );
}

#[test]
fn gradient_stops_never_wrap_at_the_extremes() {
    use eframe::egui::Color32;

    // Pure black and pure white are where naive arithmetic underflows or
    // overflows a u8 and the gradient inverts.
    for base in [Color32::BLACK, Color32::WHITE] {
        for dark in [true, false] {
            let (top, bottom) = gradient_stops(base, dark, GRADIENT_STRENGTH);
            assert!(top.r() >= bottom.r(), "{base:?} dark={dark} inverted");
        }
    }

    // An absurd strength is clamped rather than producing garbage.
    let (top, bottom) = gradient_stops(Color32::from_rgb(80, 80, 80), true, 99.0);
    assert!(top.r() >= bottom.r());
}

/// The vertices of a gradient mesh, or an empty vec for any other shape.
fn gradient_vertices(shape: &eframe::egui::Shape) -> Vec<eframe::egui::epaint::Vertex> {
    match shape {
        eframe::egui::Shape::Mesh(mesh) => mesh.vertices.clone(),
        _ => Vec::new(),
    }
}

#[test]
fn a_rounded_gradient_stays_within_its_rect() {
    use eframe::egui::{Color32, CornerRadius, Rect};

    // A square gradient behind a rounded button spills past the outline at the
    // corners, so this one follows the rounding - which is only worth anything
    // if it also never reaches outside the rect it was given.
    let rect = Rect::from_min_size([12.0, 30.0].into(), [90.0, 24.0].into());
    let shape =
        rounded_vertical_gradient(rect, CornerRadius::same(4), Color32::WHITE, Color32::BLACK);
    let vertices = gradient_vertices(&shape);
    assert!(!vertices.is_empty(), "expected a mesh");
    for vertex in &vertices {
        assert!(
            rect.expand(0.001).contains(vertex.pos),
            "{:?} escaped {rect:?}",
            vertex.pos
        );
    }

    // A radius larger than the rect would make opposite arcs cross; it is
    // clamped instead of inverting the outline.
    let huge = rounded_vertical_gradient(
        rect,
        CornerRadius::same(255),
        Color32::WHITE,
        Color32::BLACK,
    );
    for vertex in gradient_vertices(&huge) {
        assert!(rect.expand(0.001).contains(vertex.pos));
    }

    // An empty rect has no surface to shade.
    let empty = rounded_vertical_gradient(
        Rect::from_min_size([0.0, 0.0].into(), [0.0, 0.0].into()),
        CornerRadius::ZERO,
        Color32::WHITE,
        Color32::BLACK,
    );
    assert!(gradient_vertices(&empty).is_empty());
}

#[test]
fn a_rounded_gradient_colors_every_vertex_by_its_own_height() {
    use eframe::egui::{Color32, CornerRadius, Rect};

    // What makes the ramp exact rather than approximated: the color is linear in
    // y and each vertex carries its true value there, so the tessellator's
    // barycentric interpolation reproduces it however coarsely the arcs are
    // stepped. Squaring the corners must not need a special case either.
    let rect = Rect::from_min_size([0.0, 100.0].into(), [40.0, 20.0].into());
    for rounding in [CornerRadius::ZERO, CornerRadius::same(3)] {
        let shape = rounded_vertical_gradient(rect, rounding, Color32::WHITE, Color32::BLACK);
        let vertices = gradient_vertices(&shape);
        assert!(!vertices.is_empty(), "expected a mesh for {rounding:?}");
        for vertex in &vertices {
            let t = (vertex.pos.y - rect.top()) / rect.height();
            let expected = (255.0 * (1.0 - t)).round() as i32;
            assert!(
                (vertex.color.r() as i32 - expected).abs() <= 1,
                "{:?} at t={t} should be about {expected}",
                vertex.color
            );
        }
        // Lit at the top, shaded at the bottom - inverting it would make every
        // surface look pressed in.
        let top = vertices
            .iter()
            .filter(|v| v.pos.y <= rect.top() + 0.001)
            .map(|v| v.color.r())
            .max();
        let bottom = vertices
            .iter()
            .filter(|v| v.pos.y >= rect.bottom() - 0.001)
            .map(|v| v.color.r())
            .min();
        assert_eq!((top, bottom), (Some(255), Some(0)), "{rounding:?}");
    }
}

#[test]
fn a_pressed_surface_inverts_the_ramp_and_drops_the_highlight() {
    use eframe::egui::{Color32, CornerRadius, Rect};

    let rect = Rect::from_min_size([0.0, 0.0].into(), [80.0, 22.0].into());
    let base = Color32::from_rgb(40, 44, 52);
    let shade = |pressed| {
        raised_surface_shapes(
            rect,
            CornerRadius::same(2),
            base,
            true,
            BUTTON_GRADIENT_STRENGTH,
            pressed,
        )
    };

    // Idle: an anti-aliased base fill, the gradient, then the lit top edge. The
    // base fill is what keeps the un-feathered mesh from aliasing at the
    // corners, so it must be there and must be under the gradient.
    let idle = shade(false);
    assert_eq!(idle.len(), 3);
    assert!(matches!(idle[0], eframe::egui::Shape::Rect(_)));
    assert!(matches!(idle[1], eframe::egui::Shape::Mesh(_)));
    assert!(matches!(idle[2], eframe::egui::Shape::LineSegment { .. }));

    // Pressed: no highlight, because a lit top edge contradicts a surface that
    // is supposed to read as pushed in.
    let pressed = shade(true);
    assert_eq!(pressed.len(), 2);

    // And the ramp runs the other way.
    let top_of = |shapes: &[eframe::egui::Shape]| {
        gradient_vertices(&shapes[1])
            .iter()
            .filter(|v| v.pos.y <= rect.top() + 0.001)
            .map(|v| v.color.r())
            .max()
            .expect("a top vertex")
    };
    assert!(
        top_of(&pressed) < top_of(&idle),
        "pressed {} should start darker than idle {}",
        top_of(&pressed),
        top_of(&idle)
    );
}

#[test]
fn a_button_ramps_harder_than_a_panel_but_stays_subtle() {
    use eframe::egui::Color32;

    // A panel is hundreds of pixels tall, so a shallow ramp still reads as
    // lighting across it; a button two dozen pixels tall needs more separation
    // before it reads as raised at all.
    const { assert!(BUTTON_GRADIENT_STRENGTH > GRADIENT_STRENGTH) };

    // Still lighting, not decoration: the same bound the panel gradient is held
    // to.
    let base = Color32::from_rgb(128, 128, 128);
    let (top, bottom) = gradient_stops(base, true, BUTTON_GRADIENT_STRENGTH);
    let spread = top.r() as i32 - bottom.r() as i32;
    assert!(spread > 0 && spread < 40, "button spread {spread} is wrong");
}

#[test]
fn turning_gradients_off_is_persisted_and_on_by_default() {
    // The user asked for gradients with a way to switch them off, so on is the
    // default and off has to survive a restart.
    assert!(openxterm::ui_prefs::UiPrefs::default().gradients);
    let legacy: openxterm::ui_prefs::UiPrefs =
        serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(
        legacy.gradients,
        "a prefs file predating the field should still get gradients"
    );

    let off = openxterm::ui_prefs::UiPrefs {
        gradients: false,
        ..Default::default()
    };
    let decoded: openxterm::ui_prefs::UiPrefs =
        serde_json::from_str(&serde_json::to_string(&off).expect("encode")).expect("decode");
    assert!(!decoded.gradients);
}

#[test]
fn deleting_a_directorys_contents_is_a_separate_opt_in() {
    use std::path::Path;

    // Emptying a directory is a much larger action than removing an empty one,
    // so the prompt never assumes it: `rmdir` refusing a non-empty directory is
    // a safety net and the default keeps it.
    let mut prompt = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/logs"),
        true,
    );
    assert!(!prompt.recursive_delete, "recursion must start off");
    let draft = sftp_prompt_operation(&prompt).expect("plain directory delete");
    assert!(draft.recursive, "the target is still a directory");
    assert!(!draft.recursive_delete);
    assert!(!draft.is_recursive_delete());

    prompt.recursive_delete = true;
    let draft = sftp_prompt_operation(&prompt).expect("recursive delete");
    assert!(draft.is_recursive_delete());
    assert_eq!(draft.remote_path, "/srv/www/logs");
    assert!(draft.confirmed);

    // A file has no contents, so the flag must not survive onto one - a stale
    // tick from a previous directory would otherwise change what `rm` means.
    let mut file = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/one.log"),
        false,
    );
    file.recursive_delete = true;
    let draft = sftp_prompt_operation(&file).expect("file delete");
    assert!(!draft.is_recursive_delete());
}

#[test]
fn a_recursive_delete_is_refused_by_the_pure_plan_builder() {
    use std::path::Path;

    let mut model = model_with_temp_store("sftp_recursive_delete");
    model.form.name = "files".to_string();
    model.form.host = "files.internal".to_string();
    model.form.username = "deploy".to_string();
    model.form.remote_directory = "/srv/www".to_string();
    model.save_form().expect("save remote session");

    // A recursive delete is the one operation that cannot be planned without
    // asking the remote host what is there. The pure builder refuses it rather
    // than silently downgrading to an `rmdir` that would fail, or to an empty
    // plan that would quietly succeed at doing nothing.
    let mut prompt = entry_prompt(
        "files",
        SftpPromptAction::Delete,
        Path::new("/srv/www/logs"),
        true,
    );
    prompt.recursive_delete = true;
    let draft = sftp_prompt_operation(&prompt).expect("recursive delete draft");
    let error = model
        .sftp_operation_plan(&draft)
        .expect_err("the pure builder cannot expand a tree");
    assert!(
        error.contains("expanded against the remote listing"),
        "{error}"
    );

    // The non-recursive form still plans normally.
    prompt.recursive_delete = false;
    let draft = sftp_prompt_operation(&prompt).expect("plain directory delete draft");
    assert_eq!(
        model.sftp_operation_plan(&draft).expect("rmdir plan"),
        FileOperationPlan::delete_directory(RemotePath::new("/srv/www/logs").unwrap())
    );
}

#[test]
fn retrying_a_delete_tree_re_walks_rather_than_reusing_stale_paths() {
    use openxterm::native_window::draft_from_plan;

    // By the time a failed tree delete is retried, some of the enumerated paths
    // are already gone and the survivors may not be the same set, so the draft
    // carries the root and the walk happens again.
    let plan = FileOperationPlan::DeleteTree {
        root: RemotePath::new("/srv/www/logs").unwrap(),
        files: vec![RemotePath::new("/srv/www/logs/one.log").unwrap()],
        directories: vec![RemotePath::new("/srv/www/logs").unwrap()],
    };
    let draft = draft_from_plan("files", &plan);

    assert_eq!(draft.action, SftpOperationAction::Delete);
    assert_eq!(draft.remote_path, "/srv/www/logs");
    assert!(draft.is_recursive_delete());
    // Pre-confirmed, because the user already confirmed the original run.
    assert!(draft.confirmed);
}

#[test]
fn a_session_panes_directory_only_moves_its_own_browser() {
    use openxterm::native_window::CwdFollowTarget;
    use openxterm::workspace_state::TabOrigin;

    let session = TabOrigin::Session {
        name: "prod".to_string(),
    };
    // A session pane runs ssh, so its directory is on the far end. Nothing local
    // is consulted, which is why the existence probe below always says no.
    assert_eq!(
        cwd_follow_target(Some(&session), Some("prod"), "/srv/www", |_| false),
        CwdFollowTarget::Remote("/srv/www".to_string())
    );

    // The browser on screen belongs to a different session: moving it would show
    // prod's path against staging's filesystem.
    assert_eq!(
        cwd_follow_target(Some(&session), Some("staging"), "/srv/www", |_| false),
        CwdFollowTarget::Ignore
    );
    // Nothing bound at all.
    assert_eq!(
        cwd_follow_target(Some(&session), None, "/srv/www", |_| false),
        CwdFollowTarget::Ignore
    );

    // An interactive sftp pane is treated the same way.
    let sftp = TabOrigin::Sftp {
        name: "prod".to_string(),
    };
    assert_eq!(
        cwd_follow_target(Some(&sftp), Some("prod"), "/srv", |_| false),
        CwdFollowTarget::Remote("/srv".to_string())
    );
}

#[test]
fn a_local_panes_directory_is_verified_by_existence_not_by_hostname() {
    use openxterm::native_window::CwdFollowTarget;
    use openxterm::workspace_state::TabOrigin;

    let local = TabOrigin::Local { profile: None };

    // An ordinary local shell: the path is here, so the local pane follows.
    assert_eq!(
        cwd_follow_target(Some(&local), None, "/home/ada", |path| path == "/home/ada"),
        CwdFollowTarget::Local("/home/ada".to_string())
    );

    // The case a hostname comparison would get wrong: `ssh` typed by hand into a
    // local pane. The shell now reports paths on another machine, and following
    // them locally would point the browser at a directory that is not the one
    // being shown. Verified by existence instead - it is not here, so no move.
    assert_eq!(
        cwd_follow_target(Some(&local), Some("prod"), "/srv/www", |_| false),
        CwdFollowTarget::Ignore
    );

    // A local pane never drives the *remote* browser either, even with one bound.
    assert!(matches!(
        cwd_follow_target(Some(&local), Some("prod"), "/home/ada", |_| true),
        CwdFollowTarget::Local(_)
    ));

    // A pane with no restorable origin is a network tool or an editor, not a
    // shell whose directory means anything to a file browser.
    assert_eq!(
        cwd_follow_target(None, Some("prod"), "/srv/www", |_| true),
        CwdFollowTarget::Ignore
    );
}

#[test]
fn a_drag_only_copies_when_it_crosses_between_the_panes() {
    use openxterm::native_window::FileDropAction;

    // Local into remote is an upload, remote into local is a download.
    assert_eq!(file_drop_action(false, true), FileDropAction::Upload);
    assert_eq!(file_drop_action(true, false), FileDropAction::Download);

    // A row dropped back into the pane it came from is a gesture that finished
    // where it started, not a request to copy something onto itself.
    assert_eq!(file_drop_action(false, false), FileDropAction::None);
    assert_eq!(file_drop_action(true, true), FileDropAction::None);
}

/// The active terminal holds egui focus so that Tab reaches the shell as a
/// completion instead of moving focus. It must claim that focus on a *real*
/// widget, and these two tests pin the egui contract that makes it necessary.
///
/// Connecting a saved session used to abort the process outright:
/// `thread caused non-unwinding panic. aborting.` egui reports
/// `memory.focused()` to AccessKit as the focused node unconditionally, but it
/// builds a node only for ids registered through a focusable `Sense`, and its
/// dead-man's switch for a vanished focused widget deliberately skips the frame
/// focus was gained. A synthetic `Id` therefore reached AccessKit as a tree
/// whose focus was not in it; `accesskit_consumer` asserts exactly that, inside
/// the Linux adapter, while it holds the write guard on its own tree. The
/// assert poisoned that lock, and the unwind then ran the adapter's `Drop`,
/// which read-locks it and panicked on the poison. A panic in a destructor
/// while already unwinding aborts.
///
/// It reproduced only on a desktop with an accessibility bus, since
/// `accesskit_unix` declines to start without one — which is why no headless
/// test could catch the abort itself. What *is* checkable here, with no display
/// and no pty, is the invariant underneath it.
#[test]
fn focus_claimed_on_a_registered_widget_stays_inside_the_accesskit_tree() {
    let ctx = eframe::egui::Context::default();
    ctx.enable_accesskit();

    let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            // Exactly what `show_terminal` does: register the keyboard owner as
            // a focusable-but-not-interactive widget, then focus it through the
            // response it handed back.
            let keyboard = ui.interact(
                ui.available_rect_before_wrap(),
                eframe::egui::Id::unique("openxterm-terminal-keyboard"),
                eframe::egui::Sense::focusable_noninteractive(),
            );
            keyboard.request_focus();
        });
    });
    output.textures_delta.clear();

    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit is enabled, so a tree update must be produced");
    assert!(
        update.nodes.iter().any(|(id, _)| *id == update.focus),
        "the focused node must be present in the tree it is reported with, or \
         accesskit_consumer asserts and the process aborts"
    );
}

/// The same state through an id no widget has. egui reported such an id as
/// focused until 0.36, which is the tree that aborted the process; it now falls
/// back to the window itself. The keyboard owners are registered all the same:
/// egui takes focus away from an id that no widget has.
#[test]
fn focus_claimed_on_an_unregistered_id_stays_inside_the_accesskit_tree() {
    let ctx = eframe::egui::Context::default();
    ctx.enable_accesskit();

    let absent = eframe::egui::Id::unique("not-a-widget");
    let mut focused = None;
    for _ in 0..3 {
        let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            eframe::egui::CentralPanel::default().show(ui, |ui| {
                let _ = ui.label("something focusable is deliberately absent");
            });
            focused = ui.memory(|memory| memory.focused());
            if ui.ctx().cumulative_frame_nr() == 0 {
                ui.memory_mut(|memory| memory.request_focus(absent));
            }
        });
        output.textures_delta.clear();

        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is enabled, so a tree update must be produced");
        assert!(update.nodes.iter().any(|(id, _)| *id == update.focus));
    }
    assert_eq!(focused, None, "the focus was not taken away");
}

#[test]
fn delete_targets_the_pane_the_user_was_last_in() {
    // Delete is destructive and there are two lists on screen, so which one it
    // means has to be unambiguous. The pane last clicked wins.
    assert_eq!(
        sftp_delete_target(SftpPane::Local, true, true),
        Some(SftpPane::Local)
    );
    assert_eq!(
        sftp_delete_target(SftpPane::Remote, true, true),
        Some(SftpPane::Remote)
    );

    // With nothing selected in the focused pane the other one answers, so the
    // key still works right after a click in the opposite list.
    assert_eq!(
        sftp_delete_target(SftpPane::Local, false, true),
        Some(SftpPane::Remote)
    );
    assert_eq!(
        sftp_delete_target(SftpPane::Remote, true, false),
        Some(SftpPane::Local)
    );

    // Nothing selected anywhere raises no dialog at all. A destructive key that
    // guessed a target would be the worst possible behaviour here.
    assert_eq!(sftp_delete_target(SftpPane::Local, false, false), None);
    assert_eq!(sftp_delete_target(SftpPane::Remote, false, false), None);
}

/// The toolbar wrapped "Fullscreen" onto a row of its own in a 1100-pixel
/// window, costing the terminal a line of height for one button. Below the
/// width a fully labelled row needs, labels come off the least-used actions
/// first, then off the ribbon, before anything wraps.
#[test]
fn toolbar_labels_come_off_secondary_actions_before_the_ribbon() {
    assert_eq!(toolbar_labels(1600.0, 0.0), ToolbarLabels::Full);
    assert_eq!(toolbar_labels(1100.0, 0.0), ToolbarLabels::CompactSecondary);
    assert_eq!(toolbar_labels(800.0, 0.0), ToolbarLabels::IconsOnly);
    // A split tab's controls need their room too: at 1280 points (1920
    // pixels at 150%) full labels wrapped Fullscreen onto its own row.
    let split = toolbar_extra_width(true, false);
    assert_eq!(toolbar_labels(1280.0, 0.0), ToolbarLabels::Full);
    assert_eq!(
        toolbar_labels(1280.0, split),
        ToolbarLabels::CompactSecondary
    );
    assert!(toolbar_extra_width(true, true) > split);
    assert_eq!(toolbar_extra_width(false, true), 0.0);

    assert!(ToolbarLabels::Full.ribbon_labels() && ToolbarLabels::Full.secondary_labels());
    assert!(ToolbarLabels::CompactSecondary.ribbon_labels());
    assert!(!ToolbarLabels::CompactSecondary.secondary_labels());
    assert!(!ToolbarLabels::IconsOnly.ribbon_labels());
}

#[test]
fn an_unlabelled_toolbar_button_is_just_its_icon() {
    assert_eq!(toolbar_button_text("I", "Split", true), "I Split");
    assert_eq!(toolbar_button_text("I", "Split", false), "I");
}

/// One wheel notch arrives as 50 points; at 16-point lines that is three
/// whole lines, with the two points left over kept for the next notch.
#[test]
fn a_wheel_notch_scrolls_whole_lines() {
    use openxterm::native_window::scroll_offset_after_wheel;

    let (offset, rest) = scroll_offset_after_wheel(800.0, 50.0, 16.0, 1000.0);
    assert_eq!(offset, 800.0 - 48.0);
    assert_eq!(rest, 2.0);

    let (offset, rest) = scroll_offset_after_wheel(offset, -50.0 + rest, 16.0, 1000.0);
    assert_eq!(offset, 800.0, "down again by the same three lines");
    assert_eq!(rest, 0.0);
}

/// A trackpad sends small steps; they add up to a line instead of being
/// dropped or moving the view part of a line.
#[test]
fn small_wheel_steps_accumulate_into_a_line() {
    use openxterm::native_window::scroll_offset_after_wheel;

    let (offset, rest) = scroll_offset_after_wheel(500.0, 10.0, 16.0, 1000.0);
    assert_eq!((offset, rest), (500.0, 10.0));
    let (offset, rest) = scroll_offset_after_wheel(offset, rest + 10.0, 16.0, 1000.0);
    assert_eq!((offset, rest), (484.0, 4.0));
}

#[test]
fn the_wheel_stops_at_either_end_without_carrying() {
    use openxterm::native_window::scroll_offset_after_wheel;

    assert_eq!(
        scroll_offset_after_wheel(20.0, 50.0, 16.0, 1000.0),
        (0.0, 0.0)
    );
    assert_eq!(
        scroll_offset_after_wheel(990.0, -50.0, 16.0, 1000.0),
        (1000.0, 0.0)
    );
}

#[test]
fn ctrl_tab_cycles_terminal_tabs_like_ctrl_page_keys() {
    let ctrl_shift = eframe::egui::Modifiers::CTRL | eframe::egui::Modifiers::SHIFT;
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Tab, eframe::egui::Modifiers::CTRL),
        Some(WorkstationShortcut::NextTerminalTab),
    );
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Tab, ctrl_shift),
        Some(WorkstationShortcut::PreviousTerminalTab),
    );
    // Plain Tab stays the shell's, for completion.
    assert_eq!(
        workstation_shortcut(eframe::egui::Key::Tab, eframe::egui::Modifiers::NONE),
        None
    );
}

/// A new session left unnamed is named after its host, so
/// the host is the only thing an SSH session needs before it can be saved.
#[test]
fn an_unnamed_session_takes_its_host_as_its_name() {
    let mut form = SessionForm {
        kind: SessionKind::Ssh,
        ..Default::default()
    };
    assert_eq!(session_form_blocking_fields(&form), vec!["Name", "Host"]);

    form.host = " db.example.com ".to_string();
    assert!(session_form_blocking_fields(&form).is_empty());
    assert_eq!(session_form_name(&form), "db.example.com");

    form.name = "Database".to_string();
    assert_eq!(session_form_name(&form), "Database");
}

/// Opening the wizard (or closing it after a save) clears the form through
/// the same path as cancelling an edit; only a real edit says it was
/// cancelled.
#[test]
fn clearing_the_form_says_edit_cancelled_only_for_an_open_edit() {
    let mut model = model_with_temp_store("cancel_status");
    model.form.name = "box".to_string();
    model.form.host = "box.example.com".to_string();
    model.save_form().expect("save");

    model.cancel_edit();
    assert_eq!(model.status(), "Saved session 'box'");

    model.begin_edit("box").expect("edit");
    model.cancel_edit();
    assert_eq!(model.status(), "Edit cancelled");
}

/// The authentication and X11 menus write words the form's parser already
/// understands, so choosing from them can never produce an unparseable form.
#[test]
fn every_session_menu_choice_parses() {
    use openxterm::native_window::{AUTH_METHOD_CHOICES, X11_CHOICES};

    for (auth, _) in AUTH_METHOD_CHOICES {
        for (x11, _) in X11_CHOICES {
            let form = SessionForm {
                name: "box".to_string(),
                kind: SessionKind::Ssh,
                host: "box.example.com".to_string(),
                port: "22".to_string(),
                username: "ops".to_string(),
                auth_method: (*auth).to_string(),
                identity_file: "/home/u/.ssh/id_ed25519".to_string(),
                x11_forwarding: (*x11).to_string(),
                ..Default::default()
            };
            assert!(form.to_profile().is_ok(), "auth {auth:?} x11 {x11:?}");
        }
    }
}

#[test]
fn a_menu_shows_the_stored_choice_or_an_unknown_word_as_typed() {
    use openxterm::native_window::{session_choice_label, AUTH_METHOD_CHOICES, X11_CHOICES};

    assert_eq!(
        session_choice_label("password", AUTH_METHOD_CHOICES),
        "Password (stored in the keyring)"
    );
    assert_eq!(session_choice_label("", X11_CHOICES), "Off");
    assert_eq!(session_choice_label("Trusted", X11_CHOICES), "Trusted (-Y)");
    assert_eq!(
        session_choice_label("identityfile", AUTH_METHOD_CHOICES),
        "identityfile"
    );
}

#[test]
fn terminal_tabs_are_numbered_from_one_like_alt_digit() {
    use openxterm::native_window::numbered_tab_title;

    assert_eq!(numbered_tab_title(0, "user@box:~"), "1. user@box:~");
    assert_eq!(numbered_tab_title(11, "prod (2)"), "12. prod (2)");
}

fn key_event(key: eframe::egui::Key) -> eframe::egui::Event {
    eframe::egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

/// The Escape that closes a menu is the menu's; passed on, the shell took it
/// as a Meta prefix and ate the next letter typed.
#[test]
fn escape_closing_a_menu_does_not_reach_the_terminal() {
    use eframe::egui::{Event, Key};
    use openxterm::native_window::without_dismissing_escape;

    let events = vec![key_event(Key::Escape), Event::Text("e".to_string())];
    assert_eq!(
        without_dismissing_escape(events.clone(), true),
        vec![Event::Text("e".to_string())]
    );
    // With no menu open, Escape is the application's (vim needs it).
    assert_eq!(without_dismissing_escape(events.clone(), false), events);
}

fn alt_key(key: eframe::egui::Key, shift: bool) -> eframe::egui::Event {
    eframe::egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: eframe::egui::Modifiers {
            alt: true,
            shift,
            ..Default::default()
        },
    }
}

/// Alt+b arrives as a key press and the text "b"; it must reach the shell
/// once, as ESC b, not as ESC b followed by a typed b.
#[test]
fn an_alt_letter_reaches_the_shell_once_as_escape_and_the_letter() {
    use eframe::egui::{Event, Key};
    use openxterm::native_window::fold_alt_chords;

    let folded = fold_alt_chords(vec![alt_key(Key::B, false), Event::Text("b".into())]);
    assert_eq!(folded, vec![Event::Text("\u{1b}b".into())]);
}

/// Alt+. (bash's last argument) and Alt+Shift letters work the same way.
#[test]
fn alt_punctuation_and_shifted_letters_are_escape_prefixed() {
    use eframe::egui::{Event, Key};
    use openxterm::native_window::fold_alt_chords;

    assert_eq!(
        fold_alt_chords(vec![alt_key(Key::Period, false), Event::Text(".".into())]),
        vec![Event::Text("\u{1b}.".into())]
    );
    assert_eq!(
        fold_alt_chords(vec![alt_key(Key::B, true), Event::Text("B".into())]),
        vec![Event::Text("\u{1b}B".into())]
    );
}

/// An Alt press with no text (Alt+Left) is left for the key translation,
/// and text typed without Alt is untouched.
#[test]
fn alt_presses_without_text_and_plain_typing_pass_through() {
    use eframe::egui::{Event, Key};
    use openxterm::native_window::fold_alt_chords;

    let arrow = vec![alt_key(Key::ArrowLeft, false)];
    assert_eq!(fold_alt_chords(arrow.clone()), arrow);

    let plain = vec![key_event(Key::A), Event::Text("a".into())];
    assert_eq!(fold_alt_chords(plain.clone()), plain);
}

/// Middle-click pastes the primary selection, the Linux desktop convention;
/// right-click pastes the clipboard; Shift+right-click stays the menu; a
/// program that owns the mouse gets every click.
#[test]
fn mouse_paste_sources_follow_the_desktop_conventions() {
    use eframe::egui::PointerButton::{Middle, Primary, Secondary};
    use openxterm::native_window::{mouse_paste_source, MousePasteSource};
    use openxterm::ui_prefs::MousePaste;

    assert_eq!(
        mouse_paste_source(MousePaste::Right, Secondary, false, false),
        Some(MousePasteSource::Clipboard)
    );
    assert_eq!(
        mouse_paste_source(MousePaste::Right, Middle, false, false),
        Some(MousePasteSource::Selection)
    );
    assert_eq!(
        mouse_paste_source(MousePaste::Right, Secondary, true, false),
        None
    );
    assert_eq!(
        mouse_paste_source(MousePaste::Middle, Middle, false, false),
        Some(MousePasteSource::Selection)
    );
    assert_eq!(
        mouse_paste_source(MousePaste::Middle, Secondary, false, false),
        None
    );
    for button in [Primary, Secondary, Middle] {
        assert_eq!(
            mouse_paste_source(MousePaste::Off, button, false, false),
            None
        );
        assert_eq!(
            mouse_paste_source(MousePaste::Right, button, false, true),
            None
        );
    }
}

/// egui moves focus on Tab whatever the modifiers, so Ctrl+Tab has to leave
/// the input before egui sees it, as the tab switch it stands for.
#[test]
fn ctrl_tab_is_taken_out_of_the_input_as_a_tab_switch() {
    use eframe::egui::{Event, Key, Modifiers};
    use openxterm::native_window::take_tab_cycle_chord;

    let tab = |pressed: bool, modifiers: Modifiers| Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;

    let mut events = vec![tab(true, Modifiers::CTRL), tab(false, Modifiers::CTRL)];
    assert_eq!(
        take_tab_cycle_chord(&mut events),
        Some(WorkstationShortcut::NextTerminalTab)
    );
    assert!(events.is_empty());

    let mut events = vec![tab(true, ctrl_shift)];
    assert_eq!(
        take_tab_cycle_chord(&mut events),
        Some(WorkstationShortcut::PreviousTerminalTab)
    );

    // Plain Tab is the shell's completion and stays.
    let mut events = vec![tab(true, Modifiers::NONE)];
    assert_eq!(take_tab_cycle_chord(&mut events), None);
    assert_eq!(events.len(), 1);
}

/// egui places each glyph on a whole pixel, so a cell is the font's advance
/// rounded to the pixel grid, at whatever scale the screen is.
#[test]
fn a_terminal_cell_is_the_advance_rounded_to_whole_pixels() {
    use openxterm::native_window::terminal_cell_width;

    assert_eq!(terminal_cell_width(8.43, 1.0), 8.0);
    assert_eq!(terminal_cell_width(8.6, 1.0), 9.0);
    // At 150% a point is 1.5 pixels: 8.43 pt is 12.645 px, drawn as 13 px.
    assert!((terminal_cell_width(8.43, 1.5) - 13.0 / 1.5).abs() < 1e-5);
}

fn drop_rect(top: f32) -> eframe::egui::Rect {
    eframe::egui::Rect::from_min_size(
        eframe::egui::pos2(0.0, top),
        eframe::egui::vec2(200.0, 20.0),
    )
}

/// Over a folder row the drop goes into that folder; elsewhere in the listing
/// into the folder on screen; outside the listing it is not this listing's.
#[test]
fn a_desktop_drop_targets_the_folder_row_under_the_pointer() {
    use eframe::egui::{pos2, Rect};
    use openxterm::native_window::{drop_target_at, DropHighlight};

    let listing = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 300.0));
    let folders = [drop_rect(40.0), drop_rect(60.0)];

    assert_eq!(
        drop_target_at(Some(pos2(50.0, 65.0)), listing, &folders),
        Some(DropHighlight::Folder(1))
    );
    assert_eq!(
        drop_target_at(Some(pos2(50.0, 200.0)), listing, &folders),
        Some(DropHighlight::Listing)
    );
    assert_eq!(
        drop_target_at(Some(pos2(250.0, 65.0)), listing, &folders),
        None
    );
}

/// The gap between two rows belongs to the nearer of them, not to the
/// listing: a drop that just misses a folder still goes into it.
#[test]
fn a_desktop_drop_between_folder_rows_goes_into_the_nearer_one() {
    use eframe::egui::{pos2, Rect};
    use openxterm::native_window::{drop_target_at, DropHighlight};

    let listing = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 300.0));
    // Rows of 20 with the listings' 4-point gap between them.
    let folders = [drop_rect(40.0), drop_rect(64.0)];

    assert_eq!(
        drop_target_at(Some(pos2(50.0, 61.0)), listing, &folders),
        Some(DropHighlight::Folder(0))
    );
    assert_eq!(
        drop_target_at(Some(pos2(50.0, 63.0)), listing, &folders),
        Some(DropHighlight::Folder(1))
    );
    // Well clear of any folder row is still the folder on screen.
    assert_eq!(
        drop_target_at(Some(pos2(50.0, 100.0)), listing, &folders),
        Some(DropHighlight::Listing)
    );
}

/// Without a pointer position (native Wayland reports none) the listing as a
/// whole is the target, as before.
#[test]
fn without_a_position_the_whole_listing_is_the_drop_target() {
    use eframe::egui::{pos2, Rect};
    use openxterm::native_window::{drop_target_at, DropHighlight};

    let listing = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 300.0));
    assert_eq!(
        drop_target_at(None, listing, &[drop_rect(40.0)]),
        Some(DropHighlight::Listing)
    );
}

#[test]
fn an_inline_rename_starts_with_the_name_but_not_its_extension_selected() {
    assert_eq!(
        rename_stem_chars("report.tar.gz", false),
        "report.tar".len()
    );
    assert_eq!(rename_stem_chars("notes", false), 5);
    // A hidden file's leading dot is its name, not an extension.
    assert_eq!(rename_stem_chars(".bashrc", false), 7);
    // A folder's dot is part of its name.
    assert_eq!(rename_stem_chars("v1.2", true), 4);
    // Characters, not bytes.
    assert_eq!(rename_stem_chars("café.txt", false), 4);
}

/// An icon-only button announces the name it is given, not its glyph: the
/// glyph is a private-use codepoint a screen reader reads as nothing.
#[test]
fn an_icon_button_is_announced_by_its_name() {
    let ctx = eframe::egui::Context::default();
    ctx.enable_accesskit();
    let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            let response = ui.button(egui_phosphor::regular::ARROW_CLOCKWISE);
            openxterm::native_window::accessible_name(&response, "Refresh");
        });
    });
    output.textures_delta.clear();
    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit is enabled");
    let names: Vec<String> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().or(node.value()).map(str::to_string))
        .collect();
    assert!(names.iter().any(|name| name == "Refresh"), "{names:?}");
    assert!(
        !names
            .iter()
            .any(|name| name.contains(egui_phosphor::regular::ARROW_CLOCKWISE)),
        "the glyph is still announced: {names:?}"
    );
}

#[test]
fn saving_the_form_returns_the_name_it_saved_under() {
    let mut model = model_with_temp_store("save_form_returns_name");
    save_session(&mut model, "kbtest", "kb.internal", "", false);
    model.begin_edit("kbtest").expect("edit");
    model.form.name = "kbtest-renamed".to_string();
    assert_eq!(model.save_form().as_deref(), Ok("kbtest-renamed"));

    model.form.name = "fresh".to_string();
    model.form.host = "fresh.internal".to_string();
    assert_eq!(model.save_form().as_deref(), Ok("fresh"));
}

#[test]
fn ftp_settings_round_trip_through_the_editor_and_never_fall_back_to_sftp() {
    use openxterm::sessions::TransferProtocol;
    let mut model = model_with_temp_store("ftp_settings_round_trip");
    save_session(&mut model, "box", "box.internal", "", false);
    assert!(model.sftp_connection_plan("box").is_ok(), "SFTP by default");

    model.begin_edit("box").expect("edit");
    model.form.transfer.protocol = TransferProtocol::Ftps;
    model.form.transfer.host = "files.internal".to_string();
    model.form.transfer.username = "up".to_string();
    model.save_form().expect("save");

    let saved = model.session("box").unwrap().file_transfer.clone();
    assert_eq!(saved.protocol, TransferProtocol::Ftps);
    assert_eq!(saved.host.as_deref(), Some("files.internal"));
    assert_eq!(
        saved.credential_ref.as_ref().map(|r| r.as_str()),
        Some("keyring://openxterm/box/ftp")
    );
    // Not browsed over SFTP behind the user's back.
    let refused = model.sftp_connection_plan("box").unwrap_err();
    assert!(refused.contains("FTPS"), "{refused}");

    model.begin_edit("box").expect("edit again");
    assert_eq!(model.form.transfer.protocol, TransferProtocol::Ftps);
    assert_eq!(model.form.transfer.host, "files.internal");
    model.form.transfer.protocol = TransferProtocol::Sftp;
    model.save_form().expect("back to SFTP");
    assert_eq!(
        model.session("box").unwrap().file_transfer,
        openxterm::sessions::FileTransfer::default()
    );
    assert!(model.sftp_connection_plan("box").is_ok());
}

#[test]
fn the_remote_connection_follows_the_session_protocol_and_never_shows_the_password() {
    use openxterm::credentials::CredentialSecret;
    use openxterm::native_window::RemoteConnectionNeed;
    use openxterm::remote_files::RemoteConnection;
    use openxterm::sessions::TransferProtocol;

    let mut model = model_with_temp_store("remote_connection_protocol");
    save_session(&mut model, "box", "box.internal", "", false);
    assert!(matches!(
        model.remote_connection("box", None),
        Ok(RemoteConnection::Sftp(_))
    ));

    model.begin_edit("box").expect("edit");
    model.form.transfer.protocol = TransferProtocol::Ftps;
    model.save_form().expect("save");
    // No password yet: asked for, never an SFTP fallback.
    assert_eq!(
        model.remote_connection("box", None),
        Err(RemoteConnectionNeed::Password)
    );
    let secret = CredentialSecret::new("s3cret-ftp-pass");
    let connection = model.remote_connection("box", Some(&secret)).unwrap();
    assert!(matches!(connection, RemoteConnection::Ftp(..)));
    assert!(!format!("{connection:?}").contains("s3cret-ftp-pass"));

    // A transfer job carries that same connection, redacted too.
    let job = model
        .transfer_job(
            &SftpOperationDraft {
                session_name: "box".to_string(),
                action: SftpOperationAction::Mkdir,
                remote_path: "/srv/new".to_string(),
                ..SftpOperationDraft::default()
            },
            Some(&secret),
        )
        .unwrap();
    assert!(!format!("{job:?}").contains("s3cret-ftp-pass"));
    assert!(model
        .sftp_transfer_job(&SftpOperationDraft {
            session_name: "box".to_string(),
            action: SftpOperationAction::Mkdir,
            remote_path: "/srv/new".to_string(),
            ..SftpOperationDraft::default()
        })
        .is_err());

    // Trusting a certificate saves exactly that fingerprint, and nothing
    // that is not one.
    let fingerprint = "ab".repeat(32);
    model.trust_ftps_certificate("box", &fingerprint).unwrap();
    assert_eq!(
        model
            .session("box")
            .unwrap()
            .file_transfer
            .trusted_certificate,
        Some(fingerprint)
    );
    assert!(model
        .trust_ftps_certificate("box", "not-a-fingerprint")
        .is_err());
}
