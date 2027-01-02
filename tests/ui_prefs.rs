use openxterm::term_screen::{DEFAULT_SCROLLBACK, MAX_SCROLLBACK, MIN_SCROLLBACK};
use openxterm::terminal_history::{
    HistoryRetention, BYTES_PER_GB, BYTES_PER_MB, MAX_HISTORY_BYTES, MIN_HISTORY_BYTES,
    MIN_HISTORY_LINES,
};
use openxterm::ui_prefs::{
    available_sidebar_modes, clamp_ui_scale, default_prefs_path, expand_tilde_with,
    output_dir_problem_with, ClipboardChord, HistoryMode, HistorySizeUnit, HostStatMetric,
    HostStatsConfig, MousePaste, Osc52Policy, RecentSession, SidebarMode, TerminalBell, UiPrefs,
    UiTheme, DEFAULT_HISTORY_LINES, DEFAULT_HISTORY_SIZE_VALUE, DEFAULT_SIDEBAR_WIDTH,
    DEFAULT_TERMINAL_FONT_SIZE, MAX_SIDEBAR_WIDTH, MAX_UI_SCALE, MIN_SIDEBAR_WIDTH, MIN_UI_SCALE,
    PREFS_FILE_NAME,
};
use openxterm::workspace_state::TabOrigin;

#[test]
fn interface_prefs_default_and_survive_legacy_files() {
    let defaults = UiPrefs::default();
    assert_eq!(defaults.ui_scale, 1.0);
    assert!(!defaults.sidebar_collapsed);
    assert_eq!(defaults.sidebar_width, DEFAULT_SIDEBAR_WIDTH);
    assert!(!defaults.lock_panel_resizing);
    assert!(!defaults.lock_ui_scale);
    assert!(!defaults.lock_terminal_font_zoom);
    assert_eq!(defaults.font_size, DEFAULT_TERMINAL_FONT_SIZE);
    assert_eq!(defaults.osc52_policy, Osc52Policy::Disabled);

    // Prefs files written before the interface fields existed must load
    // with the defaults instead of being rejected.
    let legacy: UiPrefs =
        serde_json::from_str(r#"{"terminal_theme": "Monokai"}"#).expect("legacy prefs parse");
    assert_eq!(legacy.terminal_theme, "Monokai");
    assert_eq!(legacy.ui_scale, 1.0);
    assert!(!legacy.sidebar_collapsed);
    assert!(!legacy.lock_panel_resizing);
    assert_eq!(legacy.osc52_policy, Osc52Policy::Disabled);

    let prefs = UiPrefs {
        ui_scale: 1.4,
        sidebar_collapsed: true,
        sidebar_width: 320.0,
        lock_panel_resizing: true,
        lock_ui_scale: true,
        lock_terminal_font_zoom: true,
        osc52_policy: Osc52Policy::ActivePane,
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored, prefs);
}

#[test]
fn ui_theme_defaults_to_system_and_round_trips() {
    assert_eq!(UiPrefs::default().ui_theme, UiTheme::System);

    // Prefs written before the field existed load with the default.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.ui_theme, UiTheme::System);

    let mut labels = std::collections::HashSet::new();
    for theme in UiTheme::ALL {
        let prefs = UiPrefs {
            ui_theme: theme,
            ..UiPrefs::default()
        };
        let json = serde_json::to_string(&prefs).expect("serialize prefs");
        let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
        assert_eq!(restored.ui_theme, theme);
        assert!(!theme.label().is_empty());
        // Every picker label must be unique.
        assert!(labels.insert(theme.label()), "duplicate label {:?}", theme);
    }
    // Few enough to look through, and a light one for every dark one (the
    // desktop's own choice aside).
    assert_eq!(UiTheme::ALL.len(), 21);
    let light = UiTheme::ALL.iter().filter(|theme| !theme.is_dark()).count();
    assert_eq!(light, 10);
    assert!(!UiTheme::Light.is_dark());
    assert!(!UiTheme::HighContrastLight.is_dark());

    // Every theme lands in exactly one picker section, and every section has
    // something in it - an empty heading in the menu would be a bug.
    for group in openxterm::ui_prefs::UiThemeGroup::ALL {
        assert!(
            UiTheme::in_group(group).count() > 0,
            "{group:?} is empty in the picker"
        );
    }
    assert_eq!(
        openxterm::ui_prefs::UiThemeGroup::ALL
            .into_iter()
            .map(|group| UiTheme::in_group(group).count())
            .sum::<usize>(),
        UiTheme::ALL.len()
    );

    // Variant names stay stable on disk so older prefs keep loading.
    let legacy_dark: UiPrefs =
        serde_json::from_str(r#"{"ui_theme":"Dark"}"#).expect("legacy Dark parse");
    assert_eq!(legacy_dark.ui_theme, UiTheme::Dark);
}

#[test]
fn the_accent_override_defaults_off_and_round_trips() {
    // One slot rather than a whole scheme: "I like this but not that blue" was
    // otherwise a ten-picker job. `None` keeps whatever the scheme specifies,
    // so nothing changes for an install that never sets it.
    assert_eq!(UiPrefs::default().ui_accent, None);
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.ui_accent, None);
    // And a prefs file from before the field existed keeps everything else.
    let older: UiPrefs =
        serde_json::from_str(r#"{"ui_theme":"Nord","ui_scale":1.25}"#).expect("legacy prefs parse");
    assert_eq!(older.ui_theme, UiTheme::SlateDark);
    assert_eq!(older.ui_accent, None);
    assert_eq!(older.ui_scale, 1.25);

    let prefs = UiPrefs {
        ui_accent: Some([255, 0, 128]),
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored.ui_accent, Some([255, 0, 128]));
}

#[test]
fn custom_ui_themes_default_empty_and_round_trip() {
    use openxterm::ui_prefs::CustomUiThemeConfig;

    let defaults = UiPrefs::default();
    assert!(defaults.custom_ui_themes.is_empty());
    assert_eq!(defaults.ui_theme_custom, None);

    // Legacy prefs without the fields load with the defaults.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.custom_ui_themes.is_empty());
    assert_eq!(legacy.ui_theme_custom, None);

    // A custom UI scheme + selection round-trips through JSON.
    let scheme = CustomUiThemeConfig {
        name: "Mine".to_string(),
        accent: [10, 20, 30],
        ..CustomUiThemeConfig::default()
    };
    let prefs = UiPrefs {
        custom_ui_themes: vec![scheme.clone()],
        ui_theme_custom: Some("Mine".to_string()),
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored.custom_ui_themes, vec![scheme]);
    assert_eq!(restored.ui_theme_custom.as_deref(), Some("Mine"));

    // The seeded editor default is a coherent dark scheme, not black.
    let seed = CustomUiThemeConfig::default();
    assert!(seed.dark);
    assert!(seed.name.is_empty());
    assert_ne!(seed.background, [0, 0, 0]);
}

#[test]
fn warn_before_following_links_defaults_true_and_round_trips() {
    assert!(UiPrefs::default().warn_before_following_links);
    // Legacy prefs without the field default to warning (safe default).
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.warn_before_following_links);

    let prefs = UiPrefs {
        warn_before_following_links: false,
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert!(!restored.warn_before_following_links);
}

#[test]
fn terminal_font_family_defaults_to_none_and_round_trips() {
    assert_eq!(UiPrefs::default().terminal_font_family, None);

    // Legacy prefs without the field load as the bundled default.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.terminal_font_family, None);

    let prefs = UiPrefs {
        terminal_font_family: Some("JetBrains Mono".to_string()),
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(
        restored.terminal_font_family.as_deref(),
        Some("JetBrains Mono")
    );
}

#[test]
fn scrollback_limit_defaults_clamps_and_round_trips() {
    assert_eq!(UiPrefs::default().scrollback_limit, DEFAULT_SCROLLBACK);
    // Legacy prefs without the field load at the default.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.scrollback_limit, DEFAULT_SCROLLBACK);

    // A hand-edited value out of range is clamped on load, both directions.
    let low: UiPrefs =
        serde_json::from_str(r#"{"scrollback_limit": 5}"#).expect("low scrollback parse");
    assert_eq!(low.scrollback_limit, MIN_SCROLLBACK);
    let high: UiPrefs =
        serde_json::from_str(r#"{"scrollback_limit": 99999999}"#).expect("high scrollback parse");
    assert_eq!(high.scrollback_limit, MAX_SCROLLBACK);

    let prefs = UiPrefs {
        scrollback_limit: 5000,
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored.scrollback_limit, 5000);
}

#[test]
fn terminal_bell_defaults_to_the_border_and_round_trips() {
    assert_eq!(UiPrefs::default().terminal_bell, TerminalBell::Border);
    // Prefs without the field get the default too.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.terminal_bell, TerminalBell::Border);
    // What was saved before the border existed is kept.
    let saved: UiPrefs =
        serde_json::from_str(r#"{"terminal_bell": "Visual"}"#).expect("saved prefs parse");
    assert_eq!(saved.terminal_bell, TerminalBell::Visual);

    // Going back to a version without `Border` must not lose every preference.
    let json = serde_json::to_string(&UiPrefs::default()).expect("serialize prefs");
    assert!(!json.contains("terminal_bell"), "{json}");

    for mode in TerminalBell::ALL {
        let prefs = UiPrefs {
            terminal_bell: mode,
            ..UiPrefs::default()
        };
        let json = serde_json::to_string(&prefs).expect("serialize prefs");
        let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
        assert_eq!(restored.terminal_bell, mode);
    }
}

#[test]
fn history_prefs_default_off_and_survive_legacy_files() {
    let defaults = UiPrefs::default();
    assert!(!defaults.save_history_to_disk);
    assert_eq!(defaults.history_mode, HistoryMode::Lines);
    assert_eq!(defaults.history_lines, DEFAULT_HISTORY_LINES);
    assert_eq!(defaults.history_size_value, DEFAULT_HISTORY_SIZE_VALUE);
    assert_eq!(defaults.history_size_unit, HistorySizeUnit::Megabytes);
    // Disabled -> no retention is derived.
    assert_eq!(defaults.history_retention(), None);

    // Legacy prefs without the fields load with history off.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(!legacy.save_history_to_disk);
    assert_eq!(legacy.history_mode, HistoryMode::Lines);

    let prefs = UiPrefs {
        save_history_to_disk: true,
        history_mode: HistoryMode::Size,
        history_size_value: 3.0,
        history_size_unit: HistorySizeUnit::Gigabytes,
        ..UiPrefs::default()
    };
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored, prefs);
}

#[test]
fn history_retention_derives_and_clamps_each_mode() {
    let with = |f: &dyn Fn(&mut UiPrefs)| {
        let mut prefs = UiPrefs {
            save_history_to_disk: true,
            ..UiPrefs::default()
        };
        f(&mut prefs);
        prefs.history_retention()
    };

    // Lines mode passes through, and clamps an absurd low value up.
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Lines;
            p.history_lines = 12_345;
        }),
        Some(HistoryRetention::Lines(12_345))
    );
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Lines;
            p.history_lines = 1;
        }),
        Some(HistoryRetention::Lines(MIN_HISTORY_LINES))
    );

    // Size mode converts value + unit into bytes.
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Size;
            p.history_size_value = 10.0;
            p.history_size_unit = HistorySizeUnit::Megabytes;
        }),
        Some(HistoryRetention::Bytes(10 * BYTES_PER_MB))
    );
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Size;
            p.history_size_value = 2.0;
            p.history_size_unit = HistorySizeUnit::Gigabytes;
        }),
        Some(HistoryRetention::Bytes(2 * BYTES_PER_GB))
    );
    // Oversized and tiny byte caps clamp to the supported bounds.
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Size;
            p.history_size_value = 10.0;
            p.history_size_unit = HistorySizeUnit::Gigabytes;
        }),
        Some(HistoryRetention::Bytes(MAX_HISTORY_BYTES))
    );
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Size;
            p.history_size_value = 0.000_001;
            p.history_size_unit = HistorySizeUnit::Megabytes;
        }),
        Some(HistoryRetention::Bytes(MIN_HISTORY_BYTES))
    );
    // A non-finite hand-edited size falls back to the default amount.
    assert_eq!(
        with(&|p| {
            p.history_mode = HistoryMode::Size;
            p.history_size_value = f64::NAN;
            p.history_size_unit = HistorySizeUnit::Megabytes;
        }),
        Some(HistoryRetention::Bytes(
            (DEFAULT_HISTORY_SIZE_VALUE as u64) * BYTES_PER_MB
        ))
    );

    // Unlimited mode.
    assert_eq!(
        with(&|p| p.history_mode = HistoryMode::Unlimited),
        Some(HistoryRetention::Unlimited)
    );
}

#[test]
fn ui_scale_clamps_to_supported_range() {
    assert_eq!(clamp_ui_scale(1.25), 1.25);
    assert_eq!(clamp_ui_scale(0.1), MIN_UI_SCALE);
    assert_eq!(clamp_ui_scale(9.0), MAX_UI_SCALE);
    // A hand-edited prefs.json cannot wedge the window at NaN scale.
    assert_eq!(clamp_ui_scale(f32::NAN), 1.0);
    assert_eq!(clamp_ui_scale(f32::INFINITY), 1.0);
}

#[test]
fn prefs_round_trip_through_the_config_directory() {
    let dir = std::env::temp_dir()
        .join("openxterm-tests")
        .join(format!("{}-ui-prefs", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    // The prefs path honors OPENXTERM_CONFIG_DIR like the session store.
    // Note: set_var affects the whole test process; this test owns the
    // variable because it is the only one touching prefs.
    std::env::set_var("OPENXTERM_CONFIG_DIR", &dir);
    assert_eq!(default_prefs_path(), Some(dir.join(PREFS_FILE_NAME)));

    // Missing file loads defaults.
    let defaults = UiPrefs::load();
    assert_eq!(defaults, UiPrefs::default());
    assert_eq!(defaults.terminal_theme, "Dark");
    assert!(defaults.copy_on_select);
    assert!(!defaults.highlight_output);

    let prefs = UiPrefs {
        terminal_theme: "Ink Dark".to_string(),
        copy_on_select: false,
        highlight_output: true,
        ..UiPrefs::default()
    };
    prefs.save().expect("save prefs");
    assert_eq!(UiPrefs::load(), prefs);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(dir.join(PREFS_FILE_NAME))
                .expect("prefs metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::metadata(&dir)
                .expect("config directory metadata")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }

    // Corrupt files fall back to defaults instead of failing.
    std::fs::write(dir.join(PREFS_FILE_NAME), "not json").expect("write");
    assert_eq!(UiPrefs::load(), UiPrefs::default());
}

#[test]
fn contextual_sidebar_layout_defaults_for_legacy_preferences() {
    let old: UiPrefs = serde_json::from_str("{}").expect("parse legacy prefs");

    assert_eq!(old.sidebar_width, DEFAULT_SIDEBAR_WIDTH);
    assert!(!old.sidebar_collapsed);
}

#[test]
fn contextual_sidebar_width_is_clamped_when_preferences_are_read() {
    let too_narrow: UiPrefs =
        serde_json::from_str(r#"{"sidebar_width":12.0}"#).expect("parse narrow prefs");
    let too_wide: UiPrefs =
        serde_json::from_str(r#"{"sidebar_width":900.0}"#).expect("parse wide prefs");

    assert_eq!(too_narrow.sidebar_width, MIN_SIDEBAR_WIDTH);
    assert_eq!(too_wide.sidebar_width, MAX_SIDEBAR_WIDTH);
}

#[test]
fn contextual_sidebar_mode_defaults_and_round_trips() {
    let old: UiPrefs = serde_json::from_str("{}").expect("parse legacy prefs");
    assert_eq!(old.sidebar_mode, SidebarMode::Sessions);

    for mode in [
        SidebarMode::Sessions,
        SidebarMode::Tools,
        SidebarMode::Snippets,
        SidebarMode::RemoteFiles,
    ] {
        let prefs = UiPrefs {
            sidebar_mode: mode,
            ..UiPrefs::default()
        };
        let json = serde_json::to_string(&prefs).expect("serialize prefs");
        let restored: UiPrefs = serde_json::from_str(&json).expect("restore prefs");
        assert_eq!(restored.sidebar_mode, mode);
    }
}

#[test]
fn contextual_sidebar_exposes_remote_files_only_for_an_open_browser() {
    assert_eq!(
        available_sidebar_modes(false),
        vec![
            SidebarMode::Sessions,
            SidebarMode::Tools,
            SidebarMode::Snippets,
        ]
    );
    assert_eq!(
        available_sidebar_modes(true),
        vec![
            SidebarMode::Sessions,
            SidebarMode::Tools,
            SidebarMode::Snippets,
            SidebarMode::RemoteFiles,
        ]
    );
    assert_eq!(SidebarMode::Sessions.label(), "Sessions");
    assert_eq!(SidebarMode::Tools.label(), "Tools");
    assert_eq!(SidebarMode::Snippets.label(), "Snippets");
    assert_eq!(SidebarMode::RemoteFiles.label(), "Remote files");
    // Rail icons are Phosphor glyphs; assert each mode maps to its glyph.
    assert_eq!(
        SidebarMode::Sessions.rail_icon(),
        egui_phosphor::regular::HARD_DRIVES
    );
    assert_eq!(
        SidebarMode::Tools.rail_icon(),
        egui_phosphor::regular::TOOLBOX
    );
    assert_eq!(
        SidebarMode::Snippets.rail_icon(),
        egui_phosphor::regular::CODE
    );
    assert_eq!(
        SidebarMode::RemoteFiles.rail_icon(),
        egui_phosphor::regular::FOLDER_OPEN
    );
    assert_eq!(
        SidebarMode::Tools.after_quick_connect_request(true),
        SidebarMode::Sessions
    );
    assert_eq!(
        SidebarMode::Tools.after_quick_connect_request(false),
        SidebarMode::Tools
    );
}

#[test]
fn custom_themes_round_trip_and_resolve_by_name() {
    use openxterm::term_render::theme_by_name;
    use openxterm::ui_prefs::CustomThemeConfig;

    let custom = CustomThemeConfig {
        name: "Midnight".to_string(),
        foreground: [200, 200, 210],
        background: [5, 5, 12],
        ansi: [[7, 7, 7]; 16],
    };
    let theme = custom.to_theme();
    assert_eq!(theme.name, "Midnight");
    assert_eq!(theme.background, eframe::egui::Color32::from_rgb(5, 5, 12));

    // Resolution prefers an exact match among customs and still falls
    // back to the default built-in for unknown names.
    let customs = vec![theme.clone()];
    assert_eq!(theme_by_name("Midnight", &customs), theme);
    assert_eq!(theme_by_name("missing", &customs).name, "Dark");

    // Serde round trip via UiPrefs.
    let json = serde_json::to_string(&custom).expect("serialize");
    let back: CustomThemeConfig = serde_json::from_str(&json).expect("parse");
    assert_eq!(back, custom);
}

#[test]
fn font_size_defaults_and_round_trips() {
    let defaults = UiPrefs::default();
    assert_eq!(defaults.font_size, 14.0);

    // Old prefs files without the field still load (serde default).
    let old: UiPrefs =
        serde_json::from_str(r#"{"terminal_theme":"Monokai"}"#).expect("parse old prefs");
    assert_eq!(old.font_size, 14.0);
    assert_eq!(old.terminal_theme, "Monokai");
}

#[test]
fn snippets_round_trip_and_strip_trailing_newlines() {
    use openxterm::ui_prefs::SnippetConfig;

    let prefs = UiPrefs {
        snippets: vec![
            SnippetConfig {
                name: "uptime".to_string(),
                command: "uptime\n".to_string(),
                auto_run: true,
            },
            SnippetConfig {
                name: "tail syslog".to_string(),
                command: "tail -f /var/log/syslog".to_string(),
                auto_run: false,
            },
        ],
        ..UiPrefs::default()
    };

    // Lookup by name.
    assert_eq!(prefs.snippet("uptime"), Some(&prefs.snippets[0]));
    assert_eq!(prefs.snippet("missing"), None);

    // Trailing newlines are stripped from the paste payload so auto-run
    // appends exactly one Enter and edit-first snippets never execute.
    assert_eq!(prefs.snippets[0].paste_text(), "uptime");
    assert_eq!(
        SnippetConfig {
            name: "multi".to_string(),
            command: "line1\nline2\r\n\r\n".to_string(),
            auto_run: true,
        }
        .paste_text(),
        "line1\nline2"
    );

    // Serde round trip; old prefs files without the field still load.
    let json = serde_json::to_string(&prefs).expect("serialize");
    assert_eq!(
        serde_json::from_str::<UiPrefs>(&json).expect("parse"),
        prefs
    );
    let old: UiPrefs = serde_json::from_str("{}").expect("parse empty");
    assert!(old.snippets.is_empty());
}

#[test]
fn terminal_profiles_resolve_appearance_with_global_fallbacks() {
    use openxterm::ui_prefs::TerminalProfileConfig;

    let prefs = UiPrefs {
        terminal_theme: "Monokai".to_string(),
        font_size: 14.0,
        terminal_profiles: vec![
            TerminalProfileConfig {
                name: "ops".to_string(),
                shell: Some("/usr/bin/fish".to_string()),
                theme: Some("Solarized Dark".to_string()),
                font_size: Some(18.0),
                ..TerminalProfileConfig::default()
            },
            TerminalProfileConfig {
                name: "partial".to_string(),
                shell: None,
                theme: None,
                font_size: Some(99.0),
                ..TerminalProfileConfig::default()
            },
        ],
        ..UiPrefs::default()
    };

    // Full override.
    assert_eq!(
        prefs.effective_appearance(Some("ops")),
        ("Solarized Dark".to_string(), 18.0)
    );
    // Partial profile: theme falls back globally, font clamps to 32.
    assert_eq!(
        prefs.effective_appearance(Some("partial")),
        ("Monokai".to_string(), 32.0)
    );
    // Unknown or absent profile: globals.
    assert_eq!(
        prefs.effective_appearance(Some("nope")),
        ("Monokai".to_string(), 14.0)
    );
    assert_eq!(
        prefs.effective_appearance(None),
        ("Monokai".to_string(), 14.0)
    );

    // Serde round trip including profiles; old files still load.
    let json = serde_json::to_string(&prefs).expect("serialize");
    assert_eq!(
        serde_json::from_str::<UiPrefs>(&json).expect("parse"),
        prefs
    );
    let old: UiPrefs = serde_json::from_str("{}").expect("parse empty");
    assert!(old.terminal_profiles.is_empty());
}

#[test]
fn snippet_entries_without_auto_run_still_execute() {
    use openxterm::ui_prefs::SnippetConfig;

    // Snippet entries written before the auto_run field existed always
    // executed on selection; deserializing them must keep auto_run true.
    let old: SnippetConfig =
        serde_json::from_str(r#"{"name":"disk usage","command":"df -h | sort -k5 -h"}"#)
            .expect("parse old snippet");
    assert!(old.auto_run);
    assert_eq!(old.name, "disk usage");

    // The form default matches: new snippets start as auto-run.
    assert!(SnippetConfig::default().auto_run);
}

#[test]
fn theme_editor_default_form_seeds_the_xterm_palette() {
    use openxterm::ui_prefs::CustomThemeConfig;

    let form = CustomThemeConfig::default();
    assert!(form.name.is_empty());
    // Standard xterm anchors: black, red, bright white.
    assert_eq!(form.ansi[0], [0, 0, 0]);
    assert_eq!(form.ansi[1], [205, 0, 0]);
    assert_eq!(form.ansi[15], [255, 255, 255]);

    // The default form converts to a usable theme and round-trips.
    let theme = form.to_theme();
    assert_eq!(
        theme.background,
        eframe::egui::Color32::from_rgb(16, 16, 16)
    );
    let json = serde_json::to_string(&form).expect("serialize");
    assert_eq!(
        serde_json::from_str::<CustomThemeConfig>(&json).expect("parse"),
        form
    );
}

#[test]
fn host_stats_defaults_match_integrated_workstations_and_toggle_round_trips() {
    let config = HostStatsConfig::default();
    // Screenshot defaults: these on, these off.
    assert!(config.enabled);
    assert!(config.host && config.cpu && config.ram);
    assert!(config.network_up && config.network_down);
    assert!(config.processes && config.uptime && config.connected_users && config.partitions);
    assert!(!config.network_clients && !config.file_descriptors && !config.nfs_partitions);

    // entries() lists all twelve metrics with their current state.
    assert_eq!(config.entries().len(), 12);

    // Toggling a metric off is reflected in both the field and entries().
    let mut config = config;
    config.toggle(HostStatMetric::Cpu, false);
    assert!(!config.cpu);
    let cpu_on = config
        .entries()
        .iter()
        .find(|(metric, _, _)| *metric == HostStatMetric::Cpu)
        .map(|(_, _, on)| *on);
    assert_eq!(cpu_on, Some(false));
}

#[test]
fn collapsed_groups_default_empty_and_round_trip() {
    assert!(UiPrefs::default().collapsed_groups.is_empty());
    // Legacy prefs without the field load with an empty set.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.collapsed_groups.is_empty());

    let mut prefs = UiPrefs::default();
    prefs.collapsed_groups.insert("prod".to_string());
    prefs.collapsed_groups.insert("staging".to_string());
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored.collapsed_groups, prefs.collapsed_groups);
}

#[test]
fn group_locks_default_empty_and_round_trip() {
    use openxterm::ui_prefs::GroupLocks;
    assert!(UiPrefs::default().group_locks.is_empty());
    // Legacy prefs without the field load with an empty map.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.group_locks.is_empty());

    let mut prefs = UiPrefs::default();
    prefs.group_locks.insert(
        "prod".to_string(),
        GroupLocks {
            reorder: true,
            additions: false,
        },
    );
    let json = serde_json::to_string(&prefs).expect("serialize prefs");
    let restored: UiPrefs = serde_json::from_str(&json).expect("reparse prefs");
    assert_eq!(restored.group_locks, prefs.group_locks);
    assert!(restored.group_locks["prod"].any());
}

#[test]
fn clipboard_binding_defaults_match_terminal_convention() {
    let defaults = UiPrefs::default();

    // Ctrl+C must stay free to interrupt, so the clipboard lives on the
    // shifted chords; right-click pastes and select-to-copy is on.
    assert_eq!(defaults.copy_chord, ClipboardChord::Shifted);
    assert_eq!(defaults.paste_chord, ClipboardChord::Shifted);
    assert_eq!(defaults.mouse_paste, MousePaste::Right);
    assert!(defaults.copy_on_select);

    // Legacy prefs written before these keys existed adopt those defaults
    // rather than failing to load.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert_eq!(legacy.copy_chord, ClipboardChord::Shifted);
    assert_eq!(legacy.paste_chord, ClipboardChord::Shifted);
    assert_eq!(legacy.mouse_paste, MousePaste::Right);
    assert!(legacy.copy_on_select);
}

#[test]
fn clipboard_binding_variant_names_are_stable_on_disk() {
    // Renaming a variant would silently reset a user's chosen bindings.
    for (chord, encoded) in [
        (ClipboardChord::Plain, "\"Plain\""),
        (ClipboardChord::Shifted, "\"Shifted\""),
    ] {
        assert_eq!(serde_json::to_string(&chord).expect("encode"), encoded);
        assert_eq!(
            serde_json::from_str::<ClipboardChord>(encoded).expect("decode"),
            chord
        );
    }
    for (paste, encoded) in [
        (MousePaste::Right, "\"Right\""),
        (MousePaste::Middle, "\"Middle\""),
        (MousePaste::Off, "\"Off\""),
    ] {
        assert_eq!(serde_json::to_string(&paste).expect("encode"), encoded);
        assert_eq!(
            serde_json::from_str::<MousePaste>(encoded).expect("decode"),
            paste
        );
    }
}

#[test]
fn clipboard_bindings_round_trip_and_are_read_back_together() {
    let prefs = UiPrefs {
        copy_chord: ClipboardChord::Plain,
        paste_chord: ClipboardChord::Plain,
        mouse_paste: MousePaste::Middle,
        copy_on_select: false,
        ..UiPrefs::default()
    };

    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");

    // `clipboard_bindings` is what the terminal panes actually consult, so it
    // has to reflect every one of the four settings.
    let bindings = decoded.clipboard_bindings();
    assert_eq!(bindings.copy, ClipboardChord::Plain);
    assert_eq!(bindings.paste, ClipboardChord::Plain);
    assert_eq!(bindings.mouse_paste, MousePaste::Middle);
    assert!(!bindings.copy_on_select);
}

#[test]
fn every_clipboard_option_is_offered_in_the_settings_lists() {
    // The settings combo boxes iterate ALL, so a variant missing from it would
    // be unreachable in the UI.
    assert_eq!(ClipboardChord::ALL.len(), 2);
    assert_eq!(MousePaste::ALL.len(), 3);
    for chord in ClipboardChord::ALL {
        assert!(chord.copy_label().contains("Ctrl"));
        assert!(chord.paste_label().contains("Ctrl"));
    }
    for paste in MousePaste::ALL {
        assert!(!paste.label().is_empty());
    }
}

/// Every JSON key allowed to appear inside a serialized recents entry.
///
/// `prefs.json` is a second home for tab-origin data, and the boundary that
/// keeps it metadata-only is documented in `workspace_state` but was not
/// enforced here. Adding a field to `TabOrigin` or `RecentSession` fails this
/// test until the key is consciously listed - which is exactly the moment to
/// ask whether it is a host, a username, or anything else that must not be
/// written to disk.
const RECENT_SESSION_KEYS: &[&str] = &["origin", "kind", "profile", "name", "last_attached"];

fn collect_json_keys(value: &serde_json::Value, into: &mut std::collections::BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                into.insert(key.clone());
                collect_json_keys(nested, into);
            }
        }
        serde_json::Value::Array(items) => {
            for nested in items {
                collect_json_keys(nested, into);
            }
        }
        _ => {}
    }
}

fn recents_fixture() -> Vec<RecentSession> {
    vec![
        RecentSession {
            origin: TabOrigin::Session {
                name: "prod-api".to_string(),
            },
            last_attached: 1_800_000_000,
        },
        RecentSession {
            origin: TabOrigin::Sftp {
                name: "prod-files".to_string(),
            },
            last_attached: 1_799_999_000,
        },
        RecentSession {
            origin: TabOrigin::Local {
                profile: Some("dark-ops".to_string()),
            },
            last_attached: 1_799_998_000,
        },
        RecentSession {
            origin: TabOrigin::Local { profile: None },
            last_attached: 1_799_997_000,
        },
    ]
}

#[test]
fn recent_sessions_default_empty_and_survive_a_round_trip() {
    assert!(UiPrefs::default().recent_sessions.is_empty());

    // Prefs written before the Home view existed have no key at all.
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.recent_sessions.is_empty());

    let prefs = UiPrefs {
        recent_sessions: recents_fixture(),
        ..UiPrefs::default()
    };
    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");

    assert_eq!(decoded.recent_sessions, recents_fixture());
    // Order is the whole point of the list: it is newest-first.
    assert!(decoded
        .recent_sessions
        .windows(2)
        .all(|pair| pair[0].last_attached >= pair[1].last_attached));
}

#[test]
fn recent_sessions_persist_names_but_never_hosts_or_credentials() {
    let prefs = UiPrefs {
        recent_sessions: recents_fixture(),
        ..UiPrefs::default()
    };
    // Scoped to the recents value itself. Searching the whole prefs file would
    // false-positive on unrelated keys - `host_stats.host` is the status-bar
    // toggle, a bool, not a hostname.
    let recents = serde_json::to_string(&prefs.recent_sessions).expect("encode recents");

    // The names are what makes a row reattachable, so they must be there.
    assert!(recents.contains("prod-api"));
    assert!(recents.contains("dark-ops"));

    // Nothing resembling an endpoint or a secret may accompany them.
    let lowered = recents.to_lowercase();
    for forbidden in [
        "password",
        "secret",
        "passphrase",
        "host",
        "username",
        "user",
        "credential",
        "identity",
        "port",
    ] {
        assert!(
            !lowered.contains(forbidden),
            "recents must not persist {forbidden}: {recents}"
        );
    }

    // Whole-file invariant, matching the guard `workspace.json` already has:
    // no secret material anywhere in prefs, whatever the field.
    let whole = serde_json::to_string(&prefs)
        .expect("encode prefs")
        .to_lowercase();
    for forbidden in ["password", "passphrase", "secret"] {
        assert!(
            !whole.contains(forbidden),
            "prefs.json must not contain {forbidden}"
        );
    }
}

#[test]
fn a_recents_entry_carries_only_allowlisted_keys() {
    let mut keys = std::collections::BTreeSet::new();
    for recent in recents_fixture() {
        collect_json_keys(&serde_json::to_value(&recent).expect("encode"), &mut keys);
    }

    let allowed: std::collections::BTreeSet<String> = RECENT_SESSION_KEYS
        .iter()
        .map(|k| (*k).to_string())
        .collect();
    let unexpected: Vec<&String> = keys.difference(&allowed).collect();
    assert!(
        unexpected.is_empty(),
        "recents grew unreviewed fields {unexpected:?}; confirm none is a host or credential \
         before adding it to RECENT_SESSION_KEYS"
    );
}

#[test]
fn recent_session_origin_tags_are_stable_on_disk() {
    // The tag names key every saved recents row; renaming one orphans them.
    for (origin, tag) in [
        (
            TabOrigin::Session {
                name: "n".to_string(),
            },
            "\"kind\":\"session\"",
        ),
        (
            TabOrigin::Sftp {
                name: "n".to_string(),
            },
            "\"kind\":\"sftp\"",
        ),
        (TabOrigin::Local { profile: None }, "\"kind\":\"local\""),
    ] {
        let encoded = serde_json::to_string(&RecentSession {
            origin: origin.clone(),
            last_attached: 1,
        })
        .expect("encode");
        assert!(encoded.contains(tag), "expected {tag} in {encoded}");
        let decoded: RecentSession = serde_json::from_str(&encoded).expect("decode");
        assert_eq!(decoded.origin, origin);
    }
}

#[test]
fn checking_for_updates_on_launch_is_opt_in() {
    // It runs `git fetch` on every start, which touches the network and costs
    // a moment at startup, so a fresh install must not do it unasked.
    assert!(!UiPrefs::default().check_updates_on_launch);

    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(!legacy.check_updates_on_launch);

    let prefs = UiPrefs {
        check_updates_on_launch: true,
        ..UiPrefs::default()
    };
    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");
    assert!(decoded.check_updates_on_launch);
}

/// An absolute folder, as this system writes one.
const ABSOLUTE: &str = if cfg!(windows) {
    r"C:\srv\openxterm-logs"
} else {
    "/srv/openxterm-logs"
};

#[test]
fn the_output_folder_defaults_to_empty_and_round_trips() {
    // Empty means "each feature keeps its own default", so a fresh install and a
    // prefs file predating the field must both mean exactly that.
    assert!(UiPrefs::default().output_dir.is_empty());
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.output_dir.is_empty());
    assert_eq!(legacy.configured_output_dir(), None);

    let prefs = UiPrefs {
        output_dir: ABSOLUTE.to_string(),
        ..UiPrefs::default()
    };
    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");
    assert_eq!(decoded.output_dir, ABSOLUTE);
    assert_eq!(
        decoded.configured_output_dir(),
        Some(std::path::PathBuf::from(ABSOLUTE))
    );
    // A set folder governs both kinds of on-disk output.
    assert_eq!(
        decoded.history_dir(),
        Some(std::path::PathBuf::from(ABSOLUTE))
    );
    assert_eq!(
        decoded.transcript_dir(),
        Some(std::path::PathBuf::from(ABSOLUTE))
    );
}

#[test]
fn an_unusable_output_folder_is_treated_as_unset() {
    // A half-typed path must not redirect output somewhere odd - it falls back
    // to the default rather than resolving against the process directory.
    for rejected in ["relative/logs", "logs", "~user/logs"] {
        let prefs = UiPrefs {
            output_dir: rejected.to_string(),
            ..UiPrefs::default()
        };
        assert_eq!(
            prefs.configured_output_dir(),
            None,
            "{rejected:?} should not be used"
        );
    }
}

#[test]
fn a_tilde_output_folder_expands_against_home() {
    use std::path::{Path, PathBuf};

    let home = Some(Path::new("/home/ada"));
    assert_eq!(
        expand_tilde_with("~/logs", home),
        PathBuf::from("/home/ada/logs")
    );
    assert_eq!(expand_tilde_with("~", home), PathBuf::from("/home/ada"));
    // Whitespace someone pasted in is not part of the path.
    assert_eq!(
        expand_tilde_with("  ~/logs  ", home),
        PathBuf::from("/home/ada/logs")
    );
    // Not the leading form, so not expanded: `~ada` is a shell convention this
    // does not implement, and guessing at another account's home is worse than
    // leaving the text alone.
    assert_eq!(
        expand_tilde_with("~ada/logs", home),
        PathBuf::from("~ada/logs")
    );
    // An absolute path is untouched, tilde or no tilde.
    assert_eq!(
        expand_tilde_with("/srv/logs", home),
        PathBuf::from("/srv/logs")
    );
    // Without a home there is nothing to expand against, so the caller gets the
    // text back and reports it rather than resolving somewhere unexpected.
    assert_eq!(expand_tilde_with("~/logs", None), PathBuf::from("~/logs"));
}

#[test]
fn an_output_folder_problem_explains_itself() {
    use std::path::Path;

    let home = Some(Path::new(ABSOLUTE));
    // Empty is the default, not a problem.
    assert_eq!(output_dir_problem_with("", home), None);
    assert_eq!(output_dir_problem_with("   ", home), None);
    assert_eq!(output_dir_problem_with(ABSOLUTE, home), None);
    assert_eq!(output_dir_problem_with("~/logs", home), None);

    // Each rejection says why, since the alternative is a text field that
    // silently does nothing.
    assert!(output_dir_problem_with("relative/logs", home)
        .expect("relative is rejected")
        .contains("absolute"));
    assert!(output_dir_problem_with("~ada/logs", home)
        .expect("~user is rejected")
        .contains("leading"));
    assert!(output_dir_problem_with("~/logs", None)
        .expect("no home is rejected")
        .contains("HOME"));
}

#[test]
fn ui_theme_names_on_disk_match_their_variants() {
    // `stored_name` is hand-written but must agree with what serde actually
    // writes, since that is the real on-disk representation and the two would
    // otherwise drift apart silently.
    for theme in UiTheme::ALL {
        let encoded = serde_json::to_string(&theme).expect("encode theme");
        assert_eq!(
            encoded,
            format!("\"{}\"", theme.stored_name()),
            "{theme:?} serializes differently from its stored_name"
        );
        assert_eq!(UiTheme::from_stored_name(theme.stored_name()), theme);
    }
}

#[test]
fn a_terminal_scheme_that_is_gone_is_replaced_by_name() {
    use openxterm::ui_prefs::{CustomThemeConfig, TerminalProfileConfig};

    let profile = |theme: Option<&str>| TerminalProfileConfig {
        name: "ops".to_string(),
        theme: theme.map(str::to_string),
        ..TerminalProfileConfig::default()
    };
    let prefs = UiPrefs {
        terminal_theme: "Visibone Alt. 2".to_string(),
        terminal_profiles: vec![
            profile(Some("Dracula")),
            profile(Some("Nord")),
            profile(Some("Ink Light")),
            profile(Some("Somebody else's")),
            profile(None),
        ],
        // Their own, by a name that used to be built in: it stays theirs.
        custom_themes: vec![CustomThemeConfig {
            name: "Nord".to_string(),
            ..CustomThemeConfig::default()
        }],
        ..UiPrefs::default()
    }
    .with_todays_schemes();
    // The picker shows the name of what is drawn, not one it does not offer.
    assert_eq!(prefs.terminal_theme, "Slate Dark");
    let themes: Vec<_> = prefs
        .terminal_profiles
        .iter()
        .map(|profile| profile.theme.as_deref())
        .collect();
    assert_eq!(
        themes,
        [
            Some("Plum Dark"),
            Some("Nord"),
            Some("Ink Light"),
            Some("Somebody else's"),
            None
        ]
    );
}

#[test]
fn a_retired_theme_name_does_not_take_the_prefs_file_with_it() {
    // Catppuccin Mocha is one of the schemes that are gone.
    // Anyone who had it selected must keep every *other* preference they set:
    // `UiPrefs::load` falls back to defaults on any parse error, so a hard
    // failure here would quietly discard the whole file.
    let stale = r#"{"ui_theme":"CatppuccinMocha","sidebar_width":300.0,"gradients":false}"#;
    let prefs: UiPrefs = serde_json::from_str(stale).expect("a retired theme name still parses");
    assert_eq!(prefs.sidebar_width, 300.0);
    assert!(!prefs.gradients);
    // Mapped to the nearest one there is rather than reset, so the window does
    // not change character on the upgrade. Catppuccin Mocha was dark purple.
    assert_eq!(prefs.ui_theme, UiTheme::PlumDark);

    // A name from no version at all is not worth guessing about; it falls back
    // to the default, and again keeps the rest of the file.
    let unknown: UiPrefs =
        serde_json::from_str(r#"{"ui_theme":"NeverExisted","sidebar_width":300.0}"#)
            .expect("an unknown theme name still parses");
    assert_eq!(unknown.ui_theme, UiTheme::System);
    assert_eq!(unknown.sidebar_width, 300.0);
}

#[test]
fn the_sftp_pane_opens_on_connect_but_moves_only_when_asked() {
    // A prefs file predating the fields must get the same answer as a fresh
    // install rather than silently landing on false.
    let defaults = UiPrefs::default();
    assert!(defaults.sftp_pane_on_connect);
    assert!(!defaults.sftp_auto_follow);

    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(legacy.sftp_pane_on_connect);
    assert!(!legacy.sftp_auto_follow);
    // The old always-on key no longer turns following on.
    let old: UiPrefs =
        serde_json::from_str(r#"{"sftp_follow_terminal": true}"#).expect("old prefs parse");
    assert!(!old.sftp_auto_follow);

    let prefs = UiPrefs {
        sftp_pane_on_connect: false,
        sftp_auto_follow: true,
        ..UiPrefs::default()
    };
    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");
    assert!(!decoded.sftp_pane_on_connect);
    assert!(decoded.sftp_auto_follow);
}

#[test]
fn sidebar_folders_open_on_double_click_unless_asked_otherwise() {
    assert!(!UiPrefs::default().sidebar_single_click_open);
    let legacy: UiPrefs = serde_json::from_str("{}").expect("legacy prefs parse");
    assert!(!legacy.sidebar_single_click_open);

    let prefs = UiPrefs {
        sidebar_single_click_open: true,
        ..UiPrefs::default()
    };
    let decoded: UiPrefs =
        serde_json::from_str(&serde_json::to_string(&prefs).expect("encode")).expect("decode");
    assert!(decoded.sidebar_single_click_open);
}

#[test]
fn an_imported_terminal_look_adds_a_profile_and_theme_once() {
    use openxterm::mobaxterm_import::TerminalLook;

    let look = TerminalLook {
        name: "MobaXterm #00ff00 on #000000".into(),
        font_size: Some(20.0),
        foreground: [0, 255, 0],
        background: [0, 0, 0],
    };
    let mut prefs = UiPrefs::default();

    assert!(prefs.adopt_terminal_look(&look));
    assert!(
        !prefs.adopt_terminal_look(&look),
        "a re-import adds nothing"
    );

    let (theme, size) = prefs.effective_appearance(Some(&look.name));
    assert_eq!(theme, look.name);
    assert_eq!(size, 20.0);
    let custom = prefs
        .custom_themes
        .iter()
        .find(|theme| theme.name == look.name)
        .expect("theme added");
    assert_eq!(custom.foreground, [0, 255, 0]);
}

/// A preferences file written before profiles had a working directory or a
/// font family still loads, with both unset.
#[test]
fn profiles_saved_before_working_directory_and_font_family_still_load() {
    let json = r#"{"terminal_profiles":[{"name":"ops","shell":"/bin/zsh","theme":null,"font_size":13.0}]}"#;
    let prefs: UiPrefs = serde_json::from_str(json).expect("old preferences load");
    let profile = prefs.profile("ops").expect("profile kept");
    assert_eq!(profile.shell.as_deref(), Some("/bin/zsh"));
    assert_eq!(profile.font_family, None);
    assert_eq!(profile.working_directory, None);
}

#[test]
fn a_profile_working_directory_expands_tilde_and_unset_means_inherited() {
    let home = std::path::Path::new("/home/ops");
    let mut profile = openxterm::ui_prefs::TerminalProfileConfig {
        name: "work".to_string(),
        working_directory: Some("~/src/app".to_string()),
        ..openxterm::ui_prefs::TerminalProfileConfig::default()
    };
    assert_eq!(
        profile.start_directory(Some(home)),
        Some(std::path::PathBuf::from("/home/ops/src/app"))
    );
    profile.working_directory = Some("/srv/www".to_string());
    assert_eq!(
        profile.start_directory(Some(home)),
        Some(std::path::PathBuf::from("/srv/www"))
    );
    profile.working_directory = Some("   ".to_string());
    assert_eq!(profile.start_directory(Some(home)), None);
    profile.working_directory = None;
    assert_eq!(profile.start_directory(Some(home)), None);
}

#[test]
fn profile_font_families_are_distinct_sorted_and_skip_blanks() {
    let profile = |name: &str, family: Option<&str>| openxterm::ui_prefs::TerminalProfileConfig {
        name: name.to_string(),
        font_family: family.map(str::to_string),
        ..openxterm::ui_prefs::TerminalProfileConfig::default()
    };
    let prefs = UiPrefs {
        terminal_profiles: vec![
            profile("a", Some("Iosevka")),
            profile("b", Some("Fira Code")),
            profile("c", Some("Iosevka")),
            profile("d", Some(" ")),
            profile("e", None),
        ],
        ..UiPrefs::default()
    };
    assert_eq!(prefs.profile_font_families(), ["Fira Code", "Iosevka"]);
    assert_eq!(
        prefs.profile_font_family(Some("b")).as_deref(),
        Some("Fira Code")
    );
    assert_eq!(prefs.profile_font_family(Some("d")), None);
    assert_eq!(prefs.profile_font_family(None), None);
}

#[test]
fn a_profile_is_summed_up_by_what_it_sets() {
    let mut profile = openxterm::ui_prefs::TerminalProfileConfig {
        name: "Work".to_string(),
        ..openxterm::ui_prefs::TerminalProfileConfig::default()
    };
    assert_eq!(profile.summary(), "Uses your normal settings");
    profile.shell = Some("  ".to_string());
    assert_eq!(profile.summary(), "Uses your normal settings");
    profile.shell = Some("/bin/zsh".to_string());
    profile.font_size = Some(16.0);
    profile.working_directory = Some("~/src/work".to_string());
    assert_eq!(profile.summary(), "/bin/zsh \u{b7} 16 pt \u{b7} ~/src/work");
}
