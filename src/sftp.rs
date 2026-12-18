use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::diagnostics::{AppError, ErrorKind};
use crate::file_browser::SftpListingProvider;
use crate::sessions::{AuthMethod, SessionProfile};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpConnectionPlan {
    program: String,
    argv: Vec<String>,
    /// Extra environment for the spawned `sftp`, on top of what it inherits.
    /// Carried on the plan so every spawn site gets it: a listing, a home-dir
    /// probe and a transfer are three different call paths and all three need
    /// to authenticate the same way.
    env: Vec<(String, String)>,
}

impl SftpConnectionPlan {
    /// Build the plan for `profile`, without connection multiplexing.
    ///
    /// Pure: no environment, no filesystem, so the argv tests stay hermetic.
    /// Live callers want [`Self::from_profile_multiplexed`].
    pub fn from_profile(profile: &SessionProfile) -> Result<Self, AppError> {
        Self::build(profile, &[])
    }

    /// Build the plan for `profile`, reusing (or becoming) the shared master
    /// connection for this destination.
    ///
    /// This is what makes browsing fast. Every listing is its own `sftp`
    /// process, so without a master each one pays a full handshake; with one,
    /// only the first does. The path is derived the same way
    /// [`crate::ssh::SshCommand::from_profile_multiplexed`] derives it, so a
    /// file browser opened for a host that already has a terminal reuses that
    /// terminal's connection.
    pub fn from_profile_multiplexed(
        profile: &SessionProfile,
        control_path: Option<&str>,
    ) -> Result<Self, AppError> {
        // Client args, never master args: this process's stdout is read to
        // EOF by the batch runner, and a forked persisting master would be
        // free to keep that pipe open. See control_master::control_client_args.
        let extra = control_path
            .map(crate::control_master::control_client_args)
            .unwrap_or_default();
        Self::build(profile, &extra)
    }

    fn build(profile: &SessionProfile, control_master: &[String]) -> Result<Self, AppError> {
        profile.validate().map_err(|errors| {
            AppError::new(ErrorKind::Configuration, "SFTP session profile is invalid")
                .with_diagnostic(format!("{errors:?}"))
        })?;

        let mut argv = vec![
            "sftp".to_string(),
            "-P".to_string(),
            profile.port.to_string(),
        ];

        // Ahead of every other `-o`: OpenSSH takes the first value it sees for
        // an option, and `sftp` appends its own when it parses `-b`.
        argv.extend_from_slice(control_master);

        if profile.auth_method == AuthMethod::IdentityFile {
            if let Some(identity_file) = &profile.identity_file {
                argv.push("-i".to_string());
                argv.push(identity_file.clone());
            }
        }

        // Batch mode implies `BatchMode=yes` on the ssh child, which disables
        // password and keyboard-interactive authentication outright. Asking for
        // it back has to happen before `-b` is parsed, because OpenSSH takes
        // the first value of an option and sftp appends its own at the point it
        // sees `-b`. Only emitted for password sessions, so a key-based session
        // keeps exactly the argv it had.
        if profile.auth_method == AuthMethod::Password {
            argv.push("-o".to_string());
            argv.push("BatchMode=no".to_string());
            // Same reason as the interactive path: OpenSSH turns a cancelled
            // askpass into an empty password attempt, so more than one prompt
            // means cancelling burns several attempts. See src/ssh.rs.
            argv.push("-o".to_string());
            argv.push("NumberOfPasswordPrompts=1".to_string());
        }

        // A run of its own connection (not over the shared one, whose master
        // keeps itself alive) notices a dead peer as the master does.
        let seconds = profile
            .keepalive_seconds
            .unwrap_or(crate::ssh::SshCommand::BACKGROUND_KEEPALIVE_SECONDS);
        argv.push("-o".to_string());
        argv.push(format!("ServerAliveInterval={seconds}"));

        // Compression benefits file transfer on slow links; agent
        // forwarding is a shell-session concern and is not emitted here.
        if profile.compression {
            argv.push("-C".to_string());
        }

        if let Some(jump_host) = &profile.jump_host {
            argv.push("-J".to_string());
            argv.push(jump_host.proxy_jump_spec());
        }

        crate::ssh::push_destination(&mut argv, profile.destination());

        Ok(Self {
            program: "sftp".to_string(),
            argv,
            // Agent authentication needs nothing here: SSH_AUTH_SOCK is
            // inherited, since no spawn site clears the environment.
            env: crate::credentials::askpass_env(profile),
        })
    }

    /// Extra environment for the spawned process, on top of what it inherits.
    pub fn env(&self) -> &[(String, String)] {
        &self.env
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn argv(&self) -> &[String] {
        &self.argv
    }

    pub fn args(&self) -> &[String] {
        &self.argv[1..]
    }

    pub fn batch_args(&self) -> Vec<String> {
        let mut args = self.args().to_vec();
        if args.is_empty() {
            return vec!["-b".to_string(), "-".to_string()];
        }
        let destination = crate::ssh::take_destination(&mut args);
        args.push("-b".to_string());
        args.push("-".to_string());
        crate::ssh::push_destination(&mut args, destination);
        args
    }

    pub fn list_batch(&self, path: RemotePath) -> String {
        format!("ls -la {}\n", sftp_batch_quote(path.as_str()))
    }
}

pub trait SftpBatchRunner: Send {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String>;
}

/// Outcome of a cancellable batch run: either the command finished
/// (carrying its stdout) or it was interrupted by the cancel flag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchOutcome {
    Completed(String),
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenSshSftpBatchRunner;

impl OpenSshSftpBatchRunner {
    /// Run an sftp batch, polling `cancel` so a long transfer can be
    /// interrupted: when the flag is set the child is killed and
    /// [`BatchOutcome::Cancelled`] is returned. sftp batch mode writes
    /// little to stdout (progress bars only render to a TTY), so reading
    /// the pipe after exit cannot deadlock on the small buffered output.
    pub fn run_batch_cancellable(
        &self,
        plan: &SftpConnectionPlan,
        batch: &str,
        cancel: &AtomicBool,
    ) -> io::Result<BatchOutcome> {
        self.run_batch_cancellable_with_progress(plan, batch, cancel, |_| {})
    }

    /// Like [`run_batch_cancellable`], but invokes `on_tick` with the sftp
    /// process's id on every poll iteration (~every 100 ms) while it runs.
    /// Callers use the tick to sample transfer progress (the growing
    /// destination file, or how far sftp has read the source; see
    /// [`read_position`]) without this layer needing to understand the
    /// operation.
    pub fn run_batch_cancellable_with_progress<F>(
        &self,
        plan: &SftpConnectionPlan,
        batch: &str,
        cancel: &AtomicBool,
        mut on_tick: F,
    ) -> io::Result<BatchOutcome>
    where
        F: FnMut(u32),
    {
        if cancel.load(Ordering::Acquire) {
            return Ok(BatchOutcome::Cancelled);
        }
        let mut child = Command::new(plan.program())
            .args(plan.batch_args())
            .envs(plan.env().iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(BatchOutcome::Cancelled);
        }

        // Every pipe gets its own thread, because none of these three can wait
        // on another. sftp echoes each command it reads and prints a line per
        // file, so any sizeable batch fills the stdout pipe; with nothing
        // draining it the child stops reading stdin and both sides block. That
        // used to happen inside a blocking write on this thread, before the
        // poll loop below was ever reached, so the batch hung and cancelling
        // could not break it.
        let mut stdout_reader = child
            .stdout
            .take()
            .map(|out| std::thread::spawn(move || read_bounded(out, MAX_SFTP_OUTPUT_BYTES)));
        let mut stderr_reader = child
            .stderr
            .take()
            .map(|err| std::thread::spawn(move || read_bounded(err, MAX_SFTP_OUTPUT_BYTES)));
        // Writing from a thread too, so cancelling stays responsive while a
        // large batch is still being fed in. Dropping stdin as the thread ends
        // is what closes the pipe and tells sftp the batch is complete.
        let mut stdin_writer = child.stdin.take().map(|mut stdin| {
            let bytes = batch.as_bytes().to_vec();
            std::thread::spawn(move || stdin.write_all(&bytes))
        });

        fn joined(reader: Option<std::thread::JoinHandle<(String, bool)>>) -> (String, bool) {
            reader
                .and_then(|handle| handle.join().ok())
                .unwrap_or_default()
        }

        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                // Deliberately not joining the three threads. Killing the
                // child does not always close its pipes: anything it spawned
                // inherits them, and a blocked write would then never return.
                // Cancelling has to be prompt, and none of this output is
                // wanted, so the threads are detached and end on their own
                // once the last holder of the pipe goes away.
                drop(stdin_writer.take());
                drop(stdout_reader.take());
                drop(stderr_reader.take());
                return Ok(BatchOutcome::Cancelled);
            }
            match child.try_wait()? {
                Some(status) => {
                    // Only collected if the write has already finished. Waiting
                    // on it could block for as long as anything the child
                    // spawned still holds the pipe, and a write failure is
                    // never the useful diagnosis when the exit status and
                    // stderr are right here.
                    let write_failure = stdin_writer
                        .take()
                        .filter(|handle| handle.is_finished())
                        .and_then(|handle| handle.join().ok())
                        .and_then(Result::err);
                    let (stdout, overflowed) = joined(stdout_reader.take());
                    if !status.success() {
                        let (stderr, _) = joined(stderr_reader.take());
                        return Err(io::Error::other(format!(
                            "sftp exited with {status}: {stderr}"
                        )));
                    }
                    if overflowed {
                        return Err(output_too_large());
                    }
                    // A child that exits before reading the whole batch makes
                    // the write a broken pipe. After a successful exit that is
                    // not worth reporting; any other write failure is.
                    if let Some(error) = write_failure {
                        if error.kind() != io::ErrorKind::BrokenPipe {
                            return Err(error);
                        }
                    }
                    return Ok(BatchOutcome::Completed(stdout));
                }
                None => {
                    on_tick(child.id());
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
}

/// How far process `pid` has read into its open file `path`: the offset of
/// the descriptor it holds on it, from `/proc`. For an upload this is the
/// progress, give or take sftp's read-ahead window (a few requests of 32 KiB).
/// `None` once the file is closed, or where `/proc` is not readable.
pub fn read_position(pid: u32, path: &std::path::Path) -> Option<u64> {
    let descriptors = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
    for descriptor in descriptors.flatten() {
        if std::fs::read_link(descriptor.path()).ok().as_deref() != Some(path) {
            continue;
        }
        let info = std::fs::read_to_string(format!(
            "/proc/{pid}/fdinfo/{}",
            descriptor.file_name().to_string_lossy()
        ))
        .ok()?;
        return fdinfo_position(&info);
    }
    None
}

/// The file under `root` that process `pid` has open, and how far it has
/// read into it: where a whole-folder upload is up to. `None` between files,
/// or where `/proc` is not readable.
pub fn open_file_under(pid: u32, root: &std::path::Path) -> Option<(std::path::PathBuf, u64)> {
    let descriptors = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
    for descriptor in descriptors.flatten() {
        let Ok(target) = std::fs::read_link(descriptor.path()) else {
            continue;
        };
        if !target.starts_with(root) || target == root {
            continue;
        }
        let info = std::fs::read_to_string(format!(
            "/proc/{pid}/fdinfo/{}",
            descriptor.file_name().to_string_lossy()
        ))
        .ok()?;
        return Some((target, fdinfo_position(&info)?));
    }
    None
}

/// The total size of the regular files under `root`, as `put -r` would send
/// them. Symbolic links are not followed, so a link loop cannot hang this.
pub fn tree_size(root: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(entry.path()),
                Ok(kind) if kind.is_file() => {
                    total += entry.metadata().map_or(0, |meta| meta.len());
                }
                _ => {}
            }
        }
    }
    total
}

/// The `pos:` field of a `/proc/<pid>/fdinfo/<fd>` file.
pub fn fdinfo_position(info: &str) -> Option<u64> {
    info.lines()
        .find_map(|line| line.strip_prefix("pos:"))
        .and_then(|value| value.trim().parse().ok())
}

impl SftpBatchRunner for OpenSshSftpBatchRunner {
    fn run_batch(&self, plan: &SftpConnectionPlan, batch: &str) -> io::Result<String> {
        let mut child = Command::new(plan.program())
            .args(plan.batch_args())
            .envs(plan.env().iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        // Read as it is written, each pipe on its own thread and kept to
        // a bound, so neither a huge batch nor a server streaming endless
        // output can block this or grow memory without limit.
        let stdout = child
            .stdout
            .take()
            .map(|out| std::thread::spawn(move || read_bounded(out, MAX_SFTP_OUTPUT_BYTES)));
        let stderr = child
            .stderr
            .take()
            .map(|err| std::thread::spawn(move || read_bounded(err, MAX_SFTP_OUTPUT_BYTES)));
        if let Some(mut stdin) = child.stdin.take() {
            let bytes = batch.as_bytes().to_vec();
            std::thread::spawn(move || stdin.write_all(&bytes));
        }
        let status = child.wait()?;
        let collect = |reader: Option<std::thread::JoinHandle<(String, bool)>>| {
            reader
                .and_then(|handle| handle.join().ok())
                .unwrap_or_default()
        };
        let (stdout, overflowed) = collect(stdout);
        if status.success() {
            if overflowed {
                return Err(output_too_large());
            }
            Ok(stdout)
        } else {
            let (stderr, _) = collect(stderr);
            Err(io::Error::other(format!(
                "sftp exited with {status}: {stderr}"
            )))
        }
    }
}

pub struct OpenSshSftpListingProvider<R = OpenSshSftpBatchRunner> {
    plan: SftpConnectionPlan,
    runner: R,
}

impl OpenSshSftpListingProvider<OpenSshSftpBatchRunner> {
    pub fn new(plan: SftpConnectionPlan) -> Self {
        Self::with_runner(plan, OpenSshSftpBatchRunner)
    }

    pub fn resolve_home_dir_cancellable(
        &self,
        cancel: &AtomicBool,
    ) -> io::Result<Option<RemotePath>> {
        match self
            .runner
            .run_batch_cancellable(&self.plan, "pwd\n", cancel)?
        {
            BatchOutcome::Completed(output) => parse_sftp_pwd_output(&output).map(Some),
            BatchOutcome::Cancelled => Ok(None),
        }
    }
}

impl<R> OpenSshSftpListingProvider<R>
where
    R: SftpBatchRunner,
{
    pub fn with_runner(plan: SftpConnectionPlan, runner: R) -> Self {
        Self { plan, runner }
    }

    pub fn execute_operation(&self, operation: &FileOperationPlan) -> io::Result<()> {
        let batch = operation
            .to_sftp_batch_command()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        self.runner.run_batch(&self.plan, &batch).map(|_| ())
    }

    pub fn resolve_home_dir(&self) -> io::Result<RemotePath> {
        self.runner
            .run_batch(&self.plan, "pwd\n")
            .and_then(|output| parse_sftp_pwd_output(&output))
    }
}

/// What `sftp` prints in answer to `pwd`.
const REMOTE_WORKING_DIRECTORY: &str = "Remote working directory: ";

fn parse_sftp_pwd_output(output: &str) -> io::Result<RemotePath> {
    output
        .lines()
        .find_map(|line| line.trim().strip_prefix(REMOTE_WORKING_DIRECTORY))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "sftp pwd output did not include a remote working directory",
            )
        })
        .and_then(|path| {
            RemotePath::new(path).map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "sftp pwd output included an invalid remote path",
                )
            })
        })
}

impl OpenSshSftpListingProvider<OpenSshSftpBatchRunner> {
    /// Resolve the remote home and list it in a single batch.
    ///
    /// Opening a browser used to cost two processes — `pwd`, then `ls -la` —
    /// and therefore two SSH handshakes before anything appeared. `sftp` reads
    /// a whole batch over one connection, and `ls -la` with no argument lists
    /// the working directory, which is the same directory `pwd` reports. So
    /// both answers come back from one spawn.
    ///
    /// `Ok(None)` means the caller cancelled.
    pub fn home_listing_cancellable(
        &self,
        cancel: &AtomicBool,
    ) -> io::Result<Option<(RemotePath, Vec<RemoteEntry>)>> {
        match self
            .runner
            .run_batch_cancellable(&self.plan, "pwd\nls -la\n", cancel)?
        {
            BatchOutcome::Completed(output) => {
                let home = parse_sftp_pwd_output(&output)?;
                let listing = parse_sftp_long_listing(home.clone(), listing_after_pwd(&output))
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                Ok(Some((home, listing)))
            }
            BatchOutcome::Cancelled => Ok(None),
        }
    }

    /// List one directory, honouring `cancel` so a listing the user has
    /// navigated away from stops rather than running to completion.
    ///
    /// `Ok(None)` means the caller cancelled.
    pub fn list_dir_cancellable(
        &self,
        path: &RemotePath,
        cancel: &AtomicBool,
    ) -> io::Result<Option<Vec<RemoteEntry>>> {
        match self.runner.run_batch_cancellable(
            &self.plan,
            &self.plan.list_batch(path.clone()),
            cancel,
        )? {
            BatchOutcome::Completed(listing) => parse_sftp_long_listing(path.clone(), &listing)
                .map(Some)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
            BatchOutcome::Cancelled => Ok(None),
        }
    }
}

/// The part of a combined `pwd` + `ls -la` batch that is the listing.
///
/// Everything up to and including the working-directory line belongs to `pwd`.
/// The listing parser skips, and logs, any line it cannot read as an entry, so
/// that line is removed here rather than left to be logged as noise.
fn listing_after_pwd(output: &str) -> &str {
    match output.find(REMOTE_WORKING_DIRECTORY) {
        Some(start) => match output[start..].find('\n') {
            Some(end) => &output[start + end + 1..],
            None => "",
        },
        None => output,
    }
}

impl<R> SftpListingProvider for OpenSshSftpListingProvider<R>
where
    R: SftpBatchRunner,
{
    fn list_dir(&self, path: &RemotePath) -> io::Result<Vec<RemoteEntry>> {
        self.runner
            .run_batch(&self.plan, &self.plan.list_batch(path.clone()))
            .and_then(|listing| {
                parse_sftp_long_listing(path.clone(), &listing)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
            })
    }
}

pub fn parse_sftp_long_listing(
    directory: RemotePath,
    listing: &str,
) -> Result<Vec<RemoteEntry>, String> {
    parse_sftp_long_listing_in(
        directory,
        listing,
        SystemTime::now(),
        &local_wall_clock_to_utc,
    )
}

/// [`parse_sftp_long_listing`] with the clock supplied and the listing's
/// times read as UTC.
///
/// `now` is needed only to date the recent form of an `ls -la` timestamp,
/// which carries no year. Injecting it is what makes that inference testable
/// rather than something that only misbehaves in December.
pub fn parse_sftp_long_listing_at(
    directory: RemotePath,
    listing: &str,
    now: SystemTime,
) -> Result<Vec<RemoteEntry>, String> {
    parse_sftp_long_listing_in(directory, listing, now, &|wall_clock| wall_clock)
}

/// [`parse_sftp_long_listing`] with the clock and the time zone supplied.
///
/// `to_utc` maps a wall-clock time, counted in seconds as if it were UTC, to
/// the real instant. The zone is the *client's*: OpenSSH's `sftp` formats
/// `ls -l` times on this machine with `localtime()`, so a file saved a moment
/// ago reads as a moment ago here, whatever zone the server keeps. Reading
/// them as UTC put every recent file hours in the past (five, in US Central).
pub fn parse_sftp_long_listing_in(
    directory: RemotePath,
    listing: &str,
    now: SystemTime,
    to_utc: &dyn Fn(i64) -> i64,
) -> Result<Vec<RemoteEntry>, String> {
    let mut entries = Vec::new();
    // Lines that are not entries. One of them used to fail the whole listing,
    // hiding every readable entry behind one line nobody could act on.
    let mut skipped: Vec<&str> = Vec::new();

    for line in listing.lines().filter(|line| !line.trim().is_empty()) {
        let trimmed = line.trim_start().trim_end_matches('\r');
        if trimmed.starts_with("sftp>") || trimmed.starts_with("total ") {
            continue;
        }

        // The name is everything after the eighth column, taken by position:
        // re-joining whitespace-split fields turned `two  spaces.txt` into
        // `two spaces.txt`, a file that does not exist.
        let Some((parts, name_and_target)) = listing_columns(trimmed) else {
            skipped.push(line);
            continue;
        };
        let mode = parts[0];
        let Ok(size) = parts[4].parse::<u64>() else {
            skipped.push(line);
            continue;
        };
        let Ok(permissions) = symbolic_mode_to_octal(mode) else {
            skipped.push(line);
            continue;
        };
        let (name, symlink_target) = name_and_target
            .split_once(" -> ")
            .map_or((name_and_target, None), |(name, target)| {
                (name, Some(target))
            });

        // **`ls -la <path>` qualifies every name it prints.** Given an
        // argument, OpenSSH's sftp writes `/root/.aws`; given none it writes
        // `.aws`. `SftpConnectionPlan::list_batch` always passes a path, so the
        // qualified form is what production parses and the plain form is what
        // every test fed - which is how both of the following survived. A
        // filename cannot contain `/` on POSIX, so the last component is the
        // name whichever form arrived.
        //
        // The path itself, though, means it is not a folder: listing a file,
        // or a link to one, prints that one line under its own name, where a
        // folder prints its children under `path/`. Opening a link is how
        // that happens, and the browser must not show the file as the
        // contents of a folder named after it.
        if name == directory.as_str() {
            return Err("not a folder".to_string());
        }
        let name = name.rsplit('/').next().unwrap_or(name);

        // `ls -la` includes the directory itself and its parent; joining
        // them onto the directory would create bogus self/parent entries.
        // Against the qualified form this comparison never matched, so every
        // remote directory listed two extra rows named after its own parent -
        // one of which re-entered the directory and the other acted as a stray
        // Up.
        if name == "." || name == ".." {
            continue;
        }

        let kind = match mode.chars().next() {
            Some('d') => RemoteEntryKind::Directory,
            Some('l') => RemoteEntryKind::Symlink,
            Some('-') => RemoteEntryKind::File,
            _ => RemoteEntryKind::File,
        };

        // A name that cannot be a safe path (one holding a control
        // character, which could end a line of an sftp batch or drive the
        // terminal) is left out. Failing the whole listing for it let one
        // hostile file hide every other file in the folder.
        let Ok(path) = remote_child(&directory, name) else {
            continue;
        };
        let mut entry = RemoteEntry::new(path, kind)
            .with_size(size)
            .with_permissions(permissions);

        // Columns 5..8 are the mtime. A line whose date cannot be read still
        // lists — the name, size and mode are the load-bearing parts, and an
        // unfamiliar locale should not blank a whole directory.
        if let Some(modified) = parse_listing_timestamp(parts[5], parts[6], parts[7], now, to_utc) {
            entry = entry.with_modified(modified);
        }

        // Likewise a link whose target cannot be a safe path still lists,
        // without the target.
        if let Some(target) =
            symlink_target.and_then(|target| remote_symlink_target(&directory, target).ok())
        {
            entry = entry.with_symlink_target(target);
        }

        entries.push(entry);
    }

    if !skipped.is_empty() {
        // Output with nothing readable in it is not a listing: an empty
        // folder still prints `.` and `..`, which are read and dropped above.
        if entries.is_empty() && skipped.len() == listing_line_count(listing) {
            return Err(format!("invalid sftp listing line: {}", skipped[0]));
        }
        let count = skipped.len().to_string();
        crate::logging::record(
            crate::logging::Level::Warn,
            None,
            "sftp listing lines skipped",
            &[
                ("directory", directory.as_str()),
                ("count", &count),
                ("first", skipped[0]),
            ],
        );
    }

    Ok(entries)
}

/// The eight leading columns of an `ls -la` line, and the rest of the line
/// after them, verbatim. `None` when the line has fewer than nine columns.
fn listing_columns(line: &str) -> Option<([&str; 8], &str)> {
    let mut columns = [""; 8];
    let mut rest = line;
    for column in &mut columns {
        rest = rest.trim_start_matches([' ', '\t']);
        let end = rest.find([' ', '\t'])?;
        *column = &rest[..end];
        rest = &rest[end..];
    }
    // Exactly the one separator column `ls` pads with is dropped: any further
    // leading space belongs to the name.
    let name = rest.strip_prefix([' ', '\t'])?;
    (!name.is_empty()).then_some((columns, name))
}

/// Lines of `listing` the parser looks at: not blank, not a prompt echo, not
/// the `total` line.
fn listing_line_count(listing: &str) -> usize {
    listing
        .lines()
        .map(str::trim_start)
        .filter(|line| !line.trim().is_empty())
        .filter(|line| !line.starts_with("sftp>") && !line.starts_with("total "))
        .count()
}

/// Read the three date columns of an `ls -la` line into an instant.
///
/// OpenSSH's `sftp` prints one of two forms, and which one depends on age:
/// `Sep  1 09:14` for something within roughly the last six months, and
/// `Sep  1  2024` for anything older. The recent form carries no year, so the
/// year is inferred: this one, unless that would place the file in the future,
/// in which case it was last December.
///
/// The listing's clock is this machine's: `sftp` formats it here with
/// `localtime()`. `to_utc` turns that wall-clock time into an instant (see
/// [`parse_sftp_long_listing_in`]). `None` when the month name is not one of
/// the twelve English abbreviations `sftp` emits, or when a field will not
/// parse — the row still lists, just without a date.
fn parse_listing_timestamp(
    month: &str,
    day: &str,
    time_or_year: &str,
    now: SystemTime,
    to_utc: &dyn Fn(i64) -> i64,
) -> Option<SystemTime> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let lowered = month.to_ascii_lowercase();
    let month = MONTHS.iter().position(|name| *name == lowered)? as u32 + 1;
    let day: u32 = day.parse().ok()?;
    if !(1..=31).contains(&day) {
        return None;
    }

    let (year, hour, minute) = match time_or_year.split_once(':') {
        // The recent form. Infer the year from `now`, stepping back one when
        // this year would put the file in the future — which is what a
        // December listing read in January looks like.
        Some((hour, minute)) => {
            let hour: u32 = hour.parse().ok()?;
            let minute: u32 = minute.parse().ok()?;
            if hour > 23 || minute > 59 {
                return None;
            }
            let (this_year, _, _) = civil_from_secs(unix_secs(now)?);
            let candidate = to_utc(seconds_from_civil(this_year, month, day, hour, minute));
            let year = if candidate > unix_secs(now)? + ONE_DAY_SECS {
                this_year - 1
            } else {
                this_year
            };
            (year, hour, minute)
        }
        // The old form: an explicit year, and midnight for want of anything
        // better — `ls` did not print a time, so none is claimed.
        None => (time_or_year.parse::<i64>().ok()?, 0, 0),
    };
    if !(1970..=9999).contains(&year) {
        return None;
    }
    let secs = to_utc(seconds_from_civil(year, month, day, hour, minute));
    u64::try_from(secs)
        .ok()
        .map(|secs| UNIX_EPOCH + Duration::from_secs(secs))
}

const ONE_DAY_SECS: i64 = 24 * 60 * 60;

/// This machine's wall-clock time (seconds counted as if it were UTC) as a
/// real instant, through the system's zone rules, daylight saving included:
/// `mktime` with `tm_isdst = -1` decides which offset applied on that date.
/// Falls back to treating it as UTC if the zone cannot be read.
pub fn local_wall_clock_to_utc(wall_clock: i64) -> i64 {
    // `time_t` is 64-bit on the one target OpenXterm ships (deny.toml).
    let as_time: libc::time_t = wall_clock;
    // SAFETY: `tm` is plain data that `gmtime_r` fills in from a valid
    // `time_t` and `mktime` reads and normalizes in place; both pointers are
    // valid for the calls and neither function keeps them.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::gmtime_r(&as_time, &mut tm) }.is_null() {
        return wall_clock;
    }
    tm.tm_isdst = -1;
    match unsafe { libc::mktime(&mut tm) } {
        -1 => wall_clock,
        instant => instant,
    }
}

fn unix_secs(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
}

/// Days since 1970-01-01 for a proleptic-Gregorian date, after Howard
/// Hinnant's `days_from_civil`. Written out rather than pulled in: a date
/// library for one listing column is not a dependency worth carrying.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn seconds_from_civil(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    days_from_civil(year, month, day) * ONE_DAY_SECS
        + i64::from(hour) * 3600
        + i64::from(minute) * 60
}

/// The inverse of [`days_from_civil`], far enough to recover the year.
fn civil_from_secs(secs: i64) -> (i64, u32, u32) {
    let days = secs.div_euclid(ONE_DAY_SECS) + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = (shifted_month + if shifted_month < 10 { 3 } else { -9 }) as u32;
    (year + i64::from(month <= 2), month, day)
}

/// Build a child path from a directory and a *bare* entry name.
///
/// The name must already be reduced to its last component. Handed a qualified
/// one this concatenates blindly - `/root` plus `/root/.aws` normalized to
/// `/root/root/.aws` - which is what every entry of every remote listing
/// carried until the parser started taking the basename. Nothing user-facing
/// read those paths (the shell recomputes each one as
/// `browser.path().join(&entry.name)` from the display name), so it was a trap
/// for the next consumer rather than a live defect; it is still not a shape to
/// leave in place.
fn remote_child(directory: &RemotePath, name: &str) -> Result<RemotePath, String> {
    let separator = if directory.as_str() == "/" { "" } else { "/" };
    RemotePath::new(format!("{}{separator}{name}", directory.as_str()))
        .map_err(|_| format!("invalid remote path: {name}"))
}

fn remote_symlink_target(directory: &RemotePath, target: &str) -> Result<RemotePath, String> {
    if target.starts_with('/') {
        RemotePath::new(target).map_err(|_| format!("invalid symlink target: {target}"))
    } else {
        remote_child(directory, target)
    }
}

fn symbolic_mode_to_octal(mode: &str) -> Result<u32, String> {
    if mode.len() < 10 {
        return Err(format!("invalid permissions: {mode}"));
    }

    mode.chars()
        .skip(1)
        .take(9)
        .collect::<Vec<char>>()
        .chunks(3)
        .try_fold(0, |acc, chunk| {
            let mut value = 0;
            if matches!(chunk.first(), Some('r')) {
                value += 4;
            }
            if matches!(chunk.get(1), Some('w')) {
                value += 2;
            }
            if matches!(chunk.get(2), Some('x' | 's' | 't')) {
                value += 1;
            }
            Ok(acc * 8 + value)
        })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemotePath(String);

impl RemotePath {
    pub fn new(path: impl AsRef<str>) -> Result<Self, RemotePathError> {
        let path = path.as_ref();
        if path.is_empty() {
            return Err(RemotePathError::Empty);
        }
        if path.chars().any(char::is_control) {
            return Err(RemotePathError::UnsafeCharacter);
        }

        let mut segments = Vec::new();

        for segment in path.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop();
                }
                segment => segments.push(segment),
            }
        }

        Ok(Self(format!("/{}", segments.join("/"))))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemotePathError {
    Empty,
    UnsafeCharacter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteEntry {
    pub path: RemotePath,
    pub kind: RemoteEntryKind,
    size: u64,
    permissions: Option<u32>,
    symlink_target: Option<RemotePath>,
    /// When the remote file was last modified, as far as `ls -la` says.
    ///
    /// Approximate by construction, and deliberately so rather than absent:
    /// the listing gives a wall-clock date in the *server's* timezone and
    /// names no offset, so this is read as UTC. A column that is right about
    /// the day and can be hours out is worth more than the em dash that stood
    /// there before. Absent when the date could not be read at all.
    modified: Option<SystemTime>,
}

impl RemoteEntry {
    pub fn new(path: RemotePath, kind: RemoteEntryKind) -> Self {
        Self {
            path,
            kind,
            size: 0,
            permissions: None,
            symlink_target: None,
            modified: None,
        }
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = size;
        self
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn with_permissions(mut self, permissions: u32) -> Self {
        self.permissions = Some(permissions);
        self
    }

    pub fn with_symlink_target(mut self, target: RemotePath) -> Self {
        self.symlink_target = Some(target);
        self
    }

    pub fn with_modified(mut self, modified: SystemTime) -> Self {
        self.modified = Some(modified);
        self
    }

    pub fn modified(&self) -> Option<SystemTime> {
        self.modified
    }

    pub fn permissions_octal(&self) -> Option<String> {
        self.permissions
            .map(|permissions| format!("{permissions:o}"))
    }

    pub fn symlink_target(&self) -> Option<&RemotePath> {
        self.symlink_target.as_ref()
    }

    pub fn display_name(&self) -> String {
        self.path
            .file_name()
            .chars()
            .map(|ch| if ch.is_control() { '�' } else { ch })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteEntryKind {
    File,
    Directory,
    Symlink,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FileOperationPlan {
    Upload {
        local_path: String,
        remote_path: RemotePath,
        conflict_policy: ConflictPolicy,
        recursive: bool,
    },
    Download {
        remote_path: RemotePath,
        local_path: String,
        conflict_policy: ConflictPolicy,
        recursive: bool,
    },
    Delete {
        remote_path: RemotePath,
        /// Whether the target is a directory. sftp has separate `rm` and
        /// `rmdir` commands and neither substitutes for the other, so this has
        /// to be decided when the plan is built - a batch script cannot look at
        /// the remote end to find out which it needs.
        directory: bool,
    },
    /// Remove a directory and everything under it.
    ///
    /// sftp has no recursive remove, so the tree is enumerated up front (see
    /// [`walk_remote_tree`]) and torn down leaf-first: every file, then every
    /// directory deepest-first. Unlike every other plan this one cannot be built
    /// without asking the remote host what is there.
    DeleteTree {
        /// The directory the user asked to remove. Always the last entry of
        /// `directories`; kept separately so the plan can describe itself.
        root: RemotePath,
        /// Everything to `rm`. Symlinks are here rather than in `directories`:
        /// the link is removed, never followed.
        files: Vec<RemotePath>,
        /// Everything to `rmdir`, children before parents, `root` last.
        directories: Vec<RemotePath>,
    },
    Rename {
        from: RemotePath,
        to: RemotePath,
        conflict_policy: ConflictPolicy,
    },
    Mkdir {
        remote_path: RemotePath,
    },
    /// Copy one file on the server, `from` to `to`, with sftp's `cp` (the
    /// `copy-data` extension): the bytes never leave the host. A link is
    /// followed, so the copy is of what it points to.
    Copy {
        from: RemotePath,
        to: RemotePath,
    },
    /// Copy a folder and everything under it, on the server.
    ///
    /// Like [`Self::DeleteTree`], planned from a walk of the tree
    /// ([`copy_tree_plan`]): sftp copies files only, so the folders are made
    /// first, parents before children, and then each file is copied into
    /// place. A link inside the tree is copied as the file it points to; a
    /// link to a folder fails the copy rather than being walked.
    CopyTree {
        from: RemotePath,
        to: RemotePath,
        /// Every folder to make, `to` first, parents before children.
        directories: Vec<RemotePath>,
        /// Every file to copy, source then destination.
        files: Vec<(RemotePath, RemotePath)>,
    },
}

/// Turn a walk of `from` into a plan that copies it to `to`.
///
/// Refuses to copy a folder into itself, which would walk its own copy.
pub fn copy_tree_plan(
    from: RemotePath,
    to: RemotePath,
    tree: RemoteTree,
) -> Result<FileOperationPlan, String> {
    let inside = |path: &str, folder: &str| {
        path == folder
            || path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/') || folder == "/")
    };
    if inside(to.as_str(), from.as_str()) {
        return Err(format!("cannot copy {} into itself", from.as_str()));
    }
    let rebase = |path: &RemotePath| -> Result<RemotePath, String> {
        let rest = path
            .as_str()
            .strip_prefix(from.as_str())
            .ok_or_else(|| format!("{} is not inside {}", path.as_str(), from.as_str()))?;
        RemotePath::new(format!("{}{rest}", to.as_str()))
            .map_err(|_| format!("invalid copy destination for {}", path.as_str()))
    };
    // The walk lists folders children-first, for removal; making them needs
    // the opposite order.
    let directories = tree
        .directories
        .iter()
        .rev()
        .map(rebase)
        .collect::<Result<Vec<_>, _>>()?;
    let files = tree
        .files
        .iter()
        .map(|file| rebase(file).map(|destination| (file.clone(), destination)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(FileOperationPlan::CopyTree {
        from,
        to,
        directories,
        files,
    })
}

/// The most entries a recursive delete will enumerate before refusing.
///
/// A cap rather than a truncation: half-deleting a tree leaves a mess *and*
/// fails at the final `rmdir`, so refusing and saying so is the only outcome
/// that leaves the remote host in a state the user can reason about.
pub const MAX_DELETE_TREE_ENTRIES: usize = 5_000;

/// How deep a recursive delete will descend before refusing. Guards against a
/// pathological tree; symlinks are never followed, so this is not a loop guard.
pub const MAX_DELETE_TREE_DEPTH: usize = 64;

/// Everything under a directory, ready to be removed leaf-first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RemoteTree {
    /// Files and symlinks, in listing order.
    pub files: Vec<RemotePath>,
    /// Directories, children before parents, the walked root last.
    pub directories: Vec<RemotePath>,
}

impl RemoteTree {
    /// How many entries would be removed, the root directory included.
    pub fn len(&self) -> usize {
        self.files.len() + self.directories.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Enumerate everything under `root`, deepest-first, for a recursive delete.
///
/// `list` is the directory listing (a network round trip per directory, in the
/// real implementation) and `cancelled` is polled between them so a long walk
/// can be interrupted; `Ok(None)` means it was.
///
/// **Symlinks are never followed.** A link is recorded as a file, so it is
/// unlinked rather than descended into - without that, a link to `/` inside the
/// tree would enumerate the entire remote filesystem and the "delete this
/// folder" the user asked for would become something else entirely.
pub fn walk_remote_tree<L>(
    root: &RemotePath,
    mut list: L,
    cancelled: &dyn Fn() -> bool,
) -> Result<Option<RemoteTree>, String>
where
    L: FnMut(&RemotePath) -> io::Result<Vec<RemoteEntry>>,
{
    fn descend<L>(
        directory: &RemotePath,
        depth: usize,
        list: &mut L,
        cancelled: &dyn Fn() -> bool,
        tree: &mut RemoteTree,
    ) -> Result<Option<()>, String>
    where
        L: FnMut(&RemotePath) -> io::Result<Vec<RemoteEntry>>,
    {
        if cancelled() {
            return Ok(None);
        }
        if depth > MAX_DELETE_TREE_DEPTH {
            return Err(format!(
                "{} is nested deeper than {MAX_DELETE_TREE_DEPTH} levels; \
                 delete it in pieces",
                directory.as_str()
            ));
        }
        let entries = list(directory)
            .map_err(|error| format!("could not list {}: {error}", directory.as_str()))?;
        for entry in entries {
            if tree.len() >= MAX_DELETE_TREE_ENTRIES {
                return Err(format!(
                    "{} holds more than {MAX_DELETE_TREE_ENTRIES} entries; \
                     delete it in pieces",
                    directory.as_str()
                ));
            }
            match entry.kind {
                // A symlink is unlinked, never walked. See the note above.
                RemoteEntryKind::File | RemoteEntryKind::Symlink => tree.files.push(entry.path),
                RemoteEntryKind::Directory => {
                    if descend(&entry.path, depth + 1, list, cancelled, tree)?.is_none() {
                        return Ok(None);
                    }
                }
            }
        }
        // After its children, so the batch can remove them in order.
        tree.directories.push(directory.clone());
        Ok(Some(()))
    }

    let mut tree = RemoteTree::default();
    match descend(root, 0, &mut list, cancelled, &mut tree)? {
        Some(()) => Ok(Some(tree)),
        None => Ok(None),
    }
}

impl FileOperationPlan {
    /// A short human-readable description of the operation for the
    /// transfer panel, e.g. `Upload /tmp/a.txt -> /srv/a.txt`.
    pub fn describe(&self) -> String {
        match self {
            Self::Upload {
                local_path,
                remote_path,
                ..
            } => format!("Upload {local_path} \u{2192} {}", remote_path.as_str()),
            Self::Download {
                remote_path,
                local_path,
                ..
            } => format!("Download {} \u{2192} {local_path}", remote_path.as_str()),
            Self::Delete {
                remote_path,
                directory,
            } => format!(
                "Delete {}{}",
                remote_path.as_str(),
                if *directory { " (directory)" } else { "" }
            ),
            Self::DeleteTree { root, .. } => {
                format!("Delete {} and its contents ({} entries)", root.as_str(), {
                    // Counted rather than described loosely: this line is what
                    // the transfer panel shows for an irreversible operation.
                    self.delete_tree_len()
                })
            }
            Self::Rename { from, to, .. } => {
                format!("Rename {} \u{2192} {}", from.as_str(), to.as_str())
            }
            Self::Mkdir { remote_path } => format!("Mkdir {}", remote_path.as_str()),
            Self::Copy { from, to } => {
                format!("Copy {} \u{2192} {}", from.as_str(), to.as_str())
            }
            Self::CopyTree {
                from,
                to,
                directories,
                files,
            } => format!(
                "Copy {} \u{2192} {} ({} entries)",
                from.as_str(),
                to.as_str(),
                directories.len() + files.len()
            ),
        }
    }

    pub fn upload(
        local_path: impl Into<String>,
        remote_path: RemotePath,
        conflict_policy: ConflictPolicy,
    ) -> Self {
        Self::Upload {
            local_path: local_path.into(),
            remote_path,
            conflict_policy,
            recursive: false,
        }
    }

    /// Mark an upload or download as recursive (directory transfer).
    pub fn with_recursive(mut self) -> Self {
        if let Self::Upload { recursive, .. } | Self::Download { recursive, .. } = &mut self {
            *recursive = true;
        }
        self
    }

    pub fn delete(remote_path: RemotePath) -> Self {
        Self::Delete {
            remote_path,
            directory: false,
        }
    }

    /// Delete a directory rather than a file, which sftp spells `rmdir`.
    ///
    /// Only an *empty* directory: sftp's `rmdir` has no recursive form, so a
    /// non-empty one fails at the remote end rather than being emptied out.
    pub fn delete_directory(remote_path: RemotePath) -> Self {
        Self::Delete {
            remote_path,
            directory: true,
        }
    }

    pub fn download(
        remote_path: RemotePath,
        local_path: impl Into<String>,
        conflict_policy: ConflictPolicy,
    ) -> Self {
        Self::Download {
            remote_path,
            local_path: local_path.into(),
            conflict_policy,
            recursive: false,
        }
    }

    pub fn rename(from: RemotePath, to: RemotePath, conflict_policy: ConflictPolicy) -> Self {
        Self::Rename {
            from,
            to,
            conflict_policy,
        }
    }

    pub fn mkdir(remote_path: RemotePath) -> Self {
        Self::Mkdir { remote_path }
    }

    pub fn copy(from: RemotePath, to: RemotePath) -> Self {
        Self::Copy { from, to }
    }

    /// How many remote entries a [`Self::DeleteTree`] removes, or zero.
    pub fn delete_tree_len(&self) -> usize {
        match self {
            Self::DeleteTree {
                files, directories, ..
            } => files.len() + directories.len(),
            _ => 0,
        }
    }

    pub fn requires_confirmation(&self) -> bool {
        matches!(self, Self::Delete { .. } | Self::DeleteTree { .. })
    }

    pub fn can_start_without_prompt(&self) -> bool {
        !self.requires_confirmation()
    }

    pub fn conflict_policy(&self) -> Option<ConflictPolicy> {
        match self {
            Self::Upload {
                conflict_policy, ..
            }
            | Self::Download {
                conflict_policy, ..
            }
            | Self::Rename {
                conflict_policy, ..
            } => Some(*conflict_policy),
            Self::Delete { .. }
            | Self::DeleteTree { .. }
            | Self::Mkdir { .. }
            | Self::Copy { .. }
            | Self::CopyTree { .. } => None,
        }
    }

    pub fn to_sftp_batch_command(&self) -> Result<String, String> {
        match self {
            Self::Upload {
                local_path,
                remote_path,
                conflict_policy,
                recursive,
            } => {
                let flags = match (conflict_policy, recursive) {
                    (ConflictPolicy::FailIfExists, _) => {
                        return Err(
                            "sftp batch mode cannot safely enforce fail-if-exists uploads"
                                .to_string(),
                        )
                    }
                    (ConflictPolicy::Resume, true) => " -a -r",
                    (ConflictPolicy::Resume, false) => " -a",
                    (ConflictPolicy::Overwrite, true) => " -r",
                    (ConflictPolicy::Overwrite, false) => "",
                };
                Ok(format!(
                    "put{flags} {} {}\n",
                    sftp_batch_quote(safe_sftp_batch_value(local_path)?),
                    sftp_batch_quote(remote_path.as_str())
                ))
            }
            Self::Download {
                remote_path,
                local_path,
                conflict_policy,
                recursive,
            } => {
                let flags = match (conflict_policy, recursive) {
                    (ConflictPolicy::FailIfExists, _) => {
                        return Err(
                            "sftp batch mode cannot safely enforce fail-if-exists downloads"
                                .to_string(),
                        )
                    }
                    (ConflictPolicy::Resume, true) => " -a -r",
                    (ConflictPolicy::Resume, false) => " -a",
                    (ConflictPolicy::Overwrite, true) => " -r",
                    (ConflictPolicy::Overwrite, false) => "",
                };
                Ok(format!(
                    "get{flags} {} {}\n",
                    sftp_batch_quote(remote_path.as_str()),
                    sftp_batch_quote(safe_sftp_batch_value(local_path)?)
                ))
            }
            Self::Delete {
                remote_path,
                directory,
            } => Ok(format!(
                "{} {}\n",
                if *directory { "rmdir" } else { "rm" },
                sftp_batch_quote(remote_path.as_str())
            )),
            // The one plan that is a script rather than a command. sftp has no
            // recursive remove, so the tree comes down a line at a time: every
            // file, then every directory deepest-first, with the root last.
            Self::DeleteTree {
                root,
                files,
                directories,
            } => {
                if directories.last() != Some(root) {
                    return Err(
                        "a delete-tree plan must end at the directory it was asked to remove"
                            .to_string(),
                    );
                }
                let mut batch = String::new();
                for file in files {
                    batch.push_str(&format!("rm {}\n", sftp_batch_quote(file.as_str())));
                }
                for directory in directories {
                    batch.push_str(&format!("rmdir {}\n", sftp_batch_quote(directory.as_str())));
                }
                Ok(batch)
            }
            Self::Rename {
                from,
                to,
                conflict_policy,
            } => match conflict_policy {
                // `-l` forces the legacy SSH2_FXP_RENAME, which fails when the
                // destination exists. That is the fail-if-exists contract,
                // enforced by the server rather than by a local check we would
                // race.
                //
                // Verified against OpenSSH's own source rather than assumed,
                // because this was wrong in the other direction first and
                // silently overwrote remote files: `parse_rename_flags`
                // (sftp.c) accepts only `-l`, and `sftp_rename`
                // (sftp-client.c) computes
                // `use_ext = POSIX_RENAME && !force_legacy`.
                ConflictPolicy::FailIfExists => Ok(format!(
                    "rename -l {} {}\n",
                    sftp_batch_quote(from.as_str()),
                    sftp_batch_quote(to.as_str())
                )),
                // Plain `rename` uses the posix-rename@openssh.com extension
                // where the server offers it, which replaces the destination.
                ConflictPolicy::Overwrite => Ok(format!(
                    "rename {} {}\n",
                    sftp_batch_quote(from.as_str()),
                    sftp_batch_quote(to.as_str())
                )),
                // Resume describes a partly transferred file. A rename moves a
                // directory entry, so there is nothing to resume.
                ConflictPolicy::Resume => {
                    Err("a rename cannot resume; choose overwrite or fail-if-exists".to_string())
                }
            },
            Self::Mkdir { remote_path } => Ok(format!(
                "mkdir {}\n",
                sftp_batch_quote(remote_path.as_str())
            )),
            Self::Copy { from, to } => Ok(format!(
                "cp {} {}\n",
                sftp_batch_quote(from.as_str()),
                sftp_batch_quote(to.as_str())
            )),
            // A script, like DeleteTree. `mkdir` of a folder that exists
            // fails, and so does the batch: a copy never merges into, or
            // overwrites, something already there.
            Self::CopyTree {
                to,
                directories,
                files,
                ..
            } => {
                if directories.first() != Some(to) {
                    return Err(
                        "a copy-tree plan must start by making the folder it copies to".to_string(),
                    );
                }
                let mut batch = String::new();
                for directory in directories {
                    batch.push_str(&format!("mkdir {}\n", sftp_batch_quote(directory.as_str())));
                }
                for (from, to) in files {
                    batch.push_str(&format!(
                        "cp {} {}\n",
                        sftp_batch_quote(from.as_str()),
                        sftp_batch_quote(to.as_str())
                    ));
                }
                Ok(batch)
            }
        }
    }
}

/// The most of one `sftp` run's output kept, per stream. Far above any
/// listing a person would browse (a 100,000-entry `ls -la` is about 10 MiB);
/// what is past it is read and dropped, so the process never blocks on a full
/// pipe, and the run fails rather than handing back a truncated listing.
pub const MAX_SFTP_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

/// Read `reader` to its end, keeping at most `cap` bytes of it as text
/// (invalid UTF-8 replaced, as a file name can be any bytes). Everything
/// past the cap is still read, and dropped. Returns the text and whether
/// anything was dropped.
pub fn read_bounded<R: Read>(mut reader: R, cap: usize) -> (String, bool) {
    let mut kept = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    let mut dropped = false;
    loop {
        match reader.read(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let room = cap.saturating_sub(kept.len());
                kept.extend_from_slice(&chunk[..read.min(room)]);
                dropped |= read > room;
            }
        }
    }
    (String::from_utf8_lossy(&kept).into_owned(), dropped)
}

fn output_too_large() -> io::Error {
    io::Error::other(format!(
        "sftp printed more than {} MiB; refusing the result rather than using part of it",
        MAX_SFTP_OUTPUT_BYTES / (1024 * 1024)
    ))
}

fn safe_sftp_batch_value(value: &str) -> Result<&str, String> {
    if value.chars().any(char::is_control) {
        Err("sftp batch paths cannot contain control characters".to_string())
    } else {
        Ok(value)
    }
}

fn sftp_batch_quote(value: &str) -> String {
    if value.chars().all(|ch| {
        ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '@' | ':' | '+')
    }) {
        value.to_string()
    } else {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictPolicy {
    FailIfExists,
    Overwrite,
    Resume,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SftpError {
    kind: SftpErrorKind,
    path: RemotePath,
}

impl SftpError {
    pub fn permission_denied(path: RemotePath) -> Self {
        Self {
            kind: SftpErrorKind::PermissionDenied,
            path,
        }
    }

    pub fn user_message(&self) -> String {
        match self.kind {
            SftpErrorKind::PermissionDenied => format!("Permission denied: {}", self.path.as_str()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SftpErrorKind {
    PermissionDenied,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_home_lookup_observes_cancellation_while_its_process_is_running() {
        let plan = SftpConnectionPlan {
            program: "/bin/sh".to_string(),
            argv: vec![
                "sh".to_string(),
                "-c".to_string(),
                "sleep 30".to_string(),
                "ignored".to_string(),
            ],
            env: Vec::new(),
        };
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let signal = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            signal.store(true, Ordering::Release);
        });

        assert_eq!(
            OpenSshSftpListingProvider::new(plan)
                .resolve_home_dir_cancellable(&cancel)
                .unwrap(),
            None
        );
        canceller.join().unwrap();
    }

    /// A stand-in shaped like sftp under load: it floods stdout and never
    /// drains stdin. `script` is the sh body; the trailing "ignored" absorbs
    /// the destination slot `batch_args` appends.
    fn flooding_plan(script: &str) -> SftpConnectionPlan {
        SftpConnectionPlan {
            program: "/bin/sh".to_string(),
            argv: vec![
                "sh".to_string(),
                "-c".to_string(),
                script.to_string(),
                "ignored".to_string(),
            ],
            env: Vec::new(),
        }
    }

    /// ~237 KiB, comfortably past the 64 KiB stdin pipe buffer, so the write
    /// cannot simply be absorbed before the child is scheduled.
    fn oversized_batch() -> String {
        "get /remote/file /local/file\n".repeat(8192)
    }

    #[test]
    fn a_batch_completes_while_the_child_floods_stdout() {
        // 2048 lines of 129 bytes is ~264 KiB: four pipe buffers of output
        // produced while the parent is still feeding stdin.
        let plan =
            flooding_plan("i=0; while [ $i -lt 2048 ]; do printf '%0128d\\n' $i; i=$((i+1)); done");
        let batch = oversized_batch();

        // Run off-thread so a regression fails on the timeout instead of
        // hanging the suite forever, which is what the old code did here.
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let cancel = AtomicBool::new(false);
            let _ = done.send(OpenSshSftpBatchRunner.run_batch_cancellable_with_progress(
                &plan,
                &batch,
                &cancel,
                |_| {},
            ));
        });

        let outcome = finished
            .recv_timeout(Duration::from_secs(60))
            .expect("the runner must not deadlock while stdout fills")
            .expect("the stand-in exits successfully");
        match outcome {
            BatchOutcome::Completed(stdout) => assert!(
                stdout.len() > 64 * 1024,
                "stdout should exceed one pipe buffer, got {} bytes",
                stdout.len()
            ),
            BatchOutcome::Cancelled => panic!("nothing cancelled this run"),
        }
    }

    #[test]
    fn cancelling_interrupts_a_batch_that_is_still_being_written() {
        // The child never reads stdin and never exits, so the whole batch
        // cannot be handed over. Cancelling still has to take effect: the
        // write used to happen on this thread before the cancel poll, so the
        // flag was never read again.
        let plan = flooding_plan("sleep 60");
        let batch = oversized_batch();

        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let cancel = std::sync::Arc::new(AtomicBool::new(false));
            let signal = cancel.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                signal.store(true, Ordering::Release);
            });
            let _ = done.send(OpenSshSftpBatchRunner.run_batch_cancellable_with_progress(
                &plan,
                &batch,
                &cancel,
                |_| {},
            ));
        });

        assert_eq!(
            finished
                .recv_timeout(Duration::from_secs(30))
                .expect("cancellation must be observed mid-write")
                .expect("cancelling is not an error"),
            BatchOutcome::Cancelled
        );
    }

    /// The plan's environment has to actually reach the child. This is the
    /// defect that made password-authenticated SFTP impossible: the askpass
    /// variables were built for terminal tabs only and the batch spawn got
    /// nothing, so it had no way to answer a password prompt.
    #[test]
    fn the_spawned_process_receives_the_plans_environment() {
        let plan = SftpConnectionPlan {
            program: "/bin/sh".to_string(),
            argv: vec![
                "sh".to_string(),
                "-c".to_string(),
                "printf '%s' \"$OPENXTERM_ASKPASS_REF\"".to_string(),
                "ignored".to_string(),
            ],
            env: vec![(
                "OPENXTERM_ASKPASS_REF".to_string(),
                "openxterm/app-server".to_string(),
            )],
        };
        let cancel = AtomicBool::new(false);

        assert_eq!(
            OpenSshSftpBatchRunner
                .run_batch_cancellable_with_progress(&plan, "", &cancel, |_| {})
                .expect("the stand-in runs"),
            BatchOutcome::Completed("openxterm/app-server".to_string())
        );
    }

    /// The control: with nothing on the plan the variable is simply absent,
    /// so this cannot pass by picking up the test runner's own environment.
    #[test]
    fn a_plan_without_environment_passes_none_through() {
        let plan = SftpConnectionPlan {
            program: "/bin/sh".to_string(),
            argv: vec![
                "sh".to_string(),
                "-c".to_string(),
                "printf '%s' \"${OPENXTERM_ASKPASS_REF-unset}\"".to_string(),
                "ignored".to_string(),
            ],
            env: Vec::new(),
        };
        let cancel = AtomicBool::new(false);

        assert_eq!(
            OpenSshSftpBatchRunner
                .run_batch_cancellable_with_progress(&plan, "", &cancel, |_| {})
                .expect("the stand-in runs"),
            BatchOutcome::Completed("unset".to_string())
        );
    }

    #[test]
    fn pre_cancelled_batch_never_spawns_the_sftp_process() {
        let plan = SftpConnectionPlan {
            program: "/definitely/missing/openxterm-sftp".to_string(),
            argv: vec!["sftp".to_string()],
            env: Vec::new(),
        };
        let cancel = AtomicBool::new(true);

        assert_eq!(
            OpenSshSftpBatchRunner
                .run_batch_cancellable(&plan, "put file\n", &cancel)
                .unwrap(),
            BatchOutcome::Cancelled
        );
    }
}
