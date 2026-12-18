#!/usr/bin/env bash

# Rehearse a release end to end, publishing nothing.
#
#   tools/rehearse-release.sh            # use the artifacts already in dist/
#   tools/rehearse-release.sh --build    # build them first (tools/build-release-in-container.sh)
#
# Run it before tagging. It does what the tag, `tools/sign-release.sh` and a
# user's `install.sh` do, against stand-ins:
#
#   1. signs SHA256SUMS over dist/ with tools/sign-release.sh --from-dir
#      --dry-run, using a throwaway key made for this run (never the release
#      key; nothing asks for a passphrase);
#   2. serves the files over HTTPS on 127.0.0.1 the way GitHub's release URLs
#      behave: /releases/latest redirects to /releases/tag/vX, and each
#      download redirects once more, to an object store;
#   3. runs the release's own install.sh, changed only in its base URL and in
#      the pinned key (the throwaway one), in a throwaway HOME: install,
#      --check, a second install that finds it up to date, the installed
#      binary's --version, uninstall; then confirms a release without its
#      signature is refused.
#
# Everything lives in one temporary directory, removed on exit. Needs gpg,
# openssl, python3 and curl.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
DIST="$REPO_ROOT/dist"

die() { printf 'rehearse-release: %s\n' "$*" >&2; exit 1; }
step() { printf '==> %s\n' "$*"; }

if [[ "${1:-}" == --build ]]; then
    "$SCRIPT_DIR/build-release-in-container.sh"
elif [[ $# -gt 0 ]]; then
    die "usage: tools/rehearse-release.sh [--build]"
fi
for tool in gpg openssl python3 curl; do
    command -v "$tool" >/dev/null || die "$tool is not installed"
done

# The version being released is the one in Cargo.toml; dist/ keeps earlier
# builds beside it, so the tarball is picked by that version rather than
# expected to be the only one there.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$REPO_ROOT/Cargo.toml" | head -1)
[[ -n "$version" ]] || die "no version in Cargo.toml"
[[ -f "$DIST/openxterm-$version-linux-x86_64.tar.gz" ]] ||
    die "dist/ has no openxterm-$version-linux-x86_64.tar.gz (run with --build)"
tag="v$version"
[[ -f "$DIST/install.sh" ]] || die "dist/ has no install.sh (run with --build)"

work=$(mktemp -d /tmp/oxrehearse.XXXXXX)
server=""
cleanup() {
    [[ -n "$server" ]] && kill "$server" 2>/dev/null || true
    rm -rf -- "$work"
}
trap cleanup EXIT
mkdir -m 700 "$work/gnupg" "$work/serve" "$work/home" "$work/signed" "$work/tmp"

step "Throwaway signing key"
export GNUPGHOME="$work/gnupg"
gpg --batch --quiet --passphrase '' --quick-gen-key \
    "OpenXterm rehearsal <rehearsal@example.invalid>" ed25519 sign 1y 2>/dev/null
fingerprint=$(gpg --batch --with-colons --list-keys 2>/dev/null | awk -F: '$1 == "fpr" { print $10; exit }')
gpg --batch --armor --export "$fingerprint" > "$work/key.asc"

step "Signing $tag (sign-release.sh --from-dir --dry-run)"
OPENXTERM_SIGNING_PUBLIC_KEY="$work/key.asc" OPENXTERM_SIGNING_FINGERPRINT="$fingerprint" \
    "$SCRIPT_DIR/sign-release.sh" "$tag" --from-dir "$DIST" --out "$work/signed" --dry-run

step "Serving the release over HTTPS on 127.0.0.1"
for file in "$DIST"/openxterm-"$version"-linux-x86_64.tar.gz* "$DIST"/openxterm_"$version"_amd64.deb* \
    "$DIST"/openxterm-"$version".cdx.json* "$DIST/install.sh" "$work/signed/SHA256SUMS" \
    "$work/signed/SHA256SUMS.asc"; do
    [[ -f "$file" ]] && cp -- "$file" "$work/serve/"
done
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$work/tls.key" -out "$work/tls.crt" -days 1 \
    -subj "/CN=127.0.0.1" -addext "subjectAltName=IP:127.0.0.1" 2>/dev/null
cat > "$work/server.py" <<'PY'
import http.server, os, ssl, sys
root, cert, key, port_file, tag = sys.argv[1:6]
base = "/13bfc3s/OpenXterm/releases"
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass
    def reply(self, code, location=None, body=b""):
        self.send_response(code)
        if location:
            self.send_header("Location", location)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        host = "https://127.0.0.1:%d" % self.server.server_port
        if self.path == base + "/latest":
            return self.reply(302, host + base + "/tag/" + tag)
        download = base + "/download/" + tag + "/"
        if self.path.startswith(download):
            return self.reply(302, host + "/objects/" + self.path[len(download):])
        path = os.path.join(root, os.path.basename(self.path))
        if self.path.startswith("/objects/") and os.path.isfile(path):
            return self.reply(200, body=open(path, "rb").read())
        self.reply(404)
server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(cert, key)
server.socket = context.wrap_socket(server.socket, server_side=True)
open(port_file, "w").write(str(server.server_port))
server.serve_forever()
PY
python3 -I "$work/server.py" "$work/serve" "$work/tls.crt" "$work/tls.key" "$work/port" "$tag" &
server=$!
for _ in $(seq 1 50); do [[ -s "$work/port" ]] && break; sleep 0.1; done
[[ -s "$work/port" ]] || die "the local release server did not start"
port=$(cat "$work/port")

step "The release's install.sh, pointed at it and pinned to the throwaway key"
python3 -I - "$work/serve/install.sh" "$work/install.sh" "$work/key.asc" "$fingerprint" "$port" <<'PY'
import sys
source, target, key, fingerprint, port = sys.argv[1:]
text = open(source).read()
start, end = text.index("# BEGIN RELEASE KEY"), text.index("# END RELEASE KEY")
block = "# BEGIN RELEASE KEY\nRELEASE_KEY_FINGERPRINT=%s\nRELEASE_KEY='%s'\n" % (
    fingerprint, open(key).read().strip())
text = text[:start] + block + text[end:]
url = 'RELEASES="https://github.com/$REPOSITORY/releases"'
assert text.count(url) == 1, "install.sh no longer names its release URL as expected"
text = text.replace(url, 'RELEASES="https://127.0.0.1:%s/$REPOSITORY/releases"' % port)
open(target, "w").write(text)
PY
installer() {
    env -i HOME="$work/home" PATH=/usr/bin:/bin TMPDIR="$work/tmp" CURL_CA_BUNDLE="$work/tls.crt" \
        bash "$work/install.sh" "$@"
}

step "Install"
installer
reported=$(env -i HOME="$work/home" "$work/home/.local/bin/openxterm" --version | head -1)
[[ "$reported" == "OpenXterm $version" ]] || die "the installed binary reports '$reported', not $version"
printf '%s\n' "$reported"

step "--check, and installing again"
installer --check
installer | grep -q "already installed" || die "a second install did not find $version installed"

step "Uninstall"
installer --uninstall >/dev/null
[[ ! -e "$work/home/.local/bin/openxterm" ]] || die "uninstall left the binary in place"

step "A release without its signature is refused"
mv "$work/serve/SHA256SUMS.asc" "$work/asc.hold"
if installer >/dev/null 2>&1; then
    die "an unsigned release was installed"
fi
[[ ! -e "$work/home/.local/bin/openxterm" ]] || die "an unsigned release left a binary behind"

printf 'Rehearsal of %s passed: signed, served, installed, checked, uninstalled; unsigned refused.\n' "$tag"
