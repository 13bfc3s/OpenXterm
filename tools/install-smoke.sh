#!/usr/bin/env bash

# Install, upgrade, downgrade, remove and launch the built packages on clean
# machines.
#
#   tools/install-smoke.sh                 # ubuntu:24.04, debian:trixie, fedora:44
#   tools/install-smoke.sh debian:trixie   # one image
#
# Uses the artifacts in dist/ (tools/build-release-in-container.sh makes
# them). Each image starts fresh and is thrown away; nothing is pushed. In
# each it checks that:
#
#   - apt installs the .deb, resolving every Depends, and `openxterm
#     --version` runs;
#   - the desktop entry validates and the docs are in place;
#   - an upgrade from an older build, a downgrade back to it, and an upgrade
#     again all work;
#   - `apt remove` leaves nothing in /usr/bin or /usr/share/applications;
#   - the tarball, extracted, runs, and install.sh installs it for an
#     ordinary user, reports it current, and uninstalls it;
#   - the GUI opens a window under Xvfb and ends on SIGTERM without a panic.
#
# A fedora or opensuse image tests the .rpm and the AppImage instead: dnf or
# zypper installs the .rpm, resolving every Requires; the desktop entry
# validates; the installed GUI and the AppImage's both open a window; and
# removal leaves nothing behind.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
ENGINE=${OPENXTERM_CONTAINER:-$(command -v docker || command -v podman || true)}
IMAGES=("$@")
[[ ${#IMAGES[@]} -gt 0 ]] || IMAGES=(ubuntu:24.04 debian:trixie fedora:44)
DEB="openxterm_${VERSION}_amd64.deb"
TARBALL="openxterm-$VERSION-linux-x86_64.tar.gz"
RPM="openxterm-$VERSION-1.x86_64.rpm"
APPIMAGE="OpenXterm-$VERSION-x86_64.AppImage"
needed=("$DEB" "$TARBALL")
for image in "${IMAGES[@]}"; do
    case "$image" in fedora*|opensuse*) needed+=("$RPM" "$APPIMAGE") ;; esac
done
for artifact in "${needed[@]}"; do
    [[ -f "$REPO_ROOT/dist/$artifact" ]] || {
        printf 'dist/%s is missing: run tools/build-release-in-container.sh first.\n' "$artifact" >&2
        exit 2
    }
done

# install.sh accepts only a release signed by the OpenXterm release key. With
# that signature in dist/ (tools/sign-release.sh --out dist), the shipped
# installer is tested as is. Without it, as in CI and on any machine without
# the key, the release is signed here with a throwaway key and installed with
# the shipped installer re-keyed to match: everything but the key itself is
# exercised.
release_dir=$(mktemp -d)
trap 'rm -rf -- "$release_dir"' EXIT
cp -- "$REPO_ROOT/dist/$TARBALL" "$REPO_ROOT/dist/$TARBALL.sha256" "$release_dir/"
if [[ -f "$REPO_ROOT/dist/SHA256SUMS.asc" ]]; then
    cp -- "$REPO_ROOT/dist/SHA256SUMS" "$REPO_ROOT/dist/SHA256SUMS.asc" "$release_dir/"
    cp -- "$REPO_ROOT/packaging/install.sh" "$release_dir/install.sh"
    printf 'Using the release signature in dist/ and the shipped installer.\n'
else
    gnupg_home="$release_dir/gnupg"
    mkdir -m 700 "$gnupg_home"
    gpg --homedir "$gnupg_home" --batch --quiet --passphrase '' \
        --quick-generate-key "install smoke test <smoke@example.invalid>" ed25519 sign 1d
    fingerprint=$(gpg --homedir "$gnupg_home" --batch --with-colons --list-keys |
        sed -n 's/^fpr:*\([0-9A-F]*\):*$/\1/p' | head -1)
    gpg --homedir "$gnupg_home" --batch --armor --export "$fingerprint" > "$release_dir/key.asc"
    (cd "$release_dir" && sha256sum "$TARBALL" > SHA256SUMS)
    gpg --homedir "$gnupg_home" --batch --yes --local-user "$fingerprint" --armor \
        --detach-sign --output "$release_dir/SHA256SUMS.asc" "$release_dir/SHA256SUMS"
    awk -v fpr="$fingerprint" -v keyfile="$release_dir/key.asc" '
        BEGIN { while ((getline line < keyfile) > 0) key = key (key == "" ? "" : "\n") line }
        /^# BEGIN RELEASE KEY/ { print; print "RELEASE_KEY_FINGERPRINT=" fpr; print "RELEASE_KEY=\047" key "\047"; skip = 1; next }
        /^# END RELEASE KEY/ { skip = 0 }
        !skip' "$REPO_ROOT/packaging/install.sh" > "$release_dir/install.sh"
    rm -rf -- "$gnupg_home" "$release_dir/key.asc"
    printf 'No release signature in dist/: signed with a throwaway key (%s) for this test.\n' "$fingerprint"
fi
chmod -R a+rX "$release_dir"

# The .rpm and the AppImage on an RPM distribution. No upgrade test: making an
# older .rpm needs rpmbuild in the image, and the version logic is rpm's own.
rpm_checks='
step() { printf "\n==> %s\n" "$*"; }
if command -v dnf >/dev/null; then
    pkg_install() { dnf install -y -q "$@" >/dev/null; }
    pkg_remove() { dnf remove -y -q "$@" >/dev/null; }
else
    pkg_install() { zypper --non-interactive --quiet install --allow-unsigned-rpm "$@" >/dev/null; }
    pkg_remove() { zypper --non-interactive --quiet remove "$@" >/dev/null; }
fi

step "install the .rpm (the package manager resolves Requires)"
pkg_install "/dist/$RPM"
openxterm --version
rpm -q openxterm

step "desktop entry, icons and license"
pkg_install desktop-file-utils
desktop-file-validate /usr/share/applications/openxterm.desktop
test -s /usr/share/icons/hicolor/scalable/apps/openxterm.svg
test -s /usr/share/icons/hicolor/48x48/apps/openxterm.png
test -s /usr/share/licenses/openxterm/LICENSE
echo "desktop entry valid; icons and license present"

step "AppImage --version (extracted: a container has no FUSE)"
cp "/dist/$APPIMAGE" /tmp/app.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 /tmp/app.AppImage --version | head -1 | grep -qx "OpenXterm $VERSION"
echo "AppImage runs"

step "launch both GUIs under Xvfb"
pkg_install xorg-x11-server-Xvfb xdpyinfo xwininfo
export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run DISPLAY=:77
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 &
for _ in $(seq 1 40); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.25; done
xdpyinfo >/dev/null 2>&1 || { echo "the Xvfb display never answered"; exit 1; }
launch() {
    "$@" >/tmp/gui.log 2>&1 &
    pid=$!
    found=
    for _ in $(seq 1 40); do
        if xwininfo -root -children 2>/dev/null | grep -q "\"OpenXterm\""; then found=1; break; fi
        kill -0 $pid 2>/dev/null || break
        sleep 0.5
    done
    kill -TERM $pid 2>/dev/null || true
    for _ in $(seq 1 20); do kill -0 $pid 2>/dev/null || break; sleep 0.25; done
    if kill -0 $pid 2>/dev/null; then echo "did not end on SIGTERM"; kill -9 $pid; exit 1; fi
    if [ -z "$found" ]; then echo "no OpenXterm window appeared"; cat /tmp/gui.log; exit 1; fi
    if grep -q panicked /tmp/gui.log; then cat /tmp/gui.log; exit 1; fi
    echo "$1: window appeared; ended on SIGTERM"
    # The window must be gone before the next launch looks for one.
    for _ in $(seq 1 20); do xwininfo -root -children 2>/dev/null | grep -q "\"OpenXterm\"" || break; sleep 0.25; done
}
launch openxterm
APPIMAGE_EXTRACT_AND_RUN=1 launch /tmp/app.AppImage

step "remove leaves nothing behind"
pkg_remove openxterm
test ! -e /usr/bin/openxterm
test ! -e /usr/share/applications/openxterm.desktop
test ! -e /usr/share/icons/hicolor/scalable/apps/openxterm.svg
test ! -e /usr/share/licenses/openxterm/LICENSE
echo "removed cleanly"

printf "\nall install checks passed on %s\n" "$(. /etc/os-release && echo "$PRETTY_NAME")"
'

failed=0
for image in "${IMAGES[@]}"; do
    printf '\n######## %s\n' "$image"
    case "$image" in
        fedora*|opensuse*)
            if ! "$ENGINE" run --rm -v "$REPO_ROOT/dist:/dist:ro" \
                -e RPM="$RPM" -e APPIMAGE="$APPIMAGE" -e VERSION="$VERSION" \
                "$image" bash -euo pipefail -c "$rpm_checks"; then
                printf '\nFAILED on %s\n' "$image"
                failed=1
            fi
            continue
            ;;
    esac
    if ! "$ENGINE" run --rm -v "$REPO_ROOT/dist:/dist:ro" -v "$release_dir:/release:ro" \
        -e DEB="$DEB" -e TARBALL="$TARBALL" -e VERSION="$VERSION" \
        "$image" bash -euo pipefail -c '
export DEBIAN_FRONTEND=noninteractive
step() { printf "\n==> %s\n" "$*"; }
apt-get update -qq

step "install the .deb (apt resolves Depends)"
apt-get install -y -qq "/dist/$DEB" >/dev/null
openxterm --version
dpkg -s openxterm | grep -E "^(Status|Version):"

step "desktop entry and docs"
apt-get install -y -qq --no-install-recommends desktop-file-utils >/dev/null
desktop-file-validate /usr/share/applications/openxterm.desktop
# In the package, always; installed, unless the image tells dpkg to skip
# /usr/share/doc (the minimised ubuntu image does, which a real install does
# not).
# The listing is read whole first: `dpkg-deb -c | grep -q` fails under
# pipefail whenever grep exits before dpkg-deb has finished writing.
contents=$(dpkg-deb -c "/dist/$DEB")
for doc in copyright changelog; do
    grep -q "usr/share/doc/openxterm/$doc\$" <<<"$contents"
    if ! grep -qs "path-exclude=/usr/share/doc" /etc/dpkg/dpkg.cfg.d/*; then
        test -s "/usr/share/doc/openxterm/$doc"
    fi
done
test -s /usr/share/icons/hicolor/scalable/apps/openxterm.svg
test -s /usr/share/icons/hicolor/48x48/apps/openxterm.png
echo "desktop entry valid; icon, copyright and changelog present"

step "upgrade, downgrade, upgrade"
# An "older" build: the same package with a lower version.
dpkg-deb -R "/dist/$DEB" /tmp/old
sed -i "s/^Version: .*/Version: ${VERSION}~old/" /tmp/old/DEBIAN/control
dpkg-deb -b --root-owner-group /tmp/old /tmp/old.deb >/dev/null
apt-get install -y -qq --allow-downgrades /tmp/old.deb >/dev/null
test "$(dpkg-query -W -f="\${Version}" openxterm)" = "${VERSION}~old"
apt-get install -y -qq "/dist/$DEB" >/dev/null
test "$(dpkg-query -W -f="\${Version}" openxterm)" = "$VERSION"
apt-get install -y -qq --allow-downgrades /tmp/old.deb >/dev/null
test "$(dpkg-query -W -f="\${Version}" openxterm)" = "${VERSION}~old"
apt-get install -y -qq "/dist/$DEB" >/dev/null
test "$(dpkg-query -W -f="\${Version}" openxterm)" = "$VERSION"
openxterm --version
echo "upgrade and downgrade both work"

step "launch the GUI under Xvfb"
apt-get install -y -qq --no-install-recommends xvfb xauth x11-utils >/dev/null
export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
# Launch only once the display answers: xvfb-run can return before Xvfb
# accepts connections, and winit then reports the operation unsupported.
xvfb-run -a -s "-screen 0 1280x800x24" bash -c "
    for _ in \$(seq 1 40); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.25; done
    xdpyinfo >/dev/null 2>&1 || { echo \"the Xvfb display never answered\"; exit 1; }
    openxterm >/tmp/gui.log 2>&1 &
    pid=\$!
    found=
    for _ in \$(seq 1 40); do
        if xwininfo -root -children 2>/dev/null | grep -q \"\\\"OpenXterm\\\"\"; then found=1; break; fi
        kill -0 \$pid 2>/dev/null || break
        sleep 0.5
    done
    kill -TERM \$pid 2>/dev/null || true
    for _ in \$(seq 1 20); do kill -0 \$pid 2>/dev/null || break; sleep 0.25; done
    if kill -0 \$pid 2>/dev/null; then echo \"did not end on SIGTERM\"; kill -9 \$pid; exit 1; fi
    if [ -z \"\$found\" ]; then echo \"no OpenXterm window appeared\"; cat /tmp/gui.log; exit 1; fi
    if grep -q panicked /tmp/gui.log; then cat /tmp/gui.log; exit 1; fi
    echo \"window appeared; ended on SIGTERM\"
"

step "remove leaves nothing behind"
apt-get remove -y -qq openxterm >/dev/null
test ! -e /usr/bin/openxterm
test ! -e /usr/share/applications/openxterm.desktop
test ! -e /usr/share/icons/hicolor/scalable/apps/openxterm.svg
test ! -e /usr/share/icons/hicolor/48x48/apps/openxterm.png
apt-get purge -y -qq openxterm >/dev/null 2>&1 || true
test ! -e /usr/share/doc/openxterm/copyright
echo "removed cleanly"

step "tarball"
mkdir -p /tmp/tar && tar -xzf "/dist/$TARBALL" -C /tmp/tar
/tmp/tar/openxterm/bin/openxterm --version

step "install.sh: per-user install, check, uninstall"
# install.sh verifies the release signature with gpg.
apt-get install -y -qq --no-install-recommends gnupg >/dev/null
useradd -m tester
runuser -u tester -- bash /release/install.sh --from-dir /release | tee /tmp/installer.log
grep -q "checksum and signature (key [0-9A-F]\{40\}) verified" /tmp/installer.log
test "$(runuser -u tester -- /home/tester/.local/bin/openxterm --version | head -1)" = "OpenXterm $VERSION"
# Built from a known commit: the release build sees the git data of the checkout.
runuser -u tester -- /home/tester/.local/bin/openxterm --version | sed -n 2p | grep -Eq "^commit [0-9a-f]{12}"
grep -Eq "^commit=[0-9a-f]{12}" /home/tester/.local/share/openxterm/install-manifest
test -s /home/tester/.local/share/icons/hicolor/scalable/apps/openxterm.svg
test -s /home/tester/.local/share/icons/hicolor/48x48/apps/openxterm.png
grep -qx "Exec=/home/tester/.local/bin/openxterm" /home/tester/.local/share/applications/openxterm.desktop
runuser -u tester -- bash /home/tester/.local/share/openxterm/install.sh --from-dir /release --check
runuser -u tester -- bash /home/tester/.local/share/openxterm/install.sh --uninstall
test ! -e /home/tester/.local/bin/openxterm
echo "install.sh installed, checked and removed it"

printf "\nall install checks passed on %s\n" "$(. /etc/os-release && echo "$PRETTY_NAME")"
'; then
        printf '\nFAILED on %s\n' "$image"
        failed=1
    fi
done
exit $failed
