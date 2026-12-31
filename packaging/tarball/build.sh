#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
TARGET_TRIPLE=${OPENXTERM_PACKAGE_TARGET:-linux-x86_64}
RUST_TARGET=x86_64-unknown-linux-gnu
if [[ "$TARGET_TRIPLE" != "linux-x86_64" ]]; then
  printf 'Unsupported package target %q; OpenXterm releases require linux-x86_64.\n' \
    "$TARGET_TRIPLE" >&2
  exit 2
fi
OUT_DIR=${OPENXTERM_PACKAGE_OUT_DIR:-$REPO_ROOT/dist}
BUILD_TARGET_DIR=${CARGO_TARGET_DIR:-$REPO_ROOT/target}
STAGE_DIR="$OUT_DIR/openxterm"
ARTIFACT_NAME="openxterm-$VERSION-$TARGET_TRIPLE.tar.gz"
ARTIFACT="$OUT_DIR/$ARTIFACT_NAME"
CHECKSUM="$ARTIFACT.sha256"

cd "$REPO_ROOT"
mkdir -p "$OUT_DIR"
rm -rf "$STAGE_DIR" "$ARTIFACT" "$CHECKSUM"

cargo build --locked --release --target "$RUST_TARGET"

install -Dm755 "$BUILD_TARGET_DIR/$RUST_TARGET/release/openxterm" "$STAGE_DIR/bin/openxterm"
bash "$REPO_ROOT/packaging/verify-x86_64.sh" "$STAGE_DIR/bin/openxterm"
install -Dm644 "$REPO_ROOT/packaging/tarball/INSTALL.md" "$STAGE_DIR/INSTALL.md"
install -Dm644 "$REPO_ROOT/README.md" "$STAGE_DIR/README.md"
install -Dm644 "$REPO_ROOT/LICENSE" "$STAGE_DIR/LICENSE"
install -Dm644 "$REPO_ROOT/assets/fonts/OpenXtermSymbols-LICENSE.txt" \
  "$STAGE_DIR/LICENSES/OpenXtermSymbols-LICENSE.txt"
install -Dm644 "$REPO_ROOT/assets/fonts/Geist-LICENSE.txt" \
  "$STAGE_DIR/LICENSES/Geist-LICENSE.txt"
# Fonts egui compiles into the binary, under their own licenses.
for license in "$REPO_ROOT"/assets/licenses/egui-fonts/*.txt; do
  install -Dm644 "$license" "$STAGE_DIR/LICENSES/egui-fonts/$(basename "$license")"
done
install -Dm644 "$REPO_ROOT/packaging/share/openxterm.desktop" "$STAGE_DIR/share/applications/openxterm.desktop"
# The icon set the desktop entry's Icon=openxterm names, every size of it.
(cd "$REPO_ROOT/assets/icons" && find hicolor -type f) | while read -r icon; do
  install -Dm644 "$REPO_ROOT/assets/icons/$icon" "$STAGE_DIR/share/icons/$icon"
done
printf '%s\n' "$VERSION" > "$STAGE_DIR/VERSION"
# The installer travels inside the tarball, so the copy that updates an
# installation later is one that arrived verified. A copy also sits beside the
# tarball for a first install, which has nothing verified to start from.
install -Dm755 "$REPO_ROOT/packaging/install.sh" "$STAGE_DIR/install.sh"
install -Dm755 "$REPO_ROOT/packaging/install.sh" "$OUT_DIR/install.sh"

(
  cd "$OUT_DIR"
  tar -czf "$ARTIFACT_NAME" openxterm
  sha256sum "$ARTIFACT_NAME" > "$ARTIFACT_NAME.sha256"
)

printf 'Created %s\n' "$ARTIFACT"
printf 'Created %s\n' "$CHECKSUM"
