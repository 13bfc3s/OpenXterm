use openxterm::native_window::{describe_native_window_plan, run_native_workstation};
use openxterm::{APP_NAME, SUMMARY};

/// Passwords are copied by libraries that do not wipe them.
#[global_allocator]
static ALLOCATOR: openxterm::wiping_alloc::Wiping<std::alloc::System> =
    openxterm::wiping_alloc::Wiping(std::alloc::System);

fn main() {
    // A tab's program, started through this binary. First of all, because a
    // password session's tab has the SSH_ASKPASS environment below.
    let args: Vec<_> = std::env::args_os().collect();
    if let Some(command) = openxterm::tab_group::requested_command(&args) {
        let error = openxterm::tab_group::run(command);
        eprintln!("openxterm: {}: {error}", command[0].to_string_lossy());
        std::process::exit(127);
    }

    // SSH_ASKPASS mode: OpenSSH re-invokes this binary with the prompt as
    // the only argument and OPENXTERM_ASKPASS_REF in the environment (set
    // only on the ssh/sftp processes OpenXterm spawns). Handle it before
    // normal argument parsing.
    if let Ok(reference) = std::env::var("OPENXTERM_ASKPASS_REF") {
        run_askpass(&reference);
        return;
    }

    let mut args = std::env::args().skip(1);

    match args.next().as_deref() {
        Some("--version") | Some("-V") => print_version(),
        Some("--help") | Some("-h") => print_help(),
        Some("--cli") => print_cli_status(),
        Some("--daemon") => {
            let Some(id) = args.next().and_then(|s| s.parse().ok()) else {
                std::process::exit(2)
            };
            let Some(shell) = args.next() else {
                std::process::exit(2)
            };
            // Not from `args`: a folder's name need not be valid text.
            let Some(folder) = std::env::args_os().nth(4) else {
                std::process::exit(2)
            };
            let key = match std::env::args_os().nth(5) {
                Some(next) if next == openxterm::persistent_shell::KEY_ON_STDIN => {
                    openxterm::recovery::RecoveryKey::read(&mut std::io::stdin()).ok()
                }
                _ => None,
            };
            if let Err(e) = openxterm::persistent_shell::serve(id, shell, folder.as_ref(), key) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("--gui-plan") => print_gui_plan(),
        Some("--check-update") => std::process::exit(run_update(false)),
        Some("--update") => std::process::exit(run_update(true)),
        None => launch_gui(),
        Some(arg) => {
            eprintln!("error: unknown argument '{arg}'\n");
            print_help();
            std::process::exit(2);
        }
    }
}

fn print_version() {
    // The first line stays exactly `OpenXterm <version>`: install.sh and the
    // install tests compare it.
    // In one write: whoever reads only the first line (`| head -1`) may be gone
    // before a second one, and printing to a closed pipe is a panic.
    let text = format!(
        "{APP_NAME} {}\n{}\n",
        env!("CARGO_PKG_VERSION"),
        openxterm::build_identity().describe()
    );
    print!("{text}");
}

fn print_help() {
    println!("{APP_NAME}");
    println!("{SUMMARY}");
    println!();
    println!("Usage:");
    println!("  openxterm [OPTIONS]");
    println!();
    println!("Default:");
    println!("  Launch the GUI workstation window");
    println!();
    println!("Options:");
    println!("  --cli            Show CLI status instead of launching the GUI");
    println!("  --gui-plan       Print the native GUI workstation plan without starting it");
    println!("  --check-update   Say whether a newer build is available");
    println!("  --update         Install the newest build over this one, if there is one");
    println!("  -h, --help       Show this help text");
    println!("  -V, --version    Show version information");
}

fn print_cli_status() {
    println!("{APP_NAME}");
    println!("{SUMMARY}");
    println!();
    println!("GUI workstation: available through native eframe window");
    println!("Run `openxterm` to launch the persistent workstation shell.");
}

/// `--check-update` and `--update`. Exit status: 0 up to date or updated,
/// 1 failed or not updatable from here, 10 an update is available (check
/// only), so a script can tell the three apart.
fn run_update(install: bool) -> i32 {
    use openxterm::updater::{CargoInstall, InstallKind};

    let installation = openxterm::self_update::detect();
    if let (InstallKind::ReleaseInstall, Some(release)) =
        (installation.kind, installation.release.as_ref())
    {
        println!(
            "OpenXterm {} installed from a release under {} ({}).",
            release.version,
            release.prefix.display(),
            release.verified
        );
        return match openxterm::self_update::run_release_installer(release, !install) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("error: {error}");
                1
            }
        };
    }
    let cargo = match (installation.kind, installation.cargo) {
        (InstallKind::CargoInstall, Some(cargo)) => cargo,
        (InstallKind::SourceCheckout, _) => {
            eprintln!(
                "This OpenXterm runs from a git checkout{}; update it with git pull and \
                 cargo build, or with Help > Check for updates in the window.",
                installation
                    .checkout
                    .map(|root| format!(" ({})", root.display()))
                    .unwrap_or_default()
            );
            return 1;
        }
        (kind, _) => {
            eprintln!("{}", kind.advice());
            return 1;
        }
    };
    println!(
        "Installed from {}{} at {}",
        cargo.git_url,
        cargo
            .branch
            .as_deref()
            .map(|branch| format!(" ({branch})"))
            .unwrap_or_default(),
        CargoInstall::short(&cargo.rev)
    );
    let latest = match openxterm::self_update::latest_commit(&cargo) {
        Ok(latest) => latest,
        Err(error) => {
            eprintln!("error: {error}");
            return 1;
        }
    };
    if latest == cargo.rev {
        println!("OpenXterm is up to date.");
        return 0;
    }
    println!(
        "A newer build is available: {}",
        CargoInstall::short(&latest)
    );
    if !install {
        println!("Run `openxterm --update` to install it.");
        return 10;
    }
    // Cargo's own lines say what it is compiling; they are the progress.
    match openxterm::self_update::reinstall(&cargo, |line| eprintln!("{line}"), |_| {}) {
        Ok(()) => {
            println!(
                "Updated to {}. Restart OpenXterm to use it.",
                CargoInstall::short(&latest)
            );
            0
        }
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

fn print_gui_plan() {
    println!("{}", describe_native_window_plan());
}

fn launch_gui() {
    if std::env::var_os("OPENXTERM_GUI_DRY_RUN").is_some() {
        println!("{}", describe_native_window_plan());
        return;
    }

    // Before anything can fail. Every user-facing notice also lands here, so a
    // bug report has something to attach beyond one line of status-bar text.
    openxterm::logging::install_default();
    openxterm::logging::record(
        openxterm::logging::Level::Info,
        None,
        "starting the workstation",
        &[("version", env!("CARGO_PKG_VERSION"))],
    );

    openxterm::tab_group::enable();
    if let Err(error) = run_native_workstation() {
        eprintln!("Failed to launch native GUI workstation: {error}");
        eprintln!("Run `openxterm --cli` for the text status screen.");
        std::process::exit(1);
    }
}

fn run_askpass(reference: &str) {
    use openxterm::askpass::prompt_for_secret;
    use openxterm::credentials::{askpass_resolve, KeyringCredentialStore};

    let prompt = std::env::args().nth(1).unwrap_or_default();
    // The keyring first; a window only when it has no answer. Previously this
    // exited 1 there, so a session whose secret was missing, deleted or behind
    // a locked keyring could not authenticate at all -- and because
    // SSH_ASKPASS_REQUIRE=force stops OpenSSH falling back to the tty, there
    // was nowhere for the user to type.
    let resolved = askpass_resolve(
        &prompt,
        reference,
        &KeyringCredentialStore::new(),
        prompt_for_secret,
    );
    match resolved {
        // Only the secret reaches stdout: that pipe is read by OpenSSH.
        Ok(secret) => println!("{}", secret.expose()),
        Err(error) => {
            eprintln!("openxterm askpass: {error}");
            std::process::exit(1);
        }
    }
}
