#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
ARCH=${OPENXTERM_DEB_ARCH:-amd64}
RUST_TARGET=x86_64-unknown-linux-gnu
if [[ "$ARCH" != "amd64" ]]; then
  printf 'Unsupported Debian architecture %q; OpenXterm packages require amd64.\n' \
    "$ARCH" >&2
  exit 2
fi
OUT_DIR=${OPENXTERM_PACKAGE_OUT_DIR:-$REPO_ROOT/dist}
BUILD_TARGET_DIR=${CARGO_TARGET_DIR:-$REPO_ROOT/target}
STAGE_DIR="$OUT_DIR/openxterm-deb"
ARTIFACT="$OUT_DIR/openxterm_${VERSION}_${ARCH}.deb"
CHECKSUM="$ARTIFACT.sha256"

cd "$REPO_ROOT"
mkdir -p "$OUT_DIR"
rm -rf "$STAGE_DIR" "$ARTIFACT" "$CHECKSUM"

cargo build --locked --release --target "$RUST_TARGET"

install -Dm755 "$BUILD_TARGET_DIR/$RUST_TARGET/release/openxterm" "$STAGE_DIR/usr/bin/openxterm"
bash "$REPO_ROOT/packaging/verify-x86_64.sh" "$STAGE_DIR/usr/bin/openxterm"
install -Dm644 "$REPO_ROOT/packaging/share/openxterm.desktop" \
  "$STAGE_DIR/usr/share/applications/openxterm.desktop"
# The desktop entry's Icon=openxterm, every size of it.
(cd "$REPO_ROOT/assets/icons" && find hicolor -type f) | while read -r icon; do
  install -Dm644 "$REPO_ROOT/assets/icons/$icon" "$STAGE_DIR/usr/share/icons/$icon"
done
install -Dm644 "$REPO_ROOT/LICENSE" \
  "$STAGE_DIR/usr/share/doc/openxterm/copyright"
install -Dm644 "$REPO_ROOT/assets/fonts/OpenXtermSymbols-LICENSE.txt" \
  "$STAGE_DIR/usr/share/doc/openxterm/OpenXtermSymbols-LICENSE.txt"
install -Dm644 "$REPO_ROOT/assets/fonts/Geist-LICENSE.txt" \
  "$STAGE_DIR/usr/share/doc/openxterm/Geist-LICENSE.txt"
# Fonts egui compiles into the binary, under their own licenses.
for license in "$REPO_ROOT"/assets/licenses/egui-fonts/*.txt; do
  install -Dm644 "$license" "$STAGE_DIR/usr/share/doc/openxterm/egui-fonts/$(basename "$license")"
done
install -Dm644 "$REPO_ROOT/CHANGELOG.md" \
  "$STAGE_DIR/usr/share/doc/openxterm/changelog"

# The GUI backends are loaded with dlopen by winit and glutin, so they are
# absent from DT_NEEDED: the binary starts fine without them and only fails
# when a window is opened. `openxterm --version` therefore cannot prove they
# are present, which is why they are declared from this list rather than
# discovered by running anything.
#
# Both the X11 and the Wayland backends are required. Either one alone works at
# runtime, but which is available is the user's business, not the package's.
DLOPENED_SONAMES=(
  libEGL.so.1
  libGL.so.1
  libX11.so.6
  libX11-xcb.so.1
  libwayland-client.so.0
  libwayland-egl.so.1
  libxkbcommon.so.0
  # Ships in its own package, separate from libxkbcommon.so.0, and winit
  # loads it on every X11 session. Without it the process does not degrade,
  # it *panics on startup* -- xkbcommon_dl::x11::xkbcommon_x11_handle,
  # "Library libxkbcommon-x11.so could not be loaded." Found by running the
  # binary on a machine that had libxkbcommon0 and not this.
  libxkbcommon-x11.so.0
  # winit's X11 backend loads these two as well. Without libXcursor the
  # window never opens: "winit EventLoopError: the requested operation is not
  # supported by Winit". Found by tools/install-smoke.sh on a clean
  # debian:trixie, where nothing else had pulled them in; libXi is mapped
  # by the running window for its input.
  libXcursor.so.1
  libXi.so.6
)

# Resolve each soname to the package that ships it, rather than hardcoding
# package names. A name nobody verified is how a Depends line comes to be
# wrong: the previous one claimed `libc6, openssh-client` and omitted every
# library above.
resolve_package() {
  local soname=$1 path package
  for path in "/usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH 2>/dev/null || echo x86_64-linux-gnu)/$soname" \
              "/usr/lib/$soname" "/lib/$soname"; do
    package=$(dpkg-query -S "$path" 2>/dev/null | cut -d: -f1 | head -1)
    if [[ -n "$package" ]]; then
      printf '%s\n' "$package"
      return 0
    fi
  done
  return 1
}

REQUIRED_SONAMES=("${DLOPENED_SONAMES[@]}")
# Everything the linker recorded, so a new direct dependency is picked up
# without anyone remembering to add it here.
while read -r soname; do
  [[ -n "$soname" ]] && REQUIRED_SONAMES+=("$soname")
done < <(readelf -d "$STAGE_DIR/usr/bin/openxterm" \
  | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p' \
  | grep -v '^ld-linux')

DEPENDS_PACKAGES=()
UNRESOLVED=()
for soname in "${REQUIRED_SONAMES[@]}"; do
  if package=$(resolve_package "$soname"); then
    DEPENDS_PACKAGES+=("$package")
  else
    UNRESOLVED+=("$soname")
  fi
done

if (( ${#UNRESOLVED[@]} > 0 )); then
  printf 'Cannot resolve a package for: %s\n' "${UNRESOLVED[*]}" >&2
  printf 'Install the library so dpkg can name its package, rather than\n' >&2
  printf 'guessing: a wrong Depends line ships a package that cannot run.\n' >&2
  exit 1
fi

# openssh-client is a program dependency, not a library one: ssh, sftp and
# ssh-keyscan are executed by name.
DEPENDS_PACKAGES+=(openssh-client)
DEPENDS=$(printf '%s\n' "${DEPENDS_PACKAGES[@]}" | sort -u | paste -sd, - | sed 's/,/, /g')
printf 'Derived Depends: %s\n' "$DEPENDS"

mkdir -p "$STAGE_DIR/DEBIAN"
cat > "$STAGE_DIR/DEBIAN/control" <<CONTROL
Package: openxterm
Version: $VERSION
Section: net
Priority: optional
Architecture: $ARCH
Depends: $DEPENDS
Maintainer: OpenXterm contributors <https://github.com/13bfc3s/OpenXterm>
Homepage: https://github.com/13bfc3s/OpenXterm
Description: Linux-native terminal and remote-access suite
 Terminal multiplexing, SSH session management, SFTP browsing,
 tunnels, serial consoles, and network tools in one native window.
CONTROL

dpkg-deb --build --root-owner-group "$STAGE_DIR" "$ARTIFACT"
# The bare file name, as the tarball's does: a checksum file naming the build
# machine's path fails `sha256sum -c` everywhere it is downloaded to.
(cd "$OUT_DIR" && sha256sum "$(basename "$ARTIFACT")") > "$CHECKSUM"

printf 'Created %s\n' "$ARTIFACT"
