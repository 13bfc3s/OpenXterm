//! What the palette and the menu bar contain, and how a query scores.
//!
//! Rendering the menu bar is covered in `tests/native_window.rs`; this file
//! covers the command set the shell draws.

use openxterm::controllers::command_palette::{
    build_menu_bar, build_palette_entries, filter_palette, palette_score, Menu, MenuCommand,
    MenuItem, PaletteCommand,
};

#[test]
fn palette_score_matches_subsequences_and_ranks_earlier_contiguous_hits() {
    // Subsequence match succeeds; non-subsequence fails.
    assert!(palette_score("split", "Split pane right").is_some());
    assert!(palette_score("spr", "Split pane right").is_some()); // s-p-r subsequence
    assert!(palette_score("zzz", "Split pane right").is_none());
    // Empty query matches everything at score 0.
    assert_eq!(palette_score("", "anything"), Some(0));
    // Case-insensitive.
    assert!(palette_score("SPLIT", "split pane").is_some());
    // A contiguous prefix scores better (lower) than a scattered match.
    let prefix = palette_score("set", "Settings").unwrap();
    let scattered = palette_score("set", "Send terminal text").unwrap();
    assert!(prefix < scattered, "prefix {prefix} scattered {scattered}");
}

#[test]
fn filter_palette_orders_by_score_then_drops_nonmatches() {
    let entries = build_palette_entries(true, &[], &[]);
    // A query surfaces the split commands and excludes unrelated ones.
    let hits = filter_palette(&entries, "split");
    assert!(!hits.is_empty());
    for &i in &hits {
        assert!(entries[i].title.to_lowercase().contains("split"));
    }
    // Empty query returns every entry.
    assert_eq!(filter_palette(&entries, "").len(), entries.len());
    // Gibberish returns nothing.
    assert!(filter_palette(&entries, "qzxwv").is_empty());
}

#[test]
fn palette_entries_are_context_and_data_sensitive() {
    let sessions = vec!["prod".to_string(), "staging".to_string()];
    let snippets = vec!["deploy".to_string()];

    // With a terminal focused: terminal actions + snippets appear.
    let with_term = build_palette_entries(true, &sessions, &snippets);
    assert!(with_term
        .iter()
        .any(|e| e.command == PaletteCommand::ClearScrollback));
    assert!(with_term
        .iter()
        .any(|e| e.command == PaletteCommand::SendSnippet("deploy".to_string())));
    assert!(with_term
        .iter()
        .any(|e| e.command == PaletteCommand::OpenSession("prod".to_string())));

    // Without a terminal: terminal-only actions and snippets drop out,
    // but sessions and workspace sections remain.
    let no_term = build_palette_entries(false, &sessions, &snippets);
    assert!(!no_term
        .iter()
        .any(|e| e.command == PaletteCommand::ClearScrollback));
    assert!(!no_term
        .iter()
        .any(|e| matches!(e.command, PaletteCommand::SendSnippet(_))));
    assert!(no_term
        .iter()
        .any(|e| e.command == PaletteCommand::OpenSession("staging".to_string())));
    assert!(no_term.iter().any(|e| e.command
        == PaletteCommand::Shortcut(
            openxterm::controllers::terminal_workspace::WorkstationShortcut::OpenSettings
        )));
}

/// The commands a user can actually choose: greyed-out items do not count.
fn menu_run_commands(menus: &[Menu]) -> Vec<PaletteCommand> {
    menus
        .iter()
        .flat_map(|menu| &menu.items)
        .filter_map(|item| match item {
            MenuItem::Action {
                command: MenuCommand::Run(command),
                enabled: true,
                ..
            } => Some(command.clone()),
            _ => None,
        })
        .collect()
}

fn menu_labels(menus: &[Menu], title: &str) -> Vec<String> {
    menus
        .iter()
        .find(|menu| menu.title == title)
        .unwrap()
        .items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn menu_bar_exposes_the_documented_top_level_menus() {
    let menus = build_menu_bar(true, &[], &[], "9.9.9");
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title).collect();
    assert_eq!(
        titles,
        ["Terminal", "Sessions", "View", "Tools", "Settings", "Macros", "Help"]
    );
    // Help's About item carries the running version.
    let help = menus.iter().find(|m| m.title == "Help").unwrap();
    assert!(help.items.iter().any(|item| matches!(
        item,
        MenuItem::Action {
            label,
            command: MenuCommand::Run(PaletteCommand::About),
            ..
        } if label.contains("9.9.9")
    )));
}

#[test]
fn menu_bar_dispatches_through_shared_palette_commands() {
    // Every core palette action must also be reachable from the menu bar,
    // built from the same command definitions so the two never diverge.
    let sessions = vec!["prod".to_string()];
    let snippets = vec!["deploy".to_string()];
    let palette = build_palette_entries(true, &sessions, &snippets);
    let menu_commands = menu_run_commands(&build_menu_bar(true, &sessions, &snippets, "1.0.0"));

    for entry in &palette {
        assert!(
            menu_commands.contains(&entry.command),
            "menu bar is missing palette command {:?}",
            entry.command
        );
    }

    // The menus add the palette overlay itself as a chrome-only action.
    let menus = build_menu_bar(true, &sessions, &snippets, "1.0.0");
    assert!(menus.iter().flat_map(|m| &m.items).any(|item| matches!(
        item,
        MenuItem::Action {
            command: MenuCommand::OpenPalette,
            ..
        }
    )));
}

#[test]
fn menu_bar_is_context_sensitive_like_the_palette() {
    let sessions = vec!["prod".to_string(), "staging".to_string()];
    let snippets = vec!["deploy".to_string()];

    // With a terminal: terminal actions and snippets are present.
    let with_term = menu_run_commands(&build_menu_bar(true, &sessions, &snippets, "1"));
    assert!(with_term.contains(&PaletteCommand::ClearScrollback));
    assert!(with_term.contains(&PaletteCommand::SendSnippet("deploy".to_string())));
    assert!(with_term.contains(&PaletteCommand::OpenSession("prod".to_string())));

    // Without a terminal: terminal-only actions and snippets cannot be
    // chosen, but sessions and workspace sections remain reachable.
    let no_term = menu_run_commands(&build_menu_bar(false, &sessions, &snippets, "1"));
    assert!(!no_term.contains(&PaletteCommand::ClearScrollback));
    assert!(!no_term
        .iter()
        .any(|c| matches!(c, PaletteCommand::SendSnippet(_))));
    assert!(no_term.contains(&PaletteCommand::OpenSession("staging".to_string())));
    assert!(no_term.contains(&PaletteCommand::Shortcut(
        openxterm::controllers::terminal_workspace::WorkstationShortcut::OpenSettings
    )));

    // The Macros menu explains why snippets are unavailable rather than
    // silently vanishing.
    let menus = build_menu_bar(false, &sessions, &snippets, "1");
    let macros = menus.iter().find(|m| m.title == "Macros").unwrap();
    assert!(macros
        .items
        .iter()
        .any(|item| matches!(item, MenuItem::Info(_))));
}

#[test]
fn palette_exposes_broadcast_and_host_stats_toggles() {
    // Host-stats toggle is always available; broadcast is terminal-only.
    let with_term = build_palette_entries(true, &[], &[]);
    assert!(with_term
        .iter()
        .any(|e| e.command == PaletteCommand::ToggleHostStats));
    assert!(with_term
        .iter()
        .any(|e| e.command == PaletteCommand::ToggleBroadcast));

    let no_term = build_palette_entries(false, &[], &[]);
    assert!(no_term
        .iter()
        .any(|e| e.command == PaletteCommand::ToggleHostStats));
    assert!(!no_term
        .iter()
        .any(|e| e.command == PaletteCommand::ToggleBroadcast));
}

#[test]
fn the_terminal_menu_offers_save_and_print() {
    use openxterm::controllers::command_palette::{
        build_menu_bar, MenuCommand, MenuItem, PaletteCommand,
    };

    let menus = build_menu_bar(true, &[], &[], "0.1.0");
    let terminal = &menus
        .iter()
        .find(|menu| menu.title == "Terminal")
        .unwrap()
        .items;
    let commands: Vec<&MenuCommand> = terminal
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { command, .. } => Some(command),
            _ => None,
        })
        .collect();
    assert!(commands.contains(&&MenuCommand::Run(PaletteCommand::SaveTerminalText)));
    assert!(commands.contains(&&MenuCommand::Run(PaletteCommand::PrintTerminalText)));
}

#[test]
fn help_lists_the_keyboard_shortcuts() {
    use openxterm::controllers::command_palette::{
        build_menu_bar, keyboard_shortcuts, MenuCommand, MenuItem, PaletteCommand,
    };

    let menus = build_menu_bar(false, &[], &[], "0.1.0");
    let help = &menus
        .iter()
        .find(|menu| menu.title == "Help")
        .unwrap()
        .items;
    assert!(help.iter().any(|item| matches!(
        item,
        MenuItem::Action {
            command: MenuCommand::Run(PaletteCommand::ShowShortcuts),
            ..
        }
    )));
    let shortcuts = keyboard_shortcuts();
    assert!(shortcuts
        .iter()
        .any(|(keys, _)| keys.contains("Ctrl+Shift+T")));
    assert!(shortcuts
        .iter()
        .all(|(keys, action)| !keys.is_empty() && !action.is_empty()));
}

#[test]
fn menus_keep_their_shape_whatever_is_focused() {
    // An action that needs a terminal stays where it is, greyed out, rather
    // than vanishing and moving everything below it.
    let sessions = vec!["prod".to_string()];
    let with_term = build_menu_bar(true, &sessions, &[], "1");
    let no_term = build_menu_bar(false, &sessions, &[], "1");
    for title in ["Terminal", "Sessions", "View", "Tools", "Settings", "Help"] {
        assert_eq!(
            menu_labels(&with_term, title),
            menu_labels(&no_term, title),
            "{title} changed shape"
        );
    }
    let terminal = &no_term
        .iter()
        .find(|m| m.title == "Terminal")
        .unwrap()
        .items;
    let enabled = |wanted: &str| {
        terminal.iter().find_map(|item| match item {
            MenuItem::Action { label, enabled, .. } if label == wanted => Some(*enabled),
            _ => None,
        })
    };
    assert_eq!(enabled("Clear scrollback"), Some(false));
    assert_eq!(enabled("Close tab"), Some(false));
    assert_eq!(enabled("New local terminal"), Some(true));
    assert_eq!(enabled("Quit"), Some(true));
}

#[test]
fn quit_is_the_last_terminal_item_with_its_chord() {
    use openxterm::controllers::terminal_workspace::WorkstationShortcut;

    let menus = build_menu_bar(false, &[], &[], "1");
    let terminal = &menus.iter().find(|m| m.title == "Terminal").unwrap().items;
    assert_eq!(
        terminal.last(),
        Some(&MenuItem::Action {
            label: "Quit".to_string(),
            hint: "Ctrl+Shift+Q".to_string(),
            command: MenuCommand::Run(PaletteCommand::Shortcut(WorkstationShortcut::Quit)),
            enabled: true,
        })
    );
    assert!(keyboard_shortcuts_mention("Ctrl+Shift+Q"));
}

fn keyboard_shortcuts_mention(chord: &str) -> bool {
    openxterm::controllers::command_palette::keyboard_shortcuts()
        .iter()
        .any(|(keys, _)| keys.contains(chord))
}

#[test]
fn the_sessions_menu_starts_with_new_and_quick_connect_and_caps_the_list() {
    use openxterm::controllers::command_palette::MENU_SESSION_LIMIT;

    let many: Vec<String> = (0..MENU_SESSION_LIMIT + 5)
        .map(|n| format!("host-{n:02}"))
        .collect();
    let menus = build_menu_bar(false, &many, &[], "1");
    let labels = menu_labels(&menus, "Sessions");
    assert_eq!(
        &labels[..3],
        [
            "New session\u{2026}",
            "Quick connect",
            "Manage sessions\u{2026}"
        ]
    );
    let listed = menu_run_commands(&menus)
        .into_iter()
        .filter(|command| matches!(command, PaletteCommand::OpenSession(_)))
        .count();
    assert_eq!(listed, MENU_SESSION_LIMIT);
    assert_eq!(labels.last().unwrap(), "5 more in Sessions\u{2026}");

    let commands = menu_run_commands(&menus);
    assert!(commands.contains(&PaletteCommand::NewSession));
    assert!(commands.contains(&PaletteCommand::QuickConnect));
}

/// Every menu action is also in the palette, and the palette is a keyboard
/// path (Ctrl+Shift+P), so nothing in the menus is mouse-only. With the
/// existing test (every palette action is in the menus) the two offer the
/// same set, whatever has focus.
#[test]
fn every_menu_action_is_in_the_palette_too() {
    let sessions = vec!["prod".to_string()];
    let snippets = vec!["deploy".to_string()];
    for has_terminal in [true, false] {
        let palette: Vec<PaletteCommand> =
            build_palette_entries(has_terminal, &sessions, &snippets)
                .into_iter()
                .map(|entry| entry.command)
                .collect();
        let menus = build_menu_bar(has_terminal, &sessions, &snippets, "1.0.0");
        let missing: Vec<PaletteCommand> = menu_run_commands(&menus)
            .into_iter()
            .filter(|command| !palette.contains(command))
            .collect();
        assert!(
            missing.is_empty(),
            "in the menus but not the palette (terminal: {has_terminal}): {missing:?}"
        );
    }
}

/// One Settings, not two: the palette and the menus both open it through
/// the Ctrl+, action.
#[test]
fn settings_is_one_action_everywhere() {
    let palette = build_palette_entries(false, &[], &[]);
    let settings: Vec<&openxterm::controllers::command_palette::PaletteEntry> = palette
        .iter()
        .filter(|entry| entry.title.contains("Settings"))
        .collect();
    assert_eq!(settings.len(), 1, "{settings:?}");
    assert_eq!(
        settings[0].command,
        PaletteCommand::Shortcut(
            openxterm::controllers::terminal_workspace::WorkstationShortcut::OpenSettings
        )
    );
}

#[test]
fn remote_files_actions_without_a_key_are_in_the_palette() {
    use openxterm::controllers::command_palette::{remote_files_entries, OpenEditEntry};
    use openxterm::controllers::remote_files_toolbar::{
        toolbar, Selected, ToolbarButton, ToolbarInput,
    };

    let selected = [Selected {
        name: "notes.txt",
        directory: false,
    }];
    let bar = toolbar(ToolbarInput {
        here: "/home/tester",
        selected: &selected,
        has_parent: true,
        ready: true,
        shell: true,
        clipboard: false,
    });
    let edits = [OpenEditEntry {
        session: "box".into(),
        remote_path: "/home/tester/notes.txt".into(),
        unsent: true,
    }];
    let entries = remote_files_entries(Some(&bar), Some(false), &edits);
    let commands: Vec<&PaletteCommand> = entries.iter().map(|entry| &entry.command).collect();
    // The buttons the listing has no key for, and nothing it does have a
    // key for (Rename is F2, Delete is Delete, Copy is Ctrl+C).
    for button in [
        ToolbarButton::Upload,
        ToolbarButton::Download,
        ToolbarButton::NewFolder,
        ToolbarButton::Terminal,
        ToolbarButton::Home,
    ] {
        assert!(
            commands.contains(&&PaletteCommand::RemoteFiles(button)),
            "{button:?}"
        );
    }
    for button in [
        ToolbarButton::Rename,
        ToolbarButton::Delete,
        ToolbarButton::Copy,
    ] {
        assert!(
            !commands.contains(&&PaletteCommand::RemoteFiles(button)),
            "{button:?}"
        );
    }
    assert!(commands.contains(&&PaletteCommand::ToggleFollow));
    assert!(commands.contains(&&PaletteCommand::UploadEdits(
        "box".into(),
        "/home/tester/notes.txt".into()
    )));
    assert!(commands.contains(&&PaletteCommand::FinishEditing(
        "box".into(),
        "/home/tester/notes.txt".into()
    )));
    // A pending save is marked, as the sidebar's button is, and the upload is
    // found by typing what the button says.
    assert!(entries
        .iter()
        .any(|entry| entry.title == "Upload edits \u{25cf}: notes.txt"));
    assert!(!filter_palette(&entries, "upload edits").is_empty());
}

#[test]
fn remote_files_palette_entries_follow_what_the_toolbar_allows() {
    use openxterm::controllers::command_palette::remote_files_entries;
    use openxterm::controllers::remote_files_toolbar::{toolbar, ToolbarButton, ToolbarInput};

    // Nothing selected: no Download; an SFTP-only session: no terminal.
    let bar = toolbar(ToolbarInput {
        here: "/srv",
        selected: &[],
        has_parent: true,
        ready: true,
        shell: false,
        clipboard: false,
    });
    let entries = remote_files_entries(Some(&bar), Some(true), &[]);
    let commands: Vec<&PaletteCommand> = entries.iter().map(|entry| &entry.command).collect();
    assert!(!commands.contains(&&PaletteCommand::RemoteFiles(ToolbarButton::Download)));
    assert!(!commands.contains(&&PaletteCommand::RemoteFiles(ToolbarButton::Terminal)));
    assert!(commands.contains(&&PaletteCommand::RemoteFiles(ToolbarButton::Upload)));
    assert!(entries.iter().any(|entry| entry.title.contains("Pin here")));
    // No Remote files browser on screen: nothing at all.
    assert!(remote_files_entries(None, None, &[]).is_empty());
}

#[test]
fn every_toolbar_button_word_finds_its_section_in_the_palette() {
    let entries = build_palette_entries(false, &[], &[]);
    for (query, section) in [
        ("tunnel", "Port Forwarding"),
        ("tools", "Network Tools"),
        ("sftp", "SFTP Browser"),
    ] {
        let found = filter_palette(&entries, query);
        assert!(
            found
                .iter()
                .any(|&index| entries[index].command == PaletteCommand::OpenSection(section)),
            "{query} -> {section}"
        );
    }
}

#[test]
fn the_menu_bar_cursor_steps_over_what_cannot_be_chosen_and_wraps() {
    use openxterm::controllers::command_palette::{menu_item_step, menu_switch};
    // Action, separator, disabled action, action.
    let selectable = [true, false, false, true];
    assert_eq!(menu_item_step(&selectable, None, true), Some(0));
    assert_eq!(menu_item_step(&selectable, Some(0), true), Some(3));
    assert_eq!(menu_item_step(&selectable, Some(3), true), Some(0));
    assert_eq!(menu_item_step(&selectable, None, false), Some(3));
    assert_eq!(menu_item_step(&selectable, Some(0), false), Some(3));
    assert_eq!(menu_item_step(&[false, false], None, true), None);
    assert_eq!(menu_switch(0, true, 7), 1);
    assert_eq!(menu_switch(0, false, 7), 6);
    assert_eq!(menu_switch(6, true, 7), 0);
}

#[test]
fn every_built_menu_has_something_the_keyboard_can_choose() {
    use openxterm::controllers::command_palette::menu_item_selectable;
    for menu in build_menu_bar(true, &["box".to_string()], &[], "0.1.0") {
        assert!(
            menu.items.iter().any(menu_item_selectable),
            "{} has nothing to choose",
            menu.title
        );
    }
}

#[test]
fn the_tab_menu_and_the_menu_bar_are_in_the_palette() {
    let entries = build_palette_entries(true, &[], &[]);
    for command in [
        PaletteCommand::RenameTab,
        PaletteCommand::DuplicateTab,
        PaletteCommand::CloseOtherTabs,
        PaletteCommand::OpenSessionLog,
    ] {
        assert!(
            entries.iter().any(|entry| entry.command == command),
            "{command:?}"
        );
    }
    // Tab actions need a tab.
    let none = build_palette_entries(false, &[], &[]);
    assert!(!none
        .iter()
        .any(|entry| entry.command == PaletteCommand::RenameTab));
    // The chord that opens the menus is listed with the others.
    assert!(
        openxterm::controllers::command_palette::keyboard_shortcuts()
            .iter()
            .any(|(_, what)| *what == "Open the menu bar")
    );
}

/// Every sidebar view can be reached from the palette, so none of them is
/// mouse-only: Remote files through its shortcut, the rest directly.
#[test]
fn every_sidebar_view_is_in_the_palette() {
    use openxterm::controllers::terminal_workspace::WorkstationShortcut;
    use openxterm::ui_prefs::SidebarMode;
    let entries = build_palette_entries(false, &[], &[]);
    let reaches = |mode: SidebarMode| {
        entries.iter().any(|entry| match &entry.command {
            PaletteCommand::Sidebar(target) => *target == mode,
            PaletteCommand::Shortcut(WorkstationShortcut::FocusRemoteFiles) => {
                mode == SidebarMode::RemoteFiles
            }
            _ => false,
        })
    };
    for mode in [
        SidebarMode::Sessions,
        SidebarMode::Tools,
        SidebarMode::Snippets,
        SidebarMode::RemoteFiles,
    ] {
        assert!(reaches(mode), "{mode:?} is not in the palette");
    }
    let titles: Vec<&str> = entries.iter().map(|entry| entry.title.as_str()).collect();
    for title in ["Go to Sessions", "Go to Tools", "Go to Snippets"] {
        assert!(titles.contains(&title), "{title}");
    }
}
