//! One detached PTY owner per local shell. Only the owner writes checkpoints.
//! The client receives VT output and sends length-prefixed input, resizes or close.
use crate::{secure_storage, term_screen::TerminalBuffer};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::{
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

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

pub(crate) struct Client {
    pub id: u64,
    pub socket: UnixStream,
}
impl Client {
    pub fn connect(saved: Option<u64>, shell: &str, cwd: Option<&Path>) -> io::Result<Self> {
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
        let socket = match UnixStream::connect(&path) {
            Ok(socket) => socket,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                let mut cmd = daemon_command(&std::env::current_exe()?, id, shell, &folder);
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                // SAFETY: setsid is async-signal-safe and uses no inherited locks.
                unsafe {
                    cmd.pre_exec(|| rustix::process::setsid().map(|_| ()).map_err(Into::into));
                }
                let mut child = cmd.spawn()?;
                thread::spawn(move || {
                    let _ = child.wait();
                });
                let deadline = Instant::now() + Duration::from_secs(2);
                loop {
                    match UnixStream::connect(&path) {
                        Ok(socket) => break socket,
                        Err(e) if Instant::now() >= deadline => return Err(e),
                        Err(_) => thread::sleep(Duration::from_millis(15)),
                    }
                }
            }
            Err(e) => return Err(e),
        };
        socket.set_write_timeout(Some(Duration::from_secs(1)))?;
        Ok(Self { id, socket })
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

/// Internal --daemon entry point. The command comes from the local profile,
/// never from a saved checkpoint or a socket request. `folder` is where the
/// client looks for the socket; see [`daemon_command`].
pub fn serve(id: u64, shell: String, folder: &Path) -> io::Result<()> {
    let path = checkpoint(folder, id);
    let socket = path.with_extension("sock");
    let lock = secure_storage::open_private_append(&path.with_extension("lock"))?;
    rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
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
        .and_then(|b| serde_json::from_slice::<Snapshot>(&b).ok())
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
                stream.set_write_timeout(Some(Duration::from_secs(1)))?;
                let screen = buffer.screen();
                let mut hello = b"OX01".to_vec();
                hello.extend((screen.cols() as u16).to_be_bytes());
                hello.extend((screen.rows() as u16).to_be_bytes());
                let initial = replay(&buffer);
                hello.extend((initial.len() as u32).to_be_bytes());
                hello.extend(initial.as_bytes());
                if stream.write_all(&hello).is_ok() {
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
                let _ = fs::remove_file(&path);
                break;
            }
            Ok(Event::End) => break,
            _ => {}
        }
        if Instant::now() >= next {
            if !attached {
                let _ = child.kill();
                break;
            }
            let cwd = child
                .process_id()
                .and_then(|pid| fs::read_link(format!("/proc/{pid}/cwd")).ok());
            let snapshot = Snapshot {
                cwd,
                text: plain(&buffer),
            };
            if let Ok(bytes) = serde_json::to_vec(&snapshot) {
                if bytes != previous && secure_storage::write_private_atomic(&path, &bytes).is_ok()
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
