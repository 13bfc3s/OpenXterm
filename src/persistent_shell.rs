//! One detached PTY owner per local shell. Only the owner writes checkpoints,
//! encrypted; see [`crate::recovery`].
//! The client receives VT output and sends length-prefixed input, resizes or close.
use crate::{
    controllers::terminal_workspace::RunningShell,
    credentials::CredentialStore,
    diagnostics::{AppError, ErrorKind, ResultExt},
    recovery::{is_sealed, RecoveryKey},
    secure_storage,
    term_screen::TerminalBuffer,
};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::{
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Whether this system has them.
pub const SUPPORTED: bool = true;

const CLEAR: u32 = u32::MAX - 2;
const CLOSE: u32 = u32::MAX;
const RESIZE: u32 = CLOSE - 1;
const LIMIT: usize = 65536;
const INTERVAL: Duration = Duration::from_secs(5);

/// The folder the checkpoints and sockets are in, made if it is not there.
fn recovery_folder() -> io::Result<PathBuf> {
    let folder = crate::ui_prefs::config_file_path("recovery")
        .ok_or_else(|| io::Error::other("missing config directory"))?;
    secure_storage::ensure_private_dir(&folder)?;
    folder.canonicalize()
}

fn checkpoint(folder: &Path, id: u64) -> PathBuf {
    folder.join(format!("{id:016x}"))
}

/// Hold the lock at `path` for as long as the file returned is open. Fails with
/// [`io::ErrorKind::WouldBlock`] while another process holds it.
fn hold(path: &Path) -> io::Result<fs::File> {
    use rustix::{fs::FlockOperation, io::Errno};

    let file = secure_storage::open_private_append(path)?;
    // More than once, because [`is_held`] has the lock for a moment.
    for _ in 0..10 {
        match rustix::fs::flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Err(Errno::WOULDBLOCK) => thread::sleep(Duration::from_millis(5)),
            held => return held.map(|()| file).map_err(Into::into),
        }
    }
    Err(io::ErrorKind::WouldBlock.into())
}

fn is_held(path: &Path) -> bool {
    fs::File::open(path).is_ok_and(|file| {
        rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockShared)
            == Err(rustix::io::Errno::WOULDBLOCK)
    })
}

/// The shells `folder` has a file of with `extension`.
fn shells_with(folder: &Path, extension: Option<&str>) -> Vec<u64> {
    let mut ids: Vec<u64> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|found| found.to_str()) == extension)
        .filter_map(|path| u64::from_str_radix(path.file_stem()?.to_str()?, 16).ok())
        .collect();
    ids.sort_unstable();
    ids
}

/// Every shell that has an owner now.
pub fn running() -> Vec<RunningShell> {
    let Ok(folder) = recovery_folder() else {
        return Vec::new();
    };
    shells_with(&folder, Some("lock"))
        .into_iter()
        .filter(|id| is_held(&checkpoint(&folder, *id).with_extension("lock")))
        .map(|id| RunningShell {
            id,
            in_use: is_held(&checkpoint(&folder, id).with_extension("client")),
        })
        .collect()
}

/// Whether shell `id` has an owner now.
pub fn is_running(id: u64) -> bool {
    recovery_folder().is_ok_and(|folder| is_held(&checkpoint(&folder, id).with_extension("lock")))
}

/// Encrypt the checkpoints OpenXterm 0.7.3 and older left unencrypted. Those of
/// a shell that is still running are its owner's to write, and that owner is
/// the older version: returns how many there are.
pub fn seal_leftovers(key: &RecoveryKey) -> io::Result<usize> {
    let folder = recovery_folder()?;
    let mut still_written = 0;
    for id in shells_with(&folder, None) {
        let path = checkpoint(&folder, id);
        let contents = fs::read(&path)?;
        if is_sealed(&contents) {
            continue;
        }
        if is_held(&path.with_extension("lock")) {
            still_written += 1;
        } else {
            secure_storage::write_private_atomic(&path, &key.seal(id, &contents)?)?;
        }
    }
    Ok(still_written)
}

/// The key in `store` for every shell's checkpoint, where the first window to
/// ask makes it. One at a time: two that start together would make one each,
/// and the first one's files could not be opened again.
pub fn recovery_key(store: &mut impl CredentialStore) -> Result<RecoveryKey, AppError> {
    let _one_at_a_time = recovery_folder()
        .and_then(|folder| secure_storage::open_private_append(&folder.join("keyring.lock")))
        .and_then(|file| {
            rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive)?;
            Ok(file)
        })
        .context(
            ErrorKind::Storage,
            "The folder for saved shells is unusable",
        )?;
    RecoveryKey::from_keyring(store)
}

/// The command that starts the owner of shell `id`, `binary` being OpenXterm.
///
/// The folder is an argument because a profile can start the shell in another
/// directory, where a relative settings folder would lead elsewhere. It must
/// not go in the environment: the shell inherits that, and so does everything
/// run in it.
pub fn daemon_command(binary: &Path, id: u64, shell: &str, folder: &Path) -> Command {
    let mut command = Command::new(binary);
    command
        .args(["--daemon", &id.to_string(), shell])
        .arg(folder);
    command
}

/// After the folder: the key is coming on standard input.
pub const KEY_ON_STDIN: &str = "--key-on-stdin";

/// Start the owner `command` describes. It saves the shell's output only when
/// it gets a `key`, which goes through a pipe: arguments and the environment
/// can be read by others, and the environment is the shell's too.
pub fn spawn_owner(mut command: Command, key: Option<&RecoveryKey>) -> io::Result<Child> {
    let Some(key) = key else {
        return command.stdin(Stdio::null()).spawn();
    };
    let mut child = command.arg(KEY_ON_STDIN).stdin(Stdio::piped()).spawn()?;
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(key.bytes())?;
    }
    Ok(child)
}

pub(crate) struct Client {
    pub id: u64,
    pub socket: UnixStream,
    /// Held while this window shows the shell, so that no other takes it.
    _in_use: fs::File,
}
impl Client {
    pub fn connect(
        saved: Option<u64>,
        shell: &str,
        cwd: Option<&Path>,
        key: Option<&RecoveryKey>,
    ) -> io::Result<Self> {
        let id = match saved {
            Some(id) => id,
            None => {
                let mut bytes = [0; 8];
                fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
                u64::from_ne_bytes(bytes)
            }
        };
        let folder = recovery_folder()?;
        let path = checkpoint(&folder, id).with_extension("sock");
        let in_use = hold(&path.with_extension("client")).map_err(|error| match error.kind() {
            io::ErrorKind::WouldBlock => {
                io::Error::new(error.kind(), "it is open in another OpenXterm window")
            }
            _ => error,
        })?;
        let socket = match UnixStream::connect(&path) {
            Ok(socket) => socket,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                let mut cmd = daemon_command(&std::env::current_exe()?, id, shell, &folder);
                cmd.stdout(Stdio::null()).stderr(Stdio::null());
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                // SAFETY: setsid is async-signal-safe and uses no inherited locks.
                unsafe {
                    cmd.pre_exec(|| rustix::process::setsid().map(|_| ()).map_err(Into::into));
                }
                let mut child = spawn_owner(cmd, key)?;
                let deadline = Instant::now() + Duration::from_secs(2);
                let socket = loop {
                    match UnixStream::connect(&path) {
                        Ok(socket) => break Ok(socket),
                        Err(e) if Instant::now() >= deadline => break Err(e),
                        Err(_) => {}
                    }
                    if let Ok(Some(status)) = child.try_wait() {
                        let reason = format!("its process ended at once, {status}");
                        break Err(io::Error::other(reason));
                    }
                    thread::sleep(Duration::from_millis(15));
                };
                thread::spawn(move || {
                    let _ = child.wait();
                });
                socket?
            }
            Err(e) => return Err(e),
        };
        socket.set_write_timeout(Some(Duration::from_secs(1)))?;
        Ok(Self {
            id,
            socket,
            _in_use: in_use,
        })
    }
    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        self.socket.write_all(&RESIZE.to_be_bytes())?;
        self.socket.write_all(&cols.to_be_bytes())?;
        self.socket.write_all(&rows.to_be_bytes())
    }
    pub fn clear(&mut self) {
        let _ = self.socket.write_all(&CLEAR.to_be_bytes());
    }
    pub fn close(&mut self) {
        let _ = self.socket.write_all(&CLOSE.to_be_bytes());
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
    }
}
impl Write for Client {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = b.len().min(LIMIT);
        self.socket.write_all(&(n as u32).to_be_bytes())?;
        self.socket.write_all(&b[..n])?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Snapshot {
    cwd: Option<PathBuf>,
    text: String,
}

impl Snapshot {
    /// What was saved of shell `id` in `file`, by this version or one that did
    /// not encrypt.
    fn read(file: &[u8], id: u64, key: Option<&RecoveryKey>) -> Option<Self> {
        if is_sealed(file) {
            serde_json::from_slice(&key?.open(id, file)?).ok()
        } else {
            serde_json::from_slice(file).ok()
        }
    }
}

/// Whether the shell with process id `pid`, which has ended, did so by itself:
/// `exit`, or Ctrl+D. At a logout or a shutdown it is ended, by a signal or
/// with the exit code that stands for one.
fn ended_by_itself(pid: Option<u32>) -> bool {
    use rustix::process::{waitid, Pid, WaitId, WaitIdOptions};

    const HANGUP: i32 = 128 + 1;
    const TERMINATE: i32 = 128 + 15;
    let Some(pid) = pid.and_then(|pid| Pid::from_raw(pid as i32)) else {
        return false;
    };
    // Its terminal closes a moment before it ends. One that closed it by itself
    // may run on for long, and is not waited for.
    let look = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
    for _ in 0..50 {
        match waitid(WaitId::Pid(pid), look) {
            Ok(Some(status)) => {
                return status
                    .exit_status()
                    .is_some_and(|code| code != HANGUP && code != TERMINATE)
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
    false
}

/// The folder process `pid` is in.
#[cfg(not(target_os = "macos"))]
fn folder_of(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The folder process `pid` is in. macOS has no `/proc`.
#[cfg(target_os = "macos")]
fn folder_of(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;

    // SAFETY: plain numbers and characters, for which zero is a value.
    let mut found: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of_val(&found) as libc::c_int;
    // SAFETY: the buffer is `size` bytes, and the system writes no more.
    let written = unsafe {
        libc::proc_pidinfo(
            libc::c_int::try_from(pid).ok()?,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&raw mut found).cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    let path: Vec<u8> = found
        .pvi_cdir
        .vip_path
        .as_flattened()
        .iter()
        .map(|byte| *byte as u8)
        .collect();
    let path = std::ffi::CStr::from_bytes_until_nul(&path).ok()?.to_bytes();
    (!path.is_empty()).then(|| std::ffi::OsStr::from_bytes(path).into())
}

fn plain(buffer: &TerminalBuffer) -> String {
    let text: String = buffer
        .screen()
        .all_lines()
        .join("\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let mut start = text.len().saturating_sub(256 * 1024);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].replace('\n', "\r\n")
}

fn replay(buffer: &TerminalBuffer) -> String {
    let s = buffer.screen();
    let (row, col) = s.cursor();
    let mut out = String::new();
    if s.alternate_screen_active() {
        out.push_str(&s.primary_screen_text().join("\r\n"));
        out.push_str("\x1b[?1049h");
    }
    out.push_str(&plain(buffer));
    use crate::term_screen::MouseMode;
    out.push_str(match s.mouse_mode() {
        MouseMode::Off => "",
        MouseMode::Clicks => "\x1b[?1000h",
        MouseMode::Drag => "\x1b[?1002h",
        MouseMode::Any => "\x1b[?1003h",
    });
    if s.sgr_mouse() {
        out.push_str("\x1b[?1006h");
    }
    out.push_str(&format!("\x1b[{};{}H", row + 1, col + 1));
    if s.bracketed_paste() {
        out.push_str("\x1b[?2004h");
    }
    if s.application_cursor_keys() {
        out.push_str("\x1b[?1h");
    }
    if !s.cursor_visible() {
        out.push_str("\x1b[?25l");
    }
    out
}

enum Event {
    Attach(UnixStream),
    Output(Vec<u8>),
    End,
    Input(u64, Vec<u8>),
    Size(u64, u16, u16),
    Clear(u64),
    Close(u64),
    Detach(u64),
}
fn read_client(mut stream: UnixStream, id: u64, tx: &mpsc::SyncSender<Event>) -> io::Result<()> {
    loop {
        let mut header = [0; 4];
        stream.read_exact(&mut header)?;
        let event = match u32::from_be_bytes(header) {
            CLEAR => Event::Clear(id),
            CLOSE => Event::Close(id),
            RESIZE => {
                stream.read_exact(&mut header)?;
                let [a, b, c, d] = header;
                Event::Size(
                    id,
                    u16::from_be_bytes([a, b]).clamp(1, 512),
                    u16::from_be_bytes([c, d]).clamp(1, 256),
                )
            }
            n if n as usize <= LIMIT => {
                let mut data = vec![0; n as usize];
                stream.read_exact(&mut data)?;
                Event::Input(id, data)
            }
            _ => return Err(io::Error::other("invalid frame")),
        };
        if tx.send(event).is_err() {
            return Ok(());
        }
    }
}
fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols,
        rows,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Nothing is to be recovered of the shell with its checkpoint at `path`.
fn forget(path: &Path) {
    for file in [
        path.to_path_buf(),
        path.with_extension("client"),
        path.with_extension("lock"),
    ] {
        let _ = fs::remove_file(file);
    }
}

/// Internal --daemon entry point. The command comes from the local profile,
/// never from a saved checkpoint or a socket request. `folder` is where the
/// client looks for the socket; see [`daemon_command`]. Without a `key`
/// nothing is saved.
pub fn serve(id: u64, shell: String, folder: &Path, key: Option<RecoveryKey>) -> io::Result<()> {
    let path = checkpoint(folder, id);
    let socket = path.with_extension("sock");
    let _lock = hold(&path.with_extension("lock"))?;
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    // Before the shell starts, so that it and all it runs are in the group.
    crate::tab_group::join_own_group();
    let mut buffer = TerminalBuffer::new(80, 24);
    buffer.screen_mut().set_max_scrollback(1000);
    let mut cmd = CommandBuilder::new(shell);
    cmd.env("TERM", "xterm-256color");
    if let Some(saved) = fs::read(&path)
        .ok()
        .and_then(|file| Snapshot::read(&file, id, key.as_ref()))
    {
        if let Some(dir) = saved.cwd.filter(|d| d.is_absolute() && d.is_dir()) {
            cmd.cwd(dir);
        }
        let safe: String = saved
            .text
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect();
        buffer.feed(safe.trim_end().replace('\n', "\r\n").as_bytes());
        buffer.feed(b"\r\n--- Recovered output above. New shell started. ---\r\n");
    }
    let pair = native_pty_system()
        .openpty(size(80, 24))
        .map_err(io::Error::other)?;
    let mut child = pair.slave.spawn_command(cmd).map_err(io::Error::other)?;
    drop(pair.slave);
    let mut writer = pair.master.take_writer().map_err(io::Error::other)?;
    let mut reader = pair.master.try_clone_reader().map_err(io::Error::other)?;
    let (tx, rx) = mpsc::sync_channel(64);
    let events = tx.clone();
    thread::spawn(move || {
        let mut buf = [0; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || events.send(Event::Output(buf[..n].to_vec())).is_err() {
                break;
            }
        }
        let _ = events.send(Event::End);
    });
    let events = tx.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if events.send(Event::Attach(stream)).is_err() {
                break;
            }
        }
    });
    let mut peer: Option<UnixStream> = None;
    let mut generation = 0;
    let mut next = Instant::now() + INTERVAL;
    let mut previous = Vec::new();
    let mut attached = false;
    loop {
        let event = rx.recv_timeout(next.saturating_duration_since(Instant::now()));
        match event {
            Ok(Event::Attach(mut stream)) => {
                if let Some(old) = peer.take() {
                    let _ = old.shutdown(std::net::Shutdown::Both);
                }
                generation += 1;
                let current = generation;
                // macOS refuses this when the window is gone already, which is no
                // reason to end the shell.
                let limited = stream.set_write_timeout(Some(Duration::from_secs(1)));
                let screen = buffer.screen();
                let mut hello = b"OX01".to_vec();
                hello.extend((screen.cols() as u16).to_be_bytes());
                hello.extend((screen.rows() as u16).to_be_bytes());
                let initial = replay(&buffer);
                hello.extend((initial.len() as u32).to_be_bytes());
                hello.extend(initial.as_bytes());
                if limited.and_then(|()| stream.write_all(&hello)).is_ok() {
                    attached = true;
                    let input = stream.try_clone()?;
                    let events = tx.clone();
                    thread::spawn(move || {
                        let _ = read_client(input, current, &events);
                        let _ = events.send(Event::Detach(current));
                    });
                    peer = Some(stream);
                }
            }
            Ok(Event::Output(data)) => {
                buffer.feed(&data);
                let replies = buffer.screen_mut().take_responses();
                if let Some(stream) = peer.as_mut() {
                    if stream.write_all(&data).is_err() {
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                        peer = None;
                    }
                } else if !replies.is_empty() {
                    let _ = writer.write_all(&replies);
                }
            }
            Ok(Event::Input(g, data)) if g == generation => {
                let _ = writer.write_all(&data);
            }
            Ok(Event::Size(g, c, r)) if g == generation => {
                buffer.screen_mut().resize(c as usize, r as usize);
                let _ = pair.master.resize(size(c, r));
            }
            Ok(Event::Detach(g)) if g == generation => {
                peer = None;
                next = Instant::now();
            }
            Ok(Event::Clear(g)) if g == generation => {
                buffer.screen_mut().clear_scrollback();
                next = Instant::now();
            }
            Ok(Event::Close(g)) if g == generation => {
                let _ = child.kill();
                forget(&path);
                break;
            }
            Ok(Event::End) => {
                if ended_by_itself(child.process_id()) {
                    forget(&path);
                }
                break;
            }
            _ => {}
        }
        if Instant::now() >= next {
            if !attached {
                let _ = child.kill();
                break;
            }
            if let Some(key) = &key {
                let cwd = child.process_id().and_then(folder_of);
                let snapshot = Snapshot {
                    cwd,
                    text: plain(&buffer),
                };
                let bytes = serde_json::to_vec(&snapshot)?;
                if bytes != previous
                    && key
                        .seal(id, &bytes)
                        .and_then(|file| secure_storage::write_private_atomic(&path, &file))
                        .is_ok()
                {
                    previous = bytes;
                }
            }
            next = Instant::now() + INTERVAL;
        }
    }
    let _ = fs::remove_file(socket);
    Ok(())
}
