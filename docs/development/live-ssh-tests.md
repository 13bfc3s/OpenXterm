# Live SSH tests

`tests/live_ssh.rs` runs OpenXterm's own SSH, SFTP and tunnel code against a
real OpenSSH server. The rest of the suite tests argv builders and parsers
against fakes; these tests catch the things fakes cannot, such as how a given
OpenSSH release words an error or what `sftp` does with a symlink in a
recursive download.

They are `#[ignore]`d, so `cargo test` skips them. Run them when you change
anything in `src/ssh.rs`, `src/sftp.rs`, `src/control_master.rs`,
`src/tunnels.rs` or the tunnel supervisor, and before a release.

## Running

Against a disposable server, with nothing to set up (docker or podman):

```bash
tools/live-ssh-local.sh                 # all of them
tools/live-ssh-local.sh a_stalled_net   # those whose names match
```

Against a server of your own:

```bash
OPENXTERM_LIVE_HOST=myserver cargo test --test live_ssh -- --ignored --test-threads=1
```

| Where | Server | Runs | Notes |
| --- | --- | --- | --- |
| CI, every pull request and push (`Live SSH (disposable sshd)` in `ci.yml`) | `tools/live-ssh-local.sh` | all 18, including the failed-login test | about two minutes |
| Your machine, the same way | `tools/live-ssh-local.sh` | all 18 | needs docker or podman, `nc`, `python3` |
| Your machine, a real server | `OPENXTERM_LIVE_HOST` | all but the failed-login test, unless `OPENXTERM_LIVE_AUTH_FAILURE=1` | catches what a real network and a real server's setup do |

## The disposable server

`tools/live-ssh-local.sh` builds an image `openxterm-test-sshd`
(`ubuntu:24.04` with openssh-server, local only, never pushed) and starts it
on a free port on 127.0.0.1. It makes a fresh host key and user key in a
private temporary directory, a `known_hosts` holding exactly that host key, and
an `ssh_config` naming the server `openxterm-local` (user `tester`, the key,
`IdentitiesOnly`, no agent, `StrictHostKeyChecking yes`).

The app runs `ssh` and `sftp` by name, and OpenSSH has no environment
variable for a config file, so the script puts two small wrappers first on
`PATH` that add `-F <that ssh_config>`, unless the call names its own `-F`
(the isolated host-key tests use `-F /dev/null`). Nothing reads or changes
`~/.ssh`. The port is also given as `OPENXTERM_LIVE_PORT`, because the app
passes the session's port on the command line, which wins over a config
file. The server listens on 22 too, for the tunnel tests, which forward to
the server's own SSH port.

The container and the directory are removed when the script ends, pass or
fail. The failed-login test runs here unconditionally: a server of our own
cannot lock anyone out.

| Variable | Meaning |
| --- | --- |
| `OPENXTERM_LIVE_HOST` | Required. Given to `ssh` as the host, so a `Host` alias from `~/.ssh/config` works, with its user, key and options. |
| `OPENXTERM_LIVE_PORT` | Port, default 22. |
| `OPENXTERM_LIVE_USER` | User, default whatever `ssh` would pick. |
| `OPENXTERM_LIVE_AUTH_FAILURE` | Set to `1` to run the one test that fails a login on purpose (see below). Off by default. |

Authentication must not prompt: use a key your agent holds, or one without a
passphrase. `--test-threads=1` keeps the tests from competing for the
server's connection limits. A full run takes about two and a half minutes over
the internet, mostly SSH handshakes, since these tests deliberately do not
share a connection between operations.

## What it does on the server

Every test that writes creates one directory in the login's home named
`openxterm-live-<pid>-<time>`, works only inside it, and removes it when the
test ends, pass or fail. The removal is a separate `ssh rm -rf` that does not
depend on the code under test. A run killed outright (for example by a
timeout) cannot clean up; remove any `~/openxterm-live-*` it leaves.

The host-key and credential tests run `ssh` isolated from your setup: `-F
/dev/null`, a `known_hosts` of their own in a temporary folder, no agent,
`BatchMode`. They never read or change `~/.ssh/config` or
`~/.ssh/known_hosts`. Each first proves the isolated login works with the
host's real keys, so a failure can only come from what is being tested. The
host-key tests fail before authentication, so they never count as a failed
login. The credentials test does fail one login, with a freshly generated key
the server has never seen. A server guarding against brute force (fail2ban,
sshguard, `MaxStartups`) counts that against your address, and enough of
them can block it for a while, which is why that test runs only with
`OPENXTERM_LIVE_AUTH_FAILURE=1`.

The tunnel tests forward a free local port, on 127.0.0.1 only, to the
server's own SSH port, and check that an SSH banner comes back.

## What is covered

- A session terminal on a real pty: commands run, the alternate screen is
  entered and left, a resize reaches the remote side, and `exit` ends it.
- SFTP: home and listings, cancellation, upload/download/rename/delete of a
  file with spaces, quotes and non-ASCII in its name, recursive folder
  transfer both ways, and a tree delete that removes a symlink without
  following it.
- Copy, Cut and Paste as Remote files runs them: a file copied on the
  server with `cp`, a folder copied with its empty subfolders, a folder
  moved into another folder, a folder copy onto an existing name failing
  before it writes anything, and a folder copy into itself refused.
- Clash safety: an upload that cannot promise not to replace a file is
  refused without touching the remote file.
- Host keys: a key stored for the host that differs from the one it presents
  is refused by the app's own pre-connect check (with the "REMOTE HOST
  IDENTIFICATION HAS CHANGED" warning) and by `ssh`; an unknown key passes
  the pre-connect check by design (hashed `known_hosts` entries cannot be
  matched) and `ssh` refuses it rather than trusting it silently. Both
  reasons read as the app shows them for a tunnel and a transfer.
- Credentials (opt-in): a key the server does not accept ends with "the
  server refused the login", as the app reports it.
- The shared connection: a master starts, SFTP runs over it, `ssh -O stop`
  ends it and leaves no socket behind.
- A jump host (`-J`): a command and an SFTP listing reach the server through
  it, and the server sees the connection arrive from the jump host. The live
  host serves as its own jump host.
- Losing the connection, with no process naming it left behind afterwards:
  the shared connection dead before a listing (the listing connects on its
  own), killed part-way through an upload (it fails at once and reads
  "Connection lost"), and a stalled network (Cancel returns at once, and
  keepalive ends the connection so the listing recovers rather than hangs).
- Tunnels: local (`-L`), remote (`-R`, the server connecting back to a
  listener here) and dynamic (`-D`, a SOCKS5 connect through the server)
  forwards carry traffic, and each one's port closes when its `ssh` ends; a
  forward on a taken port ends the tunnel, and the reason the app shows is
  read from what this OpenSSH actually printed. After every teardown no
  `ssh` child of the test process is left. A remote forward binds a random
  high port on the server's 127.0.0.1, retried if taken.

## Without a server of your own

Any OpenSSH server you may log in to works, including one on this machine.
Without root, an unpacked `openssh-server` package can run as your own user:
start `sshd -f <config>` on 127.0.0.1 with `UsePAM no`, its own host key and
an `AuthorizedKeysFile` you control, add a `Host` alias for it to your
`~/.ssh/config`, and pass that alias as `OPENXTERM_LIVE_HOST`.

## Live FTP and FTPS tests

```bash
tools/live-ftp-local.sh            # all of them
tools/live-ftp-local.sh cancel     # those whose names match
tools/live-ftp-local.sh --serve    # just the server, until stopped
```

`tests/live_ftp.rs` runs against a disposable vsftpd (`ubuntu:24.04`, image
`openxterm-test-ftpd`, never pushed). It listens on free ports bound to
127.0.0.1 only, with three listeners:

- explicit FTPS, which also accepts plain FTP;
- implicit FTPS;
- explicit FTPS behind a self-signed certificate nobody trusts.

The legitimate certificate is signed by a throwaway CA, which the tests trust
through `OPENXTERM_FTP_CA_FILE`. That adds to the system store for the test
process only and never disables a check. The user `tester` gets a random
password for each run. vsftpd keeps its defaults, `require_ssl_reuse`
included, so the data channel's TLS session resumption is exercised as real
servers demand it.

The seven tests cover:

- login with a right and a wrong password (the wrong one is never echoed);
- listing, upload, download, rename, mkdir and delete;
- cancelling either direction, which leaves no partial file on either side;
- a session killed mid-download, which fails cleanly;
- refusal of the untrusted certificate with its fingerprint, and that only
  that certificate's own pin lets it in;
- implicit FTPS and plain FTP;
- whole operation plans as the pane runs them: a folder upload and download,
  copy through a local round trip, a rename refused by `FailIfExists`, and a
  leaf-first tree delete.

CI runs them in the `Live SSH (disposable sshd)` job, after the SSH tests.
The container runs with `--init`: with a vsftpd listener as PID 1, the
session processes it orphaned were reparented to it, and it stopped serving
after the first killed session.
