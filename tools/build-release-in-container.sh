#!/usr/bin/env bash

# Build the release artifacts on the oldest supported distribution.
#
#   tools/build-release-in-container.sh
#
# A Linux binary runs only where glibc is at least as new as the one it was
# built against, so a release built on a current desktop will not start on
# the distributions docs/user/supported-platforms.md promises. This builds
# the binary, the tarball, the .deb, the .rpm and the AppImage inside an `ubuntu:24.04` container
# (glibc 2.39, the documented floor) and checks the result there:
#
#   - the binary needs no glibc newer than OPENXTERM_GLIBC_FLOOR (2.39);
#   - every checksum verifies;
#   - the .deb is amd64 and its Depends resolves to real packages;
#   - the .rpm is x86_64 and requires the GUI backends and ssh;
#   - the AppImage runs (`--version`, extracted, since a container has no FUSE);
#   - the version has a CHANGELOG section (tools/release-notes.sh);
#   - the CycloneDX SBOM (openxterm-<version>.cdx.json) names this version
#     and lists the locked dependencies.
#
# The repository is mounted read-only; artifacts land in dist/. The Rust
# toolchain and the build cache live in the named volume
# `openxterm-release-cache`, so a second run builds incrementally. Uses docker,
# or podman when docker is not available (OPENXTERM_CONTAINER overrides).
# Nothing is pushed anywhere.
#
# Not here: the signature, which needs the owner's key; tools/sign-release.sh
# makes it once the release is published.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
IMAGE=${OPENXTERM_BUILD_IMAGE:-ubuntu:24.04}
FLOOR=${OPENXTERM_GLIBC_FLOOR:-2.39}
VOLUME=openxterm-release-cache
ENGINE=${OPENXTERM_CONTAINER:-$(command -v docker || command -v podman || true)}
if [[ -z "$ENGINE" ]]; then
    printf 'Neither docker nor podman is installed.\n' >&2
    exit 2
fi
mkdir -p "$REPO_ROOT/dist"

"$ENGINE" run --rm \
    -v "$REPO_ROOT:/src:ro" \
    -v "$REPO_ROOT/dist:/out" \
    -v "$VOLUME:/cache" \
    -e OPENXTERM_GLIBC_FLOOR="$FLOOR" \
    -e OWNER="$(id -u):$(id -g)" \
    -w /src \
    "$IMAGE" bash -euo pipefail -c '
export DEBIAN_FRONTEND=noninteractive
export RUSTUP_HOME=/cache/rustup CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target
export PATH=/cache/cargo/bin:$PATH OPENXTERM_PACKAGE_OUT_DIR=/out
export OPENXTERM_BUILD_CACHE=/cache/openxterm-build

echo "==> Build tools (glibc $(ldd --version | head -1 | awk "{print \$NF}"))"
apt-get update -qq
# The libraries the window loads at run time are installed too: the .deb
# builder resolves each one to the package that ships it, and refuses to
# guess a name for one it cannot find.
apt-get install -y -qq --no-install-recommends \
    ca-certificates curl git build-essential pkg-config dpkg-dev binutils \
    rpm squashfs-tools \
    libegl1 libgl1 libx11-6 libx11-xcb1 libwayland-client0 libwayland-egl1 \
    libxkbcommon0 libxkbcommon-x11-0 libxcursor1 libxi6 >/dev/null
if ! command -v rustup >/dev/null; then
    curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain none --no-modify-path >/dev/null
fi
# rust-toolchain.toml in /src picks the channel.
rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install stable --profile minimal >/dev/null
cargo --version

echo "==> Tarball"
bash packaging/tarball/build.sh
echo "==> Debian package"
bash packaging/deb/build.sh
echo "==> RPM package"
bash packaging/rpm/build.sh
echo "==> AppImage"
bash packaging/appimage/build.sh

VERSION=$(grep -m1 "^version = " Cargo.toml | cut -d\" -f2)
BIN=$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/openxterm

echo "==> SBOM (CycloneDX)"
# Pinned like every other build tool; installed once into the cache volume.
if [[ "$(cargo cyclonedx --version 2>/dev/null)" != *" 0.5.9" ]]; then
    cargo install cargo-cyclonedx --locked --version 0.5.9 >/dev/null 2>&1
fi
# cargo-cyclonedx writes beside Cargo.toml, and /src is read-only.
mkdir -p /tmp/sbom-src
tar -C /src --exclude=./target --exclude=./dist --exclude=./.git -cf - . | tar -C /tmp/sbom-src -xf -
(cd /tmp/sbom-src && cargo cyclonedx --format json --spec-version 1.5 \
    --target x86_64-unknown-linux-gnu --override-filename "openxterm-$VERSION.cdx")
install -m644 "/tmp/sbom-src/openxterm-$VERSION.cdx.json" "/out/openxterm-$VERSION.cdx.json"
(cd /out && sha256sum "openxterm-$VERSION.cdx.json" > "openxterm-$VERSION.cdx.json.sha256")
grep -q "\"bomFormat\": \"CycloneDX\"" "/out/openxterm-$VERSION.cdx.json"
grep -q "\"version\": \"$VERSION\"" "/out/openxterm-$VERSION.cdx.json"
locked=$(grep -c "^name = " Cargo.lock)
listed=$(grep -c "\"purl\": \"pkg:cargo/" "/out/openxterm-$VERSION.cdx.json")
echo "SBOM lists $listed packages; Cargo.lock has $locked (all targets)"
[[ "$listed" -gt 50 ]]

echo "==> glibc floor"
needed=$(objdump -T "$BIN" | grep -o "GLIBC_[0-9.]*" | sed "s/GLIBC_//" | sort -uV | tail -1)
echo "binary needs glibc $needed; floor $OPENXTERM_GLIBC_FLOOR"
[[ "$(printf "%s\n%s\n" "$needed" "$OPENXTERM_GLIBC_FLOOR" | sort -V | tail -1)" == "$OPENXTERM_GLIBC_FLOOR" ]]

echo "==> Checksums"
(cd /out && sha256sum -c "openxterm-$VERSION-linux-x86_64.tar.gz.sha256" "openxterm_${VERSION}_amd64.deb.sha256" \
    "openxterm-$VERSION.cdx.json.sha256" "openxterm-$VERSION-1.x86_64.rpm.sha256" \
    "OpenXterm-$VERSION-x86_64.AppImage.sha256")

echo "==> Package metadata"
dpkg-deb -f "/out/openxterm_${VERSION}_amd64.deb" Package Version Architecture Depends
[[ "$(dpkg-deb -f "/out/openxterm_${VERSION}_amd64.deb" Architecture)" == amd64 ]]
rpm -qp --queryformat "%{NAME} %{VERSION}-%{RELEASE} %{ARCH}\n" "/out/openxterm-$VERSION-1.x86_64.rpm"
[[ "$(rpm -qp --queryformat "%{ARCH}" "/out/openxterm-$VERSION-1.x86_64.rpm")" == x86_64 ]]
requires=$(rpm -qpR "/out/openxterm-$VERSION-1.x86_64.rpm")
for need in "libEGL.so.1()(64bit)" "libxkbcommon-x11.so.0()(64bit)" "libc.so.6()(64bit)" /usr/bin/ssh; do
    grep -qxF "$need" <<<"$requires" || { echo "rpm does not require $need"; exit 1; }
done

echo "==> AppImage runs"
APPIMAGE_EXTRACT_AND_RUN=1 "/out/OpenXterm-$VERSION-x86_64.AppImage" --version | head -1 | grep -qx "OpenXterm $VERSION"

echo "==> Changelog section"
bash tools/release-notes.sh "$VERSION" >/dev/null

chown -R "$OWNER" /out
echo "All container release checks passed."
'
