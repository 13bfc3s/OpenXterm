//! Optional local shell recovery. The PTY owns only the tmux client.
//! A normal app exit detaches it. Explicit tab removal also ends the server session.
use std::{io, path::PathBuf, process::Command, sync::mpsc, time::Duration};

fn tmux() -> Command {
    let mut cmd = Command::new("tmux");
    cmd.env_remove("TMUX")
        .args(["-L", &socket_name(), "-f", "/dev/null"]);
    cmd
}

pub(crate) struct Session {
    pub id: u64,
    path: PathBuf,
    stop: Option<mpsc::Sender<()>>,
}

impl Session {
    pub fn prepare(saved: Option<u64>) -> io::Result<Self> {
        if !tmux().arg("-V").output()?.status.success() {
            return Err(io::Error::other("tmux unavailable"));
        }
        let dir = crate::ui_prefs::config_file_path("recovery")
            .ok_or_else(|| io::Error::other("missing configuration directory"))?;
        crate::secure_storage::ensure_private_dir(&dir)?;
        let id = match saved {
            Some(id) => id,
            None => {
                use std::io::Read;
                let mut bytes = [0; 8];
                std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
                u64::from_ne_bytes(bytes)
            }
        };
        Ok(Self {
            id,
            path: dir.canonicalize()?.join(format!("local-{id:016x}")),
            stop: None,
        })
    }

    fn name(&self) -> String {
        format!("local-{:016x}", self.id)
    }

    pub fn connect(&self, shell: &str, cwd: Option<&str>) -> io::Result<Vec<String>> {
        let target = format!("={}", self.name());
        if !tmux()
            .args(["has-session", "-t", &target])
            .output()?
            .status
            .success()
        {
            // Multiple arguments make tmux use execvp. Never interpolate filenames,
            // shell names or captured output into shell source.
            let mut cmd = tmux();
            if let Some(dir) = cwd {
                cmd.current_dir(dir);
            }
            cmd.args([
                "new-session",
                "-d",
                "-s",
                &self.name(),
                "--",
                "/bin/sh",
                "-c",
                r#"
if [ -f "$1" ]; then
    IFS= read -r dir < "$1"
    case "$dir" in /*) cd -- "$dir" 2>/dev/null || : ;; esac
    tail -n +2 -- "$1" | LC_ALL=C tr -d '\000-\011\013-\037\177'
    printf '\n--- Recovered output above. New shell started. ---\n'
fi
exec "$2"
"#,
                "openxterm",
            ])
            .arg(&self.path)
            .arg(shell);
            let result = cmd.output()?;
            if !result.status.success() {
                return Err(io::Error::other(
                    String::from_utf8_lossy(&result.stderr).into_owned(),
                ));
            }
        }
        let mut cmd = tmux();
        cmd.args(["attach-session", "-t", &target]);
        Ok(std::iter::once(cmd.get_program())
            .chain(cmd.get_args())
            .map(|s| s.to_string_lossy().into_owned())
            .collect())
    }

    pub fn start(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.stop = Some(tx);
        let path = self.path.clone();
        let name = self.name();
        std::thread::spawn(move || {
            let mut last = std::fs::read(&path).unwrap_or_default();
            loop {
                match rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(()) => {
                        let _ = tmux()
                            .args(["kill-session", "-t", &format!("={name}")])
                            .output();
                        let _ = std::fs::remove_file(path);
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if let Some(data) = capture(&name) {
                    if data != last
                        && crate::secure_storage::write_private_atomic(&path, &data).is_ok()
                    {
                        last = data;
                    }
                }
            }
        });
    }

    pub fn close(mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
}

fn capture(name: &str) -> Option<Vec<u8>> {
    let target = format!("={name}:");
    let output = tmux()
        .args([
            "display-message",
            "-p",
            "-t",
            &target,
            "#{pane_current_path}",
            ";",
            "capture-pane",
            "-p",
            "-t",
            &target,
            "-S",
            "-1000",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (cwd, screen) = text.split_once('\n')?;
    if !cwd.starts_with('/') || cwd.chars().any(char::is_control) {
        return None;
    }
    let screen: String = screen
        .trim_end()
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let mut start = screen.len().saturating_sub(256 * 1024);
    while !screen.is_char_boundary(start) {
        start += 1;
    }
    Some(format!("{cwd}\n{}\n", &screen[start..]).into_bytes())
}

fn socket_name() -> String {
    if cfg!(test) {
        format!("openxterm-test-{}", std::process::id())
    } else {
        "openxterm".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedded_terminal::EmbeddedTerminal;

    #[test]
    #[ignore = "requires tmux and permission to use Unix sockets"]
    fn live_and_cold_restore() {
        let mut session = Session::prepare(None).unwrap();

        let spawn = |session: &Session| {
            EmbeddedTerminal::spawn("test", &session.connect("/bin/sh", None).unwrap(), 80, 24)
                .unwrap()
        };
        let wait = |term: &mut EmbeddedTerminal, expected: &str| {
            for _ in 0..80 {
                term.pump_responses();
                if term.lines().join("\n").contains(expected) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("missing {expected}: {:?}", term.lines());
        };
        let mut term = spawn(&session);
        wait(&mut term, "[");
        term.write_input(b"cd /tmp && x=alive && echo saved-$x\r");
        wait(&mut term, "saved-alive");
        session.start();
        for _ in 0..130 {
            if session.path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let data = std::fs::read(&session.path).unwrap();
        assert!(data.starts_with(b"/tmp\n"));

        drop(term);
        std::thread::sleep(Duration::from_millis(250));
        let mut term = spawn(&session);
        wait(&mut term, "saved-alive");
        term.write_input(b"echo still-$x\r");
        wait(&mut term, "still-alive");
        assert!(tmux().args(["kill-server"]).status().unwrap().success());
        drop(term);
        std::thread::sleep(Duration::from_millis(200));
        let mut term = spawn(&session);
        wait(&mut term, "New shell started");
        wait(&mut term, "saved-alive");
        term.write_input(b"echo restored-$PWD\r");
        wait(&mut term, "restored-/tmp");
        let path = session.path.clone();
        session.close();
        for _ in 0..50 {
            if !path.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("snapshot not removed");
    }
}
