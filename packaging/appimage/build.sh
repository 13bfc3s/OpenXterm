#!/usr/bin/env bash
set -euo pipefail

# Build the x86_64 AppImage: one file that runs on any glibc 2.39+ desktop.
#
#   packaging/appimage/build.sh
#
# Writes dist/OpenXterm-<version>-x86_64.AppImage and its .sha256. Needs
# mksquashfs (squashfs-tools), curl and readelf. Built in the same
# ubuntu:24.04 container as the other packages, from the same binary.
#
# The AppImage is the runtime (a small static ELF that mounts what follows it)
# with a squashfs of the AppDir appended. No appimagetool: that is only
# published as a moving `continuous` build, while the runtime has dated
# releases that can be pinned by digest, below. The GUI libraries are not
# bundled: the window loads the desktop's own EGL, Wayland and X11 libraries,
# as it does from the tarball, and a bundled libGL would not match the host's
# driver.

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
ARCH=${OPENXTERM_APPIMAGE_ARCH:-x86_64}
RUST_TARGET=x86_64-unknown-linux-gnu
if [[ "$ARCH" != "x86_64" ]]; then
  printf 'Unsupported AppImage architecture %q; OpenXterm packages require x86_64.\n' \
    "$ARCH" >&2
  exit 2
fi
command -v mksquashfs >/dev/null || {
  printf 'mksquashfs is not installed (Debian/Ubuntu: apt install squashfs-tools).\n' >&2
  exit 2
}

# AppImage/type2-runtime release 20251108. Changing it means changing both.
RUNTIME_RELEASE=20251108
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_RELEASE/runtime-x86_64"

OUT_DIR=${OPENXTERM_PACKAGE_OUT_DIR:-$REPO_ROOT/dist}
BUILD_TARGET_DIR=${CARGO_TARGET_DIR:-$REPO_ROOT/target}
CACHE_DIR=${OPENXTERM_BUILD_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/openxterm-build}
APPDIR="$OUT_DIR/openxterm-appimage/OpenXterm.AppDir"
ARTIFACT="$OUT_DIR/OpenXterm-${VERSION}-${ARCH}.AppImage"
CHECKSUM="$ARTIFACT.sha256"

# A runtime is used only once its digest matches, whether it came from
# OPENXTERM_APPIMAGE_RUNTIME, the cache, or the download just made.
runtime=${OPENXTERM_APPIMAGE_RUNTIME:-$CACHE_DIR/appimage-runtime-$RUNTIME_RELEASE-x86_64}
if [[ ! -f "$runtime" ]]; then
  mkdir -p "$(dirname "$runtime")"
  curl --proto '=https' --tlsv1.2 -fsSL "$RUNTIME_URL" -o "$runtime.part"
  mv "$runtime.part" "$runtime"
fi
if [[ "$(sha256sum "$runtime" | cut -d' ' -f1)" != "$RUNTIME_SHA256" ]]; then
  printf 'AppImage runtime %s does not match the pinned digest %s.\n' "$runtime" "$RUNTIME_SHA256" >&2
  exit 1
fi

cd "$REPO_ROOT"
mkdir -p "$OUT_DIR"
rm -rf "$OUT_DIR/openxterm-appimage" "$ARTIFACT" "$CHECKSUM"

cargo build --locked --release --target "$RUST_TARGET"

install -Dm755 "$BUILD_TARGET_DIR/$RUST_TARGET/release/openxterm" "$APPDIR/usr/bin/openxterm"
bash "$REPO_ROOT/packaging/verify-x86_64.sh" "$APPDIR/usr/bin/openxterm"
(cd "$REPO_ROOT/assets/icons" && find hicolor -type f) | while read -r icon; do
  install -Dm644 "$REPO_ROOT/assets/icons/$icon" "$APPDIR/usr/share/icons/$icon"
done
install -Dm644 "$REPO_ROOT/packaging/share/openxterm.desktop" \
  "$APPDIR/usr/share/applications/openxterm.desktop"
install -Dm644 "$REPO_ROOT/LICENSE" "$APPDIR/usr/share/doc/openxterm/copyright"
install -Dm644 "$REPO_ROOT/assets/fonts/OpenXtermSymbols-LICENSE.txt" \
  "$APPDIR/usr/share/doc/openxterm/OpenXtermSymbols-LICENSE.txt"
install -Dm644 "$REPO_ROOT/assets/fonts/Geist-LICENSE.txt" \
  "$APPDIR/usr/share/doc/openxterm/Geist-LICENSE.txt"
for license in "$REPO_ROOT"/assets/licenses/egui-fonts/*.txt; do
  install -Dm644 "$license" "$APPDIR/usr/share/doc/openxterm/egui-fonts/$(basename "$license")"
done

# The AppImage layout: the desktop entry and its icon at the top, .DirIcon for
# file managers, and AppRun as the entry point. Relative links, so the AppDir
# means the same wherever the runtime mounts it.
ln -s usr/share/applications/openxterm.desktop "$APPDIR/openxterm.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/openxterm.svg "$APPDIR/openxterm.svg"
ln -s usr/share/icons/hicolor/256x256/apps/openxterm.png "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
exec "$here/usr/bin/openxterm" "$@"
APPRUN
chmod 755 "$APPDIR/AppRun"

# Timestamps from the commit, so two builds of one commit match.
epoch=${SOURCE_DATE_EPOCH:-$(git -C "$REPO_ROOT" log -1 --format=%ct 2>/dev/null || date +%s)}
mksquashfs "$APPDIR" "$OUT_DIR/openxterm-appimage/fs.squashfs" \
  -root-owned -noappend -quiet -no-progress -comp zstd -mkfs-time "$epoch" -all-time "$epoch"
cat "$runtime" "$OUT_DIR/openxterm-appimage/fs.squashfs" > "$ARTIFACT"
chmod 755 "$ARTIFACT"
rm -rf "$OUT_DIR/openxterm-appimage"
(cd "$OUT_DIR" && sha256sum "$(basename "$ARTIFACT")") > "$CHECKSUM"

printf 'Created %s\n' "$ARTIFACT"
