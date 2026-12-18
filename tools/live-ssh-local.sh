#!/usr/bin/env bash

# Run the live SSH tests against a disposable OpenSSH server in a container.
#
#   tools/live-ssh-local.sh                  # every live test
#   tools/live-ssh-local.sh a_stalled_net    # tests whose names match
#   tools/live-ssh-local.sh --serve          # just the server, until stopped
#
# --serve starts the server and writes the environment that reaches it
# (PATH with the wrappers, OPENXTERM_LIVE_HOST and _PORT) to a file whose path
# it prints, for driving the app by hand; stopping it (Ctrl+C, SIGTERM)
# removes everything as a test run does.
#
# Nothing here touches your own SSH setup or any real server:
#
#   - A fresh host key and user key are generated in a private temporary
#     directory, with a known_hosts holding exactly that host key and an
#     ssh_config naming the server `openxterm-local`.
#   - The server is `ubuntu:24.04` with openssh-server (an image built here as
#     `openxterm-test-sshd`, never pushed), listening on a free port on
#     127.0.0.1 only, with a user `tester` whose only credential is that key.
#   - `ssh` and `sftp` are shimmed on PATH to read that ssh_config (`-F`),
#     because the app runs them by name and OpenSSH has no environment
#     variable for a config file. A call that names its own `-F`, as the
#     isolated host-key tests do, is passed through untouched.
#   - The opt-in test that fails a login on purpose runs too: a server of our
#     own cannot lock anyone out.
#
# The container and the temporary directory are removed on exit, pass or fail.
# Uses docker, or podman when docker is missing (OPENXTERM_CONTAINER picks).
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
ENGINE=${OPENXTERM_CONTAINER:-$(command -v docker || command -v podman || true)}
IMAGE=openxterm-test-sshd
[[ -n "$ENGINE" ]] || { printf 'Neither docker nor podman is installed.\n' >&2; exit 2; }
for tool in ssh sftp ssh-keygen; do
    command -v "$tool" >/dev/null || { printf '%s is not installed (openssh-client).\n' "$tool" >&2; exit 2; }
done
REAL_SSH=$(command -v ssh)
REAL_SFTP=$(command -v sftp)

# Short: the control sockets the tests make live under /tmp, and a socket
# path is capped at 108 bytes.
work=$(mktemp -d /tmp/oxsshd.XXXXXX)
container=""
cleanup() {
    [[ -n "$container" ]] && "$ENGINE" rm -f "$container" >/dev/null 2>&1 || true
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

printf '==> Image %s\n' "$IMAGE"
"$ENGINE" build -q -t "$IMAGE" - >/dev/null <<'DOCKERFILE'
FROM ubuntu:24.04
RUN apt-get update -qq \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends openssh-server \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -s /bin/bash tester \
 && passwd -d tester >/dev/null \
 && mkdir -p /run/sshd
# The keys arrive in /setup at start; sshd needs them owned and private.
RUN printf '%s\n' \
    '#!/bin/sh' \
    'set -e' \
    'install -m600 /setup/host_ed25519 /etc/ssh/ssh_host_ed25519_key' \
    'install -d -m700 -o tester -g tester /home/tester/.ssh' \
    'install -m600 -o tester -g tester /setup/authorized_keys /home/tester/.ssh/authorized_keys' \
    'exec /usr/sbin/sshd -D -e -f /setup/sshd_config' > /start.sh \
 && chmod +x /start.sh
CMD ["/start.sh"]
DOCKERFILE

printf '==> Keys and configuration in %s\n' "$work"
mkdir -m700 "$work/setup" "$work/bin" "$work/keys"
ssh-keygen -q -t ed25519 -N '' -C openxterm-test-host -f "$work/setup/host_ed25519"
ssh-keygen -q -t ed25519 -N '' -C openxterm-test-user -f "$work/keys/user"
cp "$work/keys/user.pub" "$work/setup/authorized_keys"
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
# Port 22 for the tunnel tests, which forward to the server's own SSH port.
# The mapped port as well, so a ProxyJump through this server to itself
# reaches it at the address this side resolved (127.0.0.1:$port).
cat > "$work/setup/sshd_config" <<SSHD
Port 22
Port $port
HostKey /etc/ssh/ssh_host_ed25519_key
PermitRootLogin no
PubkeyAuthentication yes
PasswordAuthentication no
KbdInteractiveAuthentication no
UsePAM no
AllowUsers tester
AllowTcpForwarding yes
X11Forwarding no
AcceptEnv LANG LC_*
Subsystem sftp internal-sftp
SSHD
chmod -R a+rX "$work/setup"

printf '==> sshd on 127.0.0.1:%s\n' "$port"
container=$("$ENGINE" run -d --rm -p "127.0.0.1:$port:$port" -v "$work/setup:/setup:ro" "$IMAGE")
printf '[127.0.0.1]:%s %s\n' "$port" "$(cut -d' ' -f1,2 "$work/setup/host_ed25519.pub")" > "$work/known_hosts"
cat > "$work/ssh_config" <<CONFIG
Host openxterm-local
    HostName 127.0.0.1
    Port $port
    User tester
    IdentityFile $work/keys/user
    IdentitiesOnly yes
    IdentityAgent none
    UserKnownHostsFile $work/known_hosts
    GlobalKnownHostsFile /dev/null
    StrictHostKeyChecking yes
    BatchMode yes
    # As the system ssh_config does: without it the server's shell has no
    # UTF-8 locale, and full-screen programs fall back to Latin-1.
    SendEnv LANG LC_*
CONFIG

for tool in ssh sftp; do
    real=$REAL_SSH
    [[ $tool == sftp ]] && real=$REAL_SFTP
    cat > "$work/bin/$tool" <<SHIM
#!/bin/sh
# Read the test server's ssh_config, unless the caller names its own.
for arg in "\$@"; do
    case "\$arg" in -F|-F*) exec "$real" "\$@" ;; esac
done
exec "$real" -F "$work/ssh_config" "\$@"
SHIM
    chmod 755 "$work/bin/$tool"
done

ready=""
for _ in $(seq 1 50); do
    if PATH="$work/bin:$PATH" ssh -o ConnectTimeout=2 openxterm-local true 2>/dev/null; then
        ready=1
        break
    fi
    sleep 0.2
done
[[ -n "$ready" ]] || { "$ENGINE" logs "$container" >&2; printf 'the test sshd never accepted the key\n' >&2; exit 1; }
printf '==> Logged in as tester@openxterm-local\n'

if [[ "${1:-}" == --serve ]]; then
    {
        printf 'export PATH=%q:"$PATH"\n' "$work/bin"
        printf 'export OPENXTERM_LIVE_HOST=openxterm-local\n'
        printf 'export OPENXTERM_LIVE_PORT=%s\n' "$port"
    } > "$work/env"
    printf '==> Serving; environment in %s (stop with Ctrl+C)\n' "$work/env"
    while :; do sleep 3600 & wait $!; done
fi

cd "$REPO_ROOT"
PATH="$work/bin:$PATH" \
    OPENXTERM_LIVE_HOST=openxterm-local \
    OPENXTERM_LIVE_PORT="$port" \
    OPENXTERM_LIVE_AUTH_FAILURE=1 \
    cargo test --locked --test live_ssh -- --ignored --test-threads=1 "$@"
