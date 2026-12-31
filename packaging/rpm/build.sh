#!/usr/bin/env bash
set -euo pipefail

# Build the x86_64 RPM for Fedora, RHEL-compatible and openSUSE systems.
#
#   packaging/rpm/build.sh
#
# Writes dist/openxterm-<version>-1.x86_64.rpm and its .sha256. Needs
# rpmbuild (the `rpm` package on Debian and Ubuntu) and readelf. The release
# builds it in the same ubuntu:24.04 container as the tarball and the .deb
# (tools/build-release-in-container.sh), so one binary, built on the glibc
# floor, ships in every package.
#
# Requires are written as sonames and a file path rather than package names,
# because package names differ between Fedora and openSUSE while
# `libEGL.so.1()(64bit)` and `/usr/bin/ssh` mean the same thing on both.

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
ARCH=${OPENXTERM_RPM_ARCH:-x86_64}
RUST_TARGET=x86_64-unknown-linux-gnu
if [[ "$ARCH" != "x86_64" ]]; then
  printf 'Unsupported RPM architecture %q; OpenXterm packages require x86_64.\n' \
    "$ARCH" >&2
  exit 2
fi
command -v rpmbuild >/dev/null || {
  printf 'rpmbuild is not installed (Debian/Ubuntu: apt install rpm).\n' >&2
  exit 2
}
OUT_DIR=${OPENXTERM_PACKAGE_OUT_DIR:-$REPO_ROOT/dist}
BUILD_TARGET_DIR=${CARGO_TARGET_DIR:-$REPO_ROOT/target}
TOP_DIR="$OUT_DIR/openxterm-rpm"
STAGE_DIR="$TOP_DIR/root"
ARTIFACT="$OUT_DIR/openxterm-${VERSION}-1.${ARCH}.rpm"
CHECKSUM="$ARTIFACT.sha256"

cd "$REPO_ROOT"
mkdir -p "$OUT_DIR"
rm -rf "$TOP_DIR" "$ARTIFACT" "$CHECKSUM"

cargo build --locked --release --target "$RUST_TARGET"

install -Dm755 "$BUILD_TARGET_DIR/$RUST_TARGET/release/openxterm" "$STAGE_DIR/usr/bin/openxterm"
bash "$REPO_ROOT/packaging/verify-x86_64.sh" "$STAGE_DIR/usr/bin/openxterm"
install -Dm644 "$REPO_ROOT/packaging/share/openxterm.desktop" \
  "$STAGE_DIR/usr/share/applications/openxterm.desktop"
(cd "$REPO_ROOT/assets/icons" && find hicolor -type f) | while read -r icon; do
  install -Dm644 "$REPO_ROOT/assets/icons/$icon" "$STAGE_DIR/usr/share/icons/$icon"
done
install -Dm644 "$REPO_ROOT/LICENSE" "$STAGE_DIR/usr/share/licenses/openxterm/LICENSE"
install -Dm644 "$REPO_ROOT/assets/fonts/OpenXtermSymbols-LICENSE.txt" \
  "$STAGE_DIR/usr/share/licenses/openxterm/OpenXtermSymbols-LICENSE.txt"
install -Dm644 "$REPO_ROOT/assets/fonts/Geist-LICENSE.txt" \
  "$STAGE_DIR/usr/share/licenses/openxterm/Geist-LICENSE.txt"
for license in "$REPO_ROOT"/assets/licenses/egui-fonts/*.txt; do
  install -Dm644 "$license" "$STAGE_DIR/usr/share/licenses/openxterm/egui-fonts/$(basename "$license")"
done
install -Dm644 "$REPO_ROOT/CHANGELOG.md" "$STAGE_DIR/usr/share/doc/openxterm/CHANGELOG.md"

# The same dlopened GUI backends packaging/deb/build.sh declares, for the same
# reason: they are absent from DT_NEEDED, so nothing discovers them, and a
# missing one fails only when the window opens.
DLOPENED_SONAMES=(
  libEGL.so.1
  libGL.so.1
  libX11.so.6
  libX11-xcb.so.1
  libwayland-client.so.0
  libwayland-egl.so.1
  libxkbcommon.so.0
  libxkbcommon-x11.so.0
  libXcursor.so.1
  libXi.so.6
)
REQUIRES=()
for soname in "${DLOPENED_SONAMES[@]}"; do
  REQUIRES+=("${soname}()(64bit)")
done
# Everything the linker recorded, so a new direct dependency is picked up
# without anyone remembering to add it here. rpmbuild's own dependency
# generator is off (AutoReqProv: no) because on a Debian build host it is not
# guaranteed to be installed; this reads the same DT_NEEDED entries.
while read -r soname; do
  [[ -n "$soname" ]] && REQUIRES+=("${soname}()(64bit)")
done < <(readelf -d "$STAGE_DIR/usr/bin/openxterm" \
  | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p' \
  | grep -v '^ld-linux')
# ssh, sftp and ssh-keyscan are executed by name. Fedora and openSUSE ship
# them in differently named packages; both provide the path.
REQUIRES+=(/usr/bin/ssh /usr/bin/sftp)
REQUIRES_LINES=$(printf 'Requires: %s\n' "${REQUIRES[@]}" | sort -u)
printf 'Derived Requires:\n%s\n' "$REQUIRES_LINES"

# The changelog date is the commit's, not the build's, so two builds of one
# commit produce the same spec.
CHANGELOG_DATE=$(git -C "$REPO_ROOT" log -1 --format=%cd --date=format:'%a %b %d %Y' 2>/dev/null \
  || date -u '+%a %b %d %Y')

mkdir -p "$TOP_DIR/SPECS"
cat > "$TOP_DIR/SPECS/openxterm.spec" <<SPEC
Name:           openxterm
Version:        $VERSION
Release:        1
Summary:        Linux-native terminal and remote-access suite
License:        MIT
URL:            https://github.com/13bfc3s/OpenXterm
BuildArch:      $ARCH
AutoReqProv:    no
Provides:       openxterm = $VERSION-1
$REQUIRES_LINES

%global _build_id_links none
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
Terminal multiplexing, SSH session management, SFTP browsing,
tunnels, serial consoles, and network tools in one native window.

%install
cp -a "$STAGE_DIR/." "%{buildroot}/"

%files
/usr/bin/openxterm
/usr/share/applications/openxterm.desktop
/usr/share/icons/hicolor/*/apps/openxterm*
%license /usr/share/licenses/openxterm
%doc /usr/share/doc/openxterm

%changelog
* $CHANGELOG_DATE OpenXterm contributors - $VERSION-1
- See /usr/share/doc/openxterm/CHANGELOG.md
SPEC

rpmbuild -bb \
  --define "_topdir $TOP_DIR" \
  --define "_rpmdir $TOP_DIR/RPMS" \
  --define "_build_name_fmt %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
  "$TOP_DIR/SPECS/openxterm.spec"
mv "$TOP_DIR/RPMS/openxterm-${VERSION}-1.${ARCH}.rpm" "$ARTIFACT"
rm -rf "$TOP_DIR"
(cd "$OUT_DIR" && sha256sum "$(basename "$ARTIFACT")") > "$CHECKSUM"

printf 'Created %s\n' "$ARTIFACT"
