use openxterm::workstation::{ExecStyle, TerminalEmulator, WorkstationLayout};

#[test]
fn workstation_layout_summary_names_workstation_style_regions() {
    // `summary()` is the whole public surface of the layout: it is what
    // native_window::section_detail_text renders for the Local Terminal
    // section, so it is the only thing worth asserting on. The nested
    // tab/pane types are private.
    let summary = WorkstationLayout::default_local_terminal().summary();

    assert!(summary.contains("sidebar: Sessions"), "{summary}");
    assert!(summary.contains("tab: Local Terminal"), "{summary}");
    assert!(summary.contains("pane: Local Terminal"), "{summary}");
    assert!(summary.contains("status: Ready"), "{summary}");
    // The pane names the shell it would run.
    assert!(
        summary
            .lines()
            .any(|line| line.starts_with("command: ") && line.contains("sh")),
        "{summary}"
    );
}

#[test]
fn local_terminal_launch_plan_uses_structured_argv_without_shell_string() {
    let emulator = TerminalEmulator::new("x-terminal-emulator", ExecStyle::DashE);
    let plan = emulator.plan_for(&["/bin/sh".to_string()]);

    assert_eq!(plan.program(), "x-terminal-emulator");
    assert_eq!(plan.args(), &["-e".to_string(), "/bin/sh".to_string()]);
    assert!(!plan.args().join(" ").contains(";"));
    assert_eq!(plan.describe(), "x-terminal-emulator -e /bin/sh");
}

#[test]
fn emulator_exec_styles_place_command_argv_correctly() {
    let argv = vec!["ssh".to_string(), "-p".to_string(), "22".to_string()];

    let gnome = TerminalEmulator::new("gnome-terminal", ExecStyle::DoubleDash).plan_for(&argv);
    assert_eq!(gnome.describe(), "gnome-terminal -- ssh -p 22");

    let kitty = TerminalEmulator::new("kitty", ExecStyle::Trailing).plan_for(&argv);
    assert_eq!(kitty.describe(), "kitty ssh -p 22");

    let xfce = TerminalEmulator::new("xfce4-terminal", ExecStyle::DashX).plan_for(&argv);
    assert_eq!(xfce.describe(), "xfce4-terminal -x ssh -p 22");
}

#[test]
fn known_emulator_styles_match_binary_names_even_with_full_paths() {
    assert_eq!(
        TerminalEmulator::known_style("/usr/bin/gnome-terminal"),
        Some(ExecStyle::DoubleDash)
    );
    assert_eq!(
        TerminalEmulator::known_style("kitty"),
        Some(ExecStyle::Trailing)
    );
    assert_eq!(TerminalEmulator::known_style("unknown-term"), None);
}
