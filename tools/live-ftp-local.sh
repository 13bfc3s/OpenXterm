#!/usr/bin/env bash

# Run the live FTP/FTPS tests against a disposable vsftpd in a container.
#
#   tools/live-ftp-local.sh               # every live FTP test
#   tools/live-ftp-local.sh cancel        # tests whose names match
#   tools/live-ftp-local.sh --serve       # just the server, until stopped
#
# Nothing here touches a real server or your own trust store:
#
#   - A throwaway CA and a server certificate for 127.0.0.1 are generated in
#     a private temporary directory. The tests trust that CA through
#     OPENXTERM_FTP_CA_FILE, which adds to the system store for that process
#     only; a second, untrusted certificate is served on another port so the
#     refusal path is exercised too.
#   - vsftpd runs in `ubuntu:24.04` (an image built here as
#     `openxterm-test-ftpd`, never pushed) with a user `tester` whose password
#     is random for this run, on free ports bound to 127.0.0.1 only:
#       explicit FTPS (AUTH TLS, also plain FTP), implicit FTPS, and an
#       explicit FTPS listener with the untrusted certificate.
#     vsftpd's own defaults stay on, `require_ssl_reuse` included: real
#     servers insist the data channel resume the control channel's TLS
#     session, and the client has to cope.
#
# The container and the temporary directory are removed on exit, pass or fail.
# Uses docker, or podman when docker is missing (OPENXTERM_CONTAINER picks).
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
ENGINE=${OPENXTERM_CONTAINER:-$(command -v docker || command -v podman || true)}
IMAGE=openxterm-test-ftpd
[[ -n "$ENGINE" ]] || { printf 'Neither docker nor podman is installed.\n' >&2; exit 2; }
command -v openssl >/dev/null || { printf 'openssl is not installed.\n' >&2; exit 2; }

work=$(mktemp -d /tmp/oxftpd.XXXXXX)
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
 && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends vsftpd \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -s /bin/bash tester \
 && mkdir -p /var/run/vsftpd/empty
RUN printf '%s\n' \
    '#!/bin/sh' \
    'set -e' \
    'echo "tester:$(cat /setup/password)" | chpasswd' \
    'install -d -m700 /etc/ssl/private' \
    'install -d -m755 /etc/ssl/certs' \
    'install -m600 /setup/server.key /etc/ssl/private/ftp.key' \
    'install -m644 /setup/server.crt /etc/ssl/certs/ftp.crt' \
    'install -m600 /setup/rogue.key /etc/ssl/private/rogue.key' \
    'install -m644 /setup/rogue.crt /etc/ssl/certs/rogue.crt' \
    'for conf in explicit implicit rogue; do install -m600 -o root /setup/$conf.conf /etc/vsftpd-$conf.conf; done' \
    'vsftpd /etc/vsftpd-explicit.conf &' \
    'vsftpd /etc/vsftpd-implicit.conf &' \
    'vsftpd /etc/vsftpd-rogue.conf &' \
    'wait' > /start.sh \
 && chmod +x /start.sh
CMD ["/start.sh"]
DOCKERFILE

printf '==> Certificates and configuration in %s\n' "$work"
mkdir -m700 "$work/setup"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=OpenXterm test CA" \
    -keyout "$work/ca.key" -out "$work/ca.crt" 2>/dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=127.0.0.1" \
    -keyout "$work/setup/server.key" -out "$work/server.csr" 2>/dev/null
printf 'subjectAltName=IP:127.0.0.1,DNS:localhost\n' > "$work/san.ext"
openssl x509 -req -in "$work/server.csr" -CA "$work/ca.crt" -CAkey "$work/ca.key" \
    -CAcreateserial -days 1 -extfile "$work/san.ext" -out "$work/setup/server.crt" 2>/dev/null
# Self-signed, trusted by nobody: what an untrusted server looks like.
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=127.0.0.1" \
    -addext "subjectAltName=IP:127.0.0.1" \
    -keyout "$work/setup/rogue.key" -out "$work/setup/rogue.crt" 2>/dev/null
openssl rand -hex 16 > "$work/setup/password"

free_port() { python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'; }
explicit=$(free_port); implicit=$(free_port); rogue=$(free_port)
# vsftpd refuses a config file that root does not own, and these are
# mounted from here, so the container installs root-owned copies first.
# Passive data ports: a block of ten free ones, the same inside and out.
# Every port in the block is checked, all held at once, not just the first:
# with several CI runners on one machine a neighbour often sits inside it.
free_block() { python3 -c '
import random, socket
for _ in range(200):
    base = random.randrange(20000, 60000 - 10)
    held = []
    try:
        for port in range(base, base + 10):
            s = socket.socket()
            s.bind(("127.0.0.1", port))
            held.append(s)
    except OSError:
        continue
    finally:
        for s in held:
            s.close()
    print(base)
    break
else:
    raise SystemExit("no free block of ten ports")
'; }
pasv_min=$(free_block)
pasv_max=$((pasv_min + 9))

common() { # common LISTEN_PORT CERT KEY
    cat <<CONF
listen=YES
listen_port=$1
anonymous_enable=NO
local_enable=YES
write_enable=YES
local_umask=022
chroot_local_user=NO
seccomp_sandbox=NO
pasv_enable=YES
pasv_address=127.0.0.1
pasv_min_port=$pasv_min
pasv_max_port=$pasv_max
ssl_enable=YES
rsa_cert_file=$2
rsa_private_key_file=$3
allow_anon_ssl=NO
force_local_logins_ssl=NO
force_local_data_ssl=NO
secure_chroot_dir=/var/run/vsftpd/empty
pam_service_name=vsftpd
utf8_filesystem=YES
CONF
}
common "$explicit" /etc/ssl/certs/ftp.crt /etc/ssl/private/ftp.key > "$work/setup/explicit.conf"
{ common "$implicit" /etc/ssl/certs/ftp.crt /etc/ssl/private/ftp.key; echo "implicit_ssl=YES"; } \
    > "$work/setup/implicit.conf"
common "$rogue" /etc/ssl/certs/rogue.crt /etc/ssl/private/rogue.key > "$work/setup/rogue.conf"
chmod -R a+rX "$work/setup"

printf '==> vsftpd: explicit %s, implicit %s, untrusted certificate %s\n' "$explicit" "$implicit" "$rogue"
publish=(-p "127.0.0.1:$explicit:$explicit" -p "127.0.0.1:$implicit:$implicit" -p "127.0.0.1:$rogue:$rogue")
publish+=(-p "127.0.0.1:$pasv_min-$pasv_max:$pasv_min-$pasv_max")
# --init: a real init as PID 1 reaps the session processes vsftpd leaves
# behind. With a vsftpd listener as PID 1 they were reparented to it, and it
# stopped serving once a session was killed mid-transfer.
container=$("$ENGINE" run -d --init "${publish[@]}" -v "$work/setup:/setup:ro" "$IMAGE")

# A failed `exec 3<>/dev/tcp/...` would end this non-interactive shell, so
# the banner is read by a one-line probe instead.
banner_ok() {
    python3 -c 'import socket,sys
s=socket.create_connection(("127.0.0.1",int(sys.argv[1])),timeout=2)
sys.exit(0 if s.recv(64).startswith(b"220") else 1)' "$1" 2>/dev/null
}
ready=""
for _ in $(seq 1 50); do
    if banner_ok "$explicit"; then
        ready=1
        break
    fi
    sleep 0.2
done
[[ -n "$ready" ]] || [[ -n "${OPENXTERM_FTP_DEBUG:-}" ]] || { "$ENGINE" logs "$container" >&2 || true; printf 'vsftpd never answered\n' >&2; exit 1; }
printf '==> Ready\n'

export OPENXTERM_LIVE_FTP_HOST=127.0.0.1
export OPENXTERM_LIVE_FTP_PORT="$explicit"
export OPENXTERM_LIVE_FTP_IMPLICIT_PORT="$implicit"
export OPENXTERM_LIVE_FTP_ROGUE_PORT="$rogue"
export OPENXTERM_LIVE_FTP_USER=tester
export OPENXTERM_LIVE_FTP_PASSWORD_FILE="$work/setup/password"
export OPENXTERM_LIVE_FTP_CONTAINER="$container"
export OPENXTERM_LIVE_FTP_ENGINE="$ENGINE"
export OPENXTERM_FTP_CA_FILE="$work/ca.crt"

if [[ "${1:-}" == --serve ]]; then
    {
        for name in OPENXTERM_LIVE_FTP_HOST OPENXTERM_LIVE_FTP_PORT OPENXTERM_LIVE_FTP_IMPLICIT_PORT \
            OPENXTERM_LIVE_FTP_ROGUE_PORT OPENXTERM_LIVE_FTP_USER OPENXTERM_LIVE_FTP_PASSWORD_FILE \
            OPENXTERM_LIVE_FTP_CONTAINER OPENXTERM_LIVE_FTP_ENGINE OPENXTERM_FTP_CA_FILE; do
            printf 'export %s=%q\n' "$name" "${!name}"
        done
    } > "$work/env"
    printf '==> Serving; environment in %s (stop with Ctrl+C)\n' "$work/env"
    while :; do sleep 3600 & wait $!; done
fi

cd "$REPO_ROOT"
cargo test --locked --test live_ftp -- --ignored --test-threads=1 "$@"
