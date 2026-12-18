use crate::diagnostics::{AppError, ErrorKind};
use crate::sessions::{AuthMethod, SessionProfile, X11ForwardingMode};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SshCommand {
    program: String,
    argv: Vec<String>,
}

/// End `argv`'s options and name the host: `--`, then `destination`.
///
/// The `--` is what keeps a session's own fields from being read as options.
/// Without it a username of `-oProxyCommand=…` made the destination
/// `-oProxyCommand=…@host`, which ssh parses as an option and runs on
/// connect. Session validation refuses such names too; this holds even if a
/// field slips past it. `sftp` takes the same terminator.
pub fn push_destination(argv: &mut Vec<String>, destination: String) {
    argv.push("--".to_string());
    argv.push(destination);
}

/// Take the trailing destination (and the `--` before it) off `argv`, so
/// options can be added ahead of it; [`push_destination`] puts it back.
pub fn take_destination(argv: &mut Vec<String>) -> String {
    let destination = argv.pop().expect("argv always ends in a destination");
    if argv.last().is_some_and(|last| last == "--") {
        argv.pop();
    }
    destination
}

impl SshCommand {
    /// Build the argv for `profile`, without connection multiplexing.
    ///
    /// Pure: it reads no environment and touches no filesystem, which is what
    /// keeps the argv tests hermetic. Live callers want
    /// [`Self::from_profile_multiplexed`] so a terminal and the file browser
    /// for the same host share one authenticated connection.
    pub fn from_profile(profile: &SessionProfile) -> Result<Self, AppError> {
        Self::build(profile, &[])
    }

    /// Build the argv for `profile`, reusing (or becoming) the shared master
    /// connection for this destination.
    ///
    /// `control_path` is the socket template from
    /// [`crate::control_master::prepare`]; `None` means multiplexing is
    /// unavailable and the connection is made on its own, exactly as before.
    pub fn from_profile_multiplexed(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Self, AppError> {
        let extra = control_path
            .map(crate::control_master::control_master_args)
            .unwrap_or_default();
        Self::build(profile, &extra)
    }

    /// A command for background work over `profile`'s connection — the
    /// status bar's metrics, for one — as a client of the shared connection
    /// that never becomes a master. Without multiplexing it stands alone.
    ///
    /// It carries none of the session's forwards: those are the terminal's to
    /// hold. A probe asking for them again either fails to bind every few
    /// seconds or, once the terminal has gone, binds them itself for a moment.
    pub fn shared_client(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Self, AppError> {
        let extra = control_path
            .map(crate::control_master::control_client_args)
            .unwrap_or_default();
        Self::build(&background(profile), &extra)
    }

    /// The argv that establishes a shared master connection and nothing else.
    ///
    /// `ControlMaster=auto` and `-N`: become the master if none is listening,
    /// and run no command. Used when a file browser is opened for a host with
    /// no terminal on it: without this, every listing is a client with no
    /// master to reuse and pays a full handshake, which is the slowness this
    /// whole module exists to remove.
    ///
    /// Not `-M`, which insists on being the master: against a socket that
    /// already exists it disables multiplexing and holds a plain connection
    /// open forever. Under `auto` it becomes a client with nothing to do and
    /// exits. Not `-f` either: once it is the master, `ControlPersist` moves
    /// it to the background by itself, and a process that did *not* become
    /// the master (it lost a race with a terminal connecting at the same
    /// moment) stays in the foreground, where the caller can see that and end
    /// it ([`crate::control_master::lost_master_race`]).
    ///
    /// Returns `None` when multiplexing is unavailable; there is then no
    /// master to start and every connection stands alone, as before.
    /// Keepalive for the connections that carry browsing and transfers when
    /// the session sets none: a peer that stops answering without closing
    /// anything (a dropped Wi-Fi link, a vanished host) is then noticed in
    /// `BACKGROUND_KEEPALIVE_SECONDS` × 3 (OpenSSH's `ServerAliveCountMax`)
    /// rather than after TCP's own timeout, many minutes later. Measured in
    /// `tests/live_ssh.rs`: without it, a listing over a stalled network did
    /// not return at all.
    pub const BACKGROUND_KEEPALIVE_SECONDS: u16 = 15;

    pub fn master_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Option<Vec<String>>, AppError> {
        let Some(control_path) = control_path else {
            return Ok(None);
        };
        // The master only carries other connections. It must not claim the
        // session's port forwards: when it won the race against a terminal
        // opening at the same moment, it bound those ports first, and the
        // terminal's own forwards failed with "Address already in use".
        let mut command = Self::build(
            &background(profile),
            &crate::control_master::control_master_args(control_path),
        )?;
        // Between the program name and the destination, which build() put last.
        let destination = take_destination(&mut command.argv);
        if profile.keepalive_seconds.is_none() {
            command.argv.extend([
                "-o".to_string(),
                format!("ServerAliveInterval={}", Self::BACKGROUND_KEEPALIVE_SECONDS),
            ]);
        }
        command.argv.push("-N".to_string());
        push_destination(&mut command.argv, destination);
        Ok(Some(command.argv))
    }

    /// Run `profile`'s remote command on connect, if it has one: `-t` asks for
    /// a pty (the command is usually interactive — htop, tmux attach, a log
    /// tail), and the command follows the destination as ssh's own argument,
    /// never through a local shell. With "keep shell", a login shell takes
    /// over when the command ends, so the tab stays useful.
    ///
    /// Only the interactive terminal applies this. The shared master, tunnels
    /// and status probes build their argv without it and must keep ending in
    /// the destination.
    pub fn with_remote_command(mut self, profile: &SessionProfile) -> Self {
        let Some(command) = profile
            .command
            .as_deref()
            .map(str::trim)
            .filter(|command| !command.is_empty())
        else {
            return self;
        };
        let destination = take_destination(&mut self.argv);
        self.argv.push("-t".to_string());
        push_destination(&mut self.argv, destination);
        self.argv.push(if profile.keep_shell_after_command {
            format!("{command}; exec \"${{SHELL:-/bin/sh}}\" -l")
        } else {
            command.to_string()
        });
        self
    }

    /// Open the shell in `directory` rather than wherever login leaves it:
    /// "Open terminal here" on a remote folder. Like
    /// [`Self::with_remote_command`] it asks for a pty and passes one argument
    /// after the destination; the directory is single-quoted into it, so a
    /// name with spaces, quotes or `$` reaches `cd` as itself. A `cd` that
    /// fails (the folder was removed meanwhile) prints the shell's own error
    /// and the login shell still starts, at home.
    ///
    /// It replaces the session's remote command, if any: asking for a shell in
    /// a folder is asking for a shell, not for that command again.
    pub fn starting_in(mut self, directory: &str) -> Self {
        let destination = take_destination(&mut self.argv);
        self.argv.push("-t".to_string());
        push_destination(&mut self.argv, destination);
        self.argv.push(format!(
            "cd -- {}; exec \"${{SHELL:-/bin/sh}}\" -l",
            shell_quote(directory)
        ));
        self
    }

    /// The argv for a standalone tunnel: `profile`'s port forwards and nothing
    /// else, with no terminal.
    ///
    /// `-N` runs no command and `-T` asks for no pty. `ExitOnForwardFailure`
    /// makes a forward that cannot bind — a local port already taken — end
    /// the connection instead of leaving an `ssh` that looks up and forwards
    /// nothing; the supervisor then reports it and retries. A keepalive is
    /// added when the session has none, or a dead link could look alive for
    /// hours and never be restarted.
    ///
    /// Agent and X11 forwarding are dropped whatever the session says: a
    /// tunnel opens no shell, so they would only give the remote host access
    /// it has no use for. Not multiplexed: a tunnel owns its forwards, and a
    /// shared master would keep them alive after the tunnel was stopped.
    pub fn tunnel_argv(profile: &SessionProfile) -> Result<Vec<String>, AppError> {
        if profile.port_forwards.is_empty() {
            return Err(AppError::new(
                ErrorKind::Configuration,
                "this session has no port forwards to bring up",
            ));
        }
        let mut tunnel = profile.clone();
        tunnel.agent_forwarding = false;
        tunnel.x11_forwarding = None;
        let mut argv = Self::build(&tunnel, &[])?.argv;
        let destination = take_destination(&mut argv);
        argv.extend(["-N", "-T", "-o", "ExitOnForwardFailure=yes"].map(String::from));
        if profile.keepalive_seconds.is_none() {
            argv.extend(["-o", "ServerAliveInterval=30"].map(String::from));
        }
        argv.extend(["-o", "ServerAliveCountMax=3"].map(String::from));
        push_destination(&mut argv, destination);
        Ok(argv)
    }

    /// The argv that reads the directory of this connection's shells from the
    /// remote `/proc` ([`crate::controllers::remote_cwd`]).
    ///
    /// Only over the shared connection, as a client that never becomes a
    /// master: the probe finds shells by walking up to the `sshd` serving its
    /// own connection, so on a separate connection it would find none, and
    /// paying a handshake per Enter is what this must not do. `BatchMode`
    /// keeps a dead master from turning into a password prompt. Returns
    /// `None` without multiplexing.
    pub fn cwd_probe_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Option<Vec<String>>, AppError> {
        let Some(control_path) = control_path else {
            return Ok(None);
        };
        let mut command = Self::build(
            &background(profile),
            &crate::control_master::control_client_args(control_path),
        )?;
        let destination = take_destination(&mut command.argv);
        command
            .argv
            .extend(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5"].map(String::from));
        push_destination(&mut command.argv, destination);
        command.argv.push(format!("sh -c '{CWD_PROBE_SCRIPT}'"));
        Ok(Some(command.argv))
    }

    /// The argv that tests X11 forwarding to `profile`'s server without
    /// opening a terminal: forward with `-X` (or the profile's `-Y`), then
    /// report the `DISPLAY` the server set and whether it has `xauth`, behind
    /// [`X11_PROBE_DISPLAY`] and [`X11_PROBE_XAUTH`] so a login banner cannot
    /// be mistaken for either. [`crate::controllers::x11_probe`] reads the
    /// answer.
    ///
    /// Over the shared connection when there is one, so a password session
    /// that is already connected needs no second login. `BatchMode` makes a
    /// session that would have to prompt fail instead of hanging.
    pub fn x11_probe_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Vec<String>, AppError> {
        let mut probe = background(profile);
        probe.x11_forwarding = Some(
            profile
                .x11_forwarding
                .unwrap_or(X11ForwardingMode::Untrusted),
        );
        let control = control_path
            .map(crate::control_master::control_client_args)
            .unwrap_or_default();
        let mut command = Self::build(&probe, &control)?;
        let destination = take_destination(&mut command.argv);
        command
            .argv
            .extend(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"].map(String::from));
        push_destination(&mut command.argv, destination);
        command.argv.push(format!(
            "echo \"{X11_PROBE_DISPLAY}$DISPLAY\"; \
             if command -v xauth >/dev/null 2>&1; then echo {X11_PROBE_XAUTH}yes; \
             else echo {X11_PROBE_XAUTH}no; fi"
        ));
        Ok(command.argv)
    }

    /// The argv that asks whether a master is already listening.
    ///
    /// `-O check` queries the control socket and exits immediately with a
    /// status: it never opens a connection and never blocks. That matters,
    /// because starting a master when one already exists does *not* fail
    /// harmlessly — `ssh -M` finds the socket taken, logs that it is disabling
    /// multiplexing, and then honours `-N` by sitting on a live connection
    /// forever. One of those per attempt is a leak; one per directory listing
    /// is what took the application down.
    pub fn master_check_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Option<Vec<String>>, AppError> {
        Self::master_control_argv(profile, control_path, "check")
    }

    /// The argv that tells a master to stop sharing its connection, run as
    /// the application exits.
    ///
    /// `-O stop`, not `-O exit`: the master stops listening at once and ends
    /// as soon as nothing is using it — immediately when idle, instead of
    /// lingering for `ControlPersist` — but a session still running over it
    /// (another OpenXterm window's terminal) is not cut off mid-command.
    /// With nothing listening it fails at once without connecting.
    pub fn master_stop_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Option<Vec<String>>, AppError> {
        Self::master_control_argv(profile, control_path, "stop")
    }

    /// `ssh -O exit` against a socket found on disk, with no session profile:
    /// the master a crashed or killed OpenXterm left behind
    /// ([`crate::control_master::stale_instances`]). `-F /dev/null` so no
    /// config can redirect it, `ControlMaster=no` so it can never become a
    /// master itself, and a placeholder destination, which `-O` does not
    /// connect to.
    pub fn exit_socket_argv(socket: &str) -> Vec<String> {
        ["ssh", "-F", "/dev/null", "-o", "ControlMaster=no", "-o"]
            .into_iter()
            .map(String::from)
            .chain([
                format!("ControlPath={socket}"),
                "-O".to_string(),
                "exit".to_string(),
                "--".to_string(),
                "openxterm-stale-master".to_string(),
            ])
            .collect()
    }

    /// `ssh -O <command>` against the control socket, as a client that never
    /// becomes a master.
    fn master_control_argv(
        profile: &SessionProfile,
        control_path: Option<&str>,
        command_name: &str,
    ) -> Result<Option<Vec<String>>, AppError> {
        let Some(control_path) = control_path else {
            return Ok(None);
        };
        let mut command = Self::build(
            profile,
            &crate::control_master::control_client_args(control_path),
        )?;
        let destination = take_destination(&mut command.argv);
        command.argv.push("-O".to_string());
        command.argv.push(command_name.to_string());
        push_destination(&mut command.argv, destination);
        Ok(Some(command.argv))
    }

    fn build(profile: &SessionProfile, control_master: &[String]) -> Result<Self, AppError> {
        profile.validate().map_err(|errors| {
            AppError::new(ErrorKind::Configuration, "SSH session profile is invalid")
                .with_diagnostic(format!("{errors:?}"))
        })?;

        let mut argv = vec![
            "ssh".to_string(),
            "-p".to_string(),
            profile.port.to_string(),
        ];

        // Before every other `-o`, because OpenSSH takes the first value it
        // sees for an option and a later one cannot override these.
        argv.extend_from_slice(control_master);

        if profile.auth_method == AuthMethod::IdentityFile {
            if let Some(identity_file) = &profile.identity_file {
                argv.push("-i".to_string());
                argv.push(identity_file.clone());
            }
        }

        // One prompt, because OpenSSH gives an askpass helper no way to say
        // "the user cancelled".
        //
        // readpass.c:179-182 turns a helper that fails into an empty password:
        //
        //     if ((ret = ssh_askpass(...)) == NULL)
        //         if (!(flags & RP_ALLOW_EOF))
        //             return xstrdup("");
        //
        // and userauth_passwd calls read_passphrase(prompt, 0) without
        // RP_ALLOW_EOF. So exiting non-zero and writing nothing are identical
        // from ssh's side, and both are sent to the server as an empty
        // password attempt. At the default of three prompts, cancelling once
        // reopened our window twice more and burned three attempts against the
        // server's MaxAuthTries before disconnecting.
        //
        // Capping it at one makes cancel cost a single attempt and close the
        // connection, which is what the user asked for. The cost is no
        // in-session retry after a typo; reconnecting prompts again.
        if profile.auth_method == AuthMethod::Password {
            argv.push("-o".to_string());
            argv.push("NumberOfPasswordPrompts=1".to_string());
        }

        if let Some(seconds) = profile.keepalive_seconds {
            argv.push("-o".to_string());
            argv.push(format!("ServerAliveInterval={seconds}"));
        }

        if profile.agent_forwarding {
            argv.push("-A".to_string());
        }
        if profile.compression {
            argv.push("-C".to_string());
        }

        if let Some(mode) = profile.x11_forwarding {
            argv.push(match mode {
                X11ForwardingMode::Untrusted => "-X".to_string(),
                X11ForwardingMode::Trusted => "-Y".to_string(),
            });
            argv.push("-o".to_string());
            argv.push("ForwardX11=yes".to_string());
        }

        for port_forward in &profile.port_forwards {
            argv.push(port_forward.ssh_flag().to_string());
            argv.push(port_forward.ssh_spec());
        }

        if let Some(jump_host) = &profile.jump_host {
            argv.push("-J".to_string());
            argv.push(jump_host.proxy_jump_spec());
        }

        push_destination(&mut argv, profile.destination());

        Ok(Self {
            program: "ssh".to_string(),
            argv,
        })
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn argv(&self) -> &[String] {
        &self.argv
    }

    /// The command as a copy-pasteable shell line (`ssh -p 2222 user@host`),
    /// each argument shell-quoted so paths with spaces stay intact.
    pub fn command_line(&self) -> String {
        self.argv
            .iter()
            .map(|arg| shell_quote(arg))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The directory probe, run by `sh` on the remote host. One line with no
/// single quote and no `!`, so it survives being wrapped in single quotes
/// and read by whatever login shell the account has — bash, zsh, fish and
/// csh included. POSIX `sh` and `/proc` only, so BusyBox can run it, and
/// the per-process loop uses only builtins: forking even a `cat` for each of
/// a busy host's processes made one probe take two seconds.
///
/// It walks from itself up to the `sshd` serving this connection, then for
/// every child of that `sshd` with a terminal prints `OXCWD`, the tab marker
/// from its environment (or `-`), its terminal and the directory of the
/// terminal's foreground program — the shell itself at a prompt, or a nested
/// shell or editor — falling back to the shell's own. `OXNEWEST` names the
/// terminal written to last.
///
/// On a host that mounts `/proc` with `hidepid`, the root-owned `sshd` is
/// invisible to the account: its `comm` cannot be read. The walk stops at that
/// first process it cannot see, which is the `sshd`, since everything below it
/// on the way up belongs to the account. Without that stop, following the
/// terminal never worked on shared hosts, which commonly hide other users'
/// processes.
pub const CWD_PROBE_SCRIPT: &str = concat!(
    "p=$$; while :; do read -r s 2>/dev/null < /proc/$p/stat || exit 1; s=${s##*) }; ",
    "set -- $s; p=$2; [ \"$p\" -gt 1 ] || exit 1; read -r c 2>/dev/null < /proc/$p/comm || break; ",
    "case $c in sshd*) break;; esac; done; ",
    "newest=; for d in /proc/[0-9]*; do read -r s 2>/dev/null < $d/stat || continue; ",
    "r=${s##*) }; set -- $r; [ \"$2\" = \"$p\" ] && [ \"$5\" -ne 0 ] || continue; ",
    "tty=$(readlink $d/fd/0 2>/dev/null) || continue; fg=$6; cwd=; ",
    "[ \"$fg\" -gt 0 ] 2>/dev/null && cwd=$(readlink /proc/$fg/cwd 2>/dev/null); ",
    "[ -n \"$cwd\" ] || cwd=$(readlink $d/cwd 2>/dev/null) || continue; ",
    "tab=$(tr \"\\0\" \"\\n\" < $d/environ 2>/dev/null | sed -n \"s/^LC_OPENXTERM_TAB=//p\"); ",
    "if [ -z \"$newest\" ] || [ \"$tty\" -nt \"$newest\" ]; then newest=$tty; fi; ",
    "printf \"OXCWD\\t%s\\t%s\\t%s\\n\" \"${tab:--}\" \"$tty\" \"$cwd\"; done; ",
    "printf \"OXNEWEST\\t%s\\n\" \"$newest\""
);

/// Quote `arg` for a POSIX shell: bare when it is entirely "safe" characters,
/// otherwise single-quoted with embedded single quotes escaped.
fn shell_quote(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'-' | b'.' | b'/' | b'@' | b':' | b'=' | b',')
        });
    if safe {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SshLaunchPlan {
    command: SshCommand,
}

impl SshLaunchPlan {
    pub fn new(command: SshCommand) -> Self {
        Self { command }
    }

    pub fn program(&self) -> &str {
        self.command.program()
    }

    pub fn args(&self) -> &[String] {
        &self.command.argv()[1..]
    }
}

/// `profile` as background connections use it: no port forwards, no agent,
/// no X11. Those belong to the interactive terminal. A connection that runs no
/// shell has no use for them, and asking for the forwards again collides with
/// the terminal that holds them.
/// The prefix of the line an X11 probe prints with the server's `DISPLAY`.
pub const X11_PROBE_DISPLAY: &str = "OPENXTERM-X11-DISPLAY=";
/// The prefix of the line an X11 probe prints with `yes` or `no` for `xauth`.
pub const X11_PROBE_XAUTH: &str = "OPENXTERM-X11-XAUTH=";

fn background(profile: &SessionProfile) -> SessionProfile {
    let mut bare = profile.clone();
    bare.port_forwards.clear();
    bare.agent_forwarding = false;
    bare.x11_forwarding = None;
    bare
}
