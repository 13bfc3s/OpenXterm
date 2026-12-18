# Running CI on your own machine

The workflows run wherever the repository variable `OPENXTERM_RUNNER` says:

| `OPENXTERM_RUNNER` | Jobs run on |
| --- | --- |
| not set | GitHub's hosted `ubuntu-latest` runners (uses Actions minutes) |
| `openxterm-local` | a self-hosted runner with that label (no Actions minutes) |

Switching back and forth is that one setting; no workflow edit is needed.
Steps that only belong on a disposable hosted machine (freeing disk with
`sudo rm`, installing packages with `apt`, installing the built `.deb`
system-wide) are skipped on a self-hosted runner, so a CI run never changes
the machine outside the runner's own folder, `~/.cargo` and `~/.rustup`.

## Security

A self-hosted runner executes the workflow steps of every run as the user it
runs as, with that user's files, SSH keys and credentials in reach. That is
acceptable here only because the repository is **private and nobody else can
open pull requests to it**. If it becomes public, unset `OPENXTERM_RUNNER`
and remove the runner first: on a public repository anyone can open a pull
request whose workflow changes would run on this machine.

## Set up the runner (once)

1. On GitHub, open the repository's **Settings › Actions › Runners › New
   self-hosted runner**, and choose **Linux** and **x64**. The page shows the
   exact commands for the current runner version, including a checksum check
   of the download and a registration token valid for one hour.

2. Run its **Download** commands in a terminal. They create `~/actions-runner`.

3. Run its **Configure** command with a label added, from a normal terminal
   (the runner records that shell's `PATH`, which must include `~/.cargo/bin`):

   ```bash
   cd ~/actions-runner
   ./config.sh --url https://github.com/13bfc3s/OpenXterm --token <TOKEN> \
       --name "$(hostname)" --labels openxterm-local --work _work --unattended
   ```

4. Keep it running as a user service, so it starts with your login and needs
   no root:

   ```bash
   mkdir -p ~/.config/systemd/user
   cat > ~/.config/systemd/user/actions-runner.service <<'UNIT'
   [Unit]
   Description=GitHub Actions runner for OpenXterm
   After=network-online.target

   [Service]
   WorkingDirectory=%h/actions-runner
   ExecStart=%h/actions-runner/run.sh
   Restart=on-failure
   KillSignal=SIGINT
   TimeoutStopSec=5min

   [Install]
   WantedBy=default.target
   UNIT
   systemctl --user daemon-reload
   systemctl --user enable --now actions-runner
   ```

   `loginctl enable-linger "$USER"` keeps it running while you are logged
   out; without it, CI runs only while you are logged in.

5. Point the workflows at it:

   ```bash
   gh variable set OPENXTERM_RUNNER --body openxterm-local --repo 13bfc3s/OpenXterm
   ```

   The runner shows as **Idle** under Settings › Actions › Runners, and the
   next push or pull request runs there.

## Checking the runner

```bash
gh api repos/13bfc3s/OpenXterm/actions/runners \
    --jq '.runners[] | {name, status, busy, labels: [.labels[].name]}'
```

It should say `"status": "online"` and list `openxterm-local` among its
labels. A runner registered without `--labels openxterm-local` is online but
never picked: every job waits in "Queued". Add the label without
re-registering (the id is in the output above):

```bash
gh api -X POST repos/13bfc3s/OpenXterm/actions/runners/<ID>/labels -f 'labels[]=openxterm-local'
```

`systemctl --user status actions-runner` shows the service and its last log
lines; the per-job logs are in `~/actions-runner/_diag`.

## Going back to GitHub's runners

```bash
gh variable delete OPENXTERM_RUNNER --repo 13bfc3s/OpenXterm
```

The runner can stay installed for later. To remove it entirely:
`systemctl --user disable --now actions-runner`, then
`./config.sh remove --token <TOKEN>` from `~/actions-runner` with a removal
token from the same Settings page.

## Things to know

- Jobs run one at a time on one runner, and only while this machine is on;
  a run queued while it is off starts when it comes back.
- The runner keeps each job's workspace under `~/actions-runner/_work`, so
  builds are incremental and fast, at the cost of disk: allow 20 GB.
- The terminal compatibility tests require vim, tmux and htop on hosted
  runners. Here they run with whichever of those are installed.
- A runner started by systemd at boot gets systemd's minimal `PATH`, not
  the one recorded when it was configured. Steps that need a tool from
  your home folder look in `~/.local/bin`, `~/bin`, `~/go/bin` and
  Linuxbrew themselves. To give every step your full `PATH`, add
  `Environment=PATH=…` to the service unit.
- The secret scan uses the machine's own `gitleaks`, the one
  `tools/release-check.sh` and the pre-push hook use. If it is missing, the
  job fails; the scan is never skipped. The gitleaks GitHub Action runs only
  on hosted runners: it installs into fixed `/tmp` paths and fails on any
  machine where it has run before. The dependency audit installs
  `cargo-audit` into `~/.cargo/bin` the first time it runs.
- `historical-verification.yml` (manual, seven six-hour shards) always runs
  on hosted runners.

## The pre-push hook

Independently of CI, `tools/git-hooks/pre-push` runs the quick release gates
(format, lint, dependency policy, secret scan; about ten seconds) before every
push. Enable it once per clone:

```bash
git config core.hooksPath tools/git-hooks
```

`git push --no-verify` skips it for one push.
