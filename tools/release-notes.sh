#!/usr/bin/env bash

# Print the CHANGELOG section for one released version.
#
# The release workflow used to inline this as
#   awk '/^## Unreleased/{flag=1; next} /^## /{flag=0} flag' CHANGELOG.md
# which only terminates if a second `## ` heading exists. CHANGELOG.md had
# exactly one, so every tagged release would have shipped the entire 53 KB file
# as its notes, and no release would have recorded what actually went into it.
#
# Extracting by version rather than by "Unreleased" also makes the changelog a
# release gate: tagging v1.2.3 with no `## 1.2.3` section fails here instead of
# publishing something misleading.
set -euo pipefail

if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    printf 'Do not source this script. Run it with:\n  bash %q <version>\n' "${BASH_SOURCE[0]}" >&2
    return 2
fi

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
CHANGELOG=${OPENXTERM_CHANGELOG:-$REPO_ROOT/CHANGELOG.md}

if [[ $# -ne 1 || -z "$1" ]]; then
    printf 'usage: %q <version>\n' "${BASH_SOURCE[0]}" >&2
    exit 2
fi
# A leading `v` is accepted so the workflow can hand over a tag name directly.
VERSION=${1#v}

if [[ ! -f "$CHANGELOG" ]]; then
    printf 'No changelog at %q.\n' "$CHANGELOG" >&2
    exit 1
fi

# Stops at the next `## ` heading, or at end of file. Matching the version as
# its own field keeps `## 0.1.0` from also matching `## 0.1.0-rc1`.
NOTES=$(awk -v want="$VERSION" '
    /^## /{
        heading = $2
        flag = (heading == want)
        next
    }
    flag { print }
' "$CHANGELOG")

# Trim leading and trailing blank lines.
NOTES=$(printf '%s' "$NOTES" | sed -e '/./,$!d' -e :a -e '/^\n*$/{$d;N;ba' -e '}')

if [[ -z "$NOTES" ]]; then
    printf 'CHANGELOG.md has no entries under a "## %s" heading.\n' "$VERSION" >&2
    printf 'Move the Unreleased entries under that heading before tagging.\n' >&2
    exit 1
fi

printf '%s\n' "$NOTES"
