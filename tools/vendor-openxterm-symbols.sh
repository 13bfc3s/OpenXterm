#!/usr/bin/env bash

# Generate the OFL-compliant fixed-width symbol fallback used by OpenXterm.
# Run this file; do not source it.
if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    printf 'Do not source this script. Run it with:\n  bash %q\n' "${BASH_SOURCE[0]}" >&2
    return 2
fi

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKTREE="${1:-$(cd "$SCRIPT_DIR/.." && pwd)}"
FONT_DIR="$WORKTREE/assets/fonts"
ARCHIVE_URL="https://github.com/cormullion/juliamono/releases/download/v0.062/JuliaMono-ttf.tar.gz"
TMP="$(mktemp -d /tmp/hermes-verify-fonttools-XXXXXX)"

cleanup() {
    rm -rf -- "$TMP"
}
trap cleanup EXIT INT TERM

if [[ ! -d "$WORKTREE" ]]; then
    printf 'Worktree not found: %s\n' "$WORKTREE" >&2
    exit 1
fi

printf 'Temporary directory: %s\n' "$TMP"
printf 'Creating isolated Python environment...\n'
python3 -m venv "$TMP/venv"
"$TMP/venv/bin/python" -m pip install --quiet fonttools==4.59.2

printf 'Downloading JuliaMono v0.062...\n'
curl -fL --retry 3 --retry-delay 2 \
    -o "$TMP/JuliaMono-ttf.tar.gz" \
    "$ARCHIVE_URL"

printf 'Extracting source font and license...\n'
tar -xzf "$TMP/JuliaMono-ttf.tar.gz" \
    -C "$TMP" \
    JuliaMono-Regular.ttf \
    LICENSE

cat >"$TMP/subset.py" <<'PY'
from fontTools import subset
from fontTools.ttLib import TTFont
import sys

source, destination = sys.argv[1:]
font = TTFont(source)

options = subset.Options()
options.name_IDs = ["*"]
options.name_legacy = True
options.name_languages = ["*"]

unicodes = set()
for start, end in [
    (0x2500, 0x257F),  # Box Drawing
    (0x2580, 0x259F),  # Block Elements
    (0x25A0, 0x25FF),  # Geometric Shapes
    (0x2800, 0x28FF),  # Braille Patterns
    (0xE0A0, 0xE0D7),  # Powerline symbols
    (0xE200, 0xE2A9),  # Additional private-use symbols
]:
    unicodes.update(range(start, end + 1))

subsetter = subset.Subsetter(options=options)
subsetter.populate(unicodes=unicodes)
subsetter.subset(font)

# egui scales JuliaMono's 1200-unit advance slightly narrower than its bundled
# Hack terminal face. A 1215-unit advance aligns both faces to the same cell
# width, preventing cumulative cursor/selection drift across long rows.
target_advance = 1215
for glyph, (_, left_side_bearing) in font["hmtx"].metrics.items():
    font["hmtx"].metrics[glyph] = (target_advance, left_side_bearing)
font["hhea"].advanceWidthMax = target_advance
font["OS/2"].xAvgCharWidth = target_advance

# JuliaMono declares a Reserved Font Name under the SIL OFL. Rename the
# modified subset so it can be redistributed with OpenXterm.
names = {
    1: "OpenXterm Symbols",
    2: "Regular",
    3: "OpenXterm Symbols Regular 0.062",
    4: "OpenXterm Symbols Regular",
    6: "OpenXtermSymbols-Regular",
    16: "OpenXterm Symbols",
    17: "Regular",
}

for record in font["name"].names:
    replacement = names.get(record.nameID)
    if replacement is not None:
        record.string = replacement.encode(record.getEncoding())

font.save(destination)
PY

mkdir -p "$FONT_DIR"

printf 'Generating renamed fixed-width subset...\n'
"$TMP/venv/bin/python" "$TMP/subset.py" \
    "$TMP/JuliaMono-Regular.ttf" \
    "$FONT_DIR/OpenXtermSymbols-Regular.ttf"

tr -d '\r' < "$TMP/LICENSE" \
    > "$FONT_DIR/OpenXtermSymbols-LICENSE.txt"
chmod 0644 "$FONT_DIR/OpenXtermSymbols-LICENSE.txt"

printf '\nGenerated assets:\n'
stat \
    "$FONT_DIR/OpenXtermSymbols-Regular.ttf" \
    "$FONT_DIR/OpenXtermSymbols-LICENSE.txt"

if command -v fc-query >/dev/null 2>&1; then
    printf '\nEmbedded font identity:\n'
    fc-query --format 'family=%{family}\nstyle=%{style}\nspacing=%{spacing}\n' \
        "$FONT_DIR/OpenXtermSymbols-Regular.ttf"
fi

printf '\nDone. Temporary files were removed.\n'
