#!/usr/bin/env bash

# Every check a release must pass, run locally, with one summary at the end.
#
#   tools/release-check.sh              checks only: format, lint, tests,
#                                       performance budgets, dependency
#                                       policy, secret scan
#   tools/release-check.sh --quick      the same without the tests: what the
#                                       pre-push hook runs (tools/git-hooks)
#   tools/release-check.sh --artifacts  also the changelog section, the
#                                       tarball, deb, rpm, AppImage, an SBOM, SHA256SUMS
#                                       and, given a key, its signature
#
# The release workflow runs the same gates on GitHub, but a release must not
# depend on paid hosted runners being available: this is the command that
# decides whether a commit is releasable. Every check runs even after one
# fails, so one pass shows everything to fix.
#
# Signing: SHA256SUMS is signed with the release key pinned in
# packaging/signing-key.fingerprint when its secret half is in this machine's
# keyring (gpg asks for the passphrase), and the signature is then verified
# against packaging/signing-key.asc alone, as install.sh verifies it. Another
# key can be named with OPENXTERM_SIGNING_KEY or --sign KEYID, but only the
# release key's signature passes. Published releases are signed with
# tools/sign-release.sh instead; verification is in
# docs/development/release-process.md. The release key's expiry is checked
# too: a warning within 90 days, a failure once expired.
#
# Tools beyond the Rust toolchain:
#   cargo-deny       cargo install cargo-deny --locked
#   cargo-cyclonedx  cargo install cargo-cyclonedx --locked   (--artifacts)
#   gitleaks         https://github.com/gitleaks/gitleaks/releases
#   gpg              distribution package                     (signing)
# A missing tool fails its check rather than skipping it.
set -uo pipefail

if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    printf 'Do not source this script. Run it with:\n  bash %q\n' "${BASH_SOURCE[0]}" >&2
    return 2
fi

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
VERSION=$(grep -m1 '^version = ' "$REPO_ROOT/Cargo.toml" | cut -d'"' -f2)
OUT_DIR=${OPENXTERM_PACKAGE_OUT_DIR:-$REPO_ROOT/dist}
RELEASE_KEY_FILE="$REPO_ROOT/packaging/signing-key.asc"
RELEASE_FINGERPRINT=$(tr -d ' \n' < "$REPO_ROOT/packaging/signing-key.fingerprint")
SIGNING_KEY=${OPENXTERM_SIGNING_KEY:-}
ARTIFACTS=0
QUICK=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --artifacts) ARTIFACTS=1 ;;
        --quick) QUICK=1 ;;
        --sign)
            [[ $# -ge 2 && -n "$2" ]] || { printf -- '--sign needs a key id\n' >&2; exit 2; }
            SIGNING_KEY=$2
            shift
            ;;
        -h | --help)
            sed -n '3,34p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            printf 'unknown argument %q (try --help)\n' "$1" >&2
            exit 2
            ;;
    esac
    shift
done

if [[ $QUICK -eq 1 && $ARTIFACTS -eq 1 ]]; then
    printf -- '--quick and --artifacts do not combine\n' >&2
    exit 2
fi

cd "$REPO_ROOT" || exit 2
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/openxterm-release-check.XXXXXX")
declare -a NAMES=() RESULTS=()
FAILED=0

# run NAME COMMAND...: run one check, log its output, record the verdict.
run() {
    local name=$1
    shift
    local log="$LOG_DIR/${#NAMES[@]}.log"
    printf '\n==> %s\n' "$name"
    if "$@" >"$log" 2>&1; then
        RESULTS+=("pass")
        tail -n 3 "$log"
    else
        RESULTS+=("FAIL")
        FAILED=1
        tail -n 25 "$log"
    fi
    NAMES+=("$name")
}

# missing NAME TOOL HINT: record a check that cannot run.
missing() {
    printf '\n==> %s\n%s is not installed: %s\n' "$1" "$2" "$3"
    NAMES+=("$1")
    RESULTS+=("FAIL (no $2)")
    FAILED=1
}

have() { command -v "$1" >/dev/null 2>&1; }

run "Format" cargo fmt --all -- --check
run "Lint" cargo clippy --locked --all-targets -- -D warnings
if [[ $QUICK -eq 0 ]]; then
    run "Tests" cargo test --locked
    # Release mode, as users run it; see docs/performance/performance-budgets.md.
    run "Performance budgets" cargo run --release --locked --example perf_budgets
fi

if have cargo-deny; then
    # Advisories, licenses, banned crates and crate sources, by deny.toml.
    run "Dependency policy" cargo deny --locked check
else
    missing "Dependency policy" cargo-deny "cargo install cargo-deny --locked"
fi

if have gitleaks; then
    # The whole history, not just the tree: a secret removed in a later
    # commit is still published by every clone.
    run "Secret scan" gitleaks git --no-banner --redact "$REPO_ROOT"
else
    missing "Secret scan" gitleaks "https://github.com/gitleaks/gitleaks/releases"
fi

if [[ $QUICK -eq 0 ]]; then
    # The pinned release key must be valid for as long as releases are made
    # with it: install.sh refuses signatures by an expired key.
    if have gpg; then
        release_key_validity() {
            local expires now days
            expires=$(gpg --batch --with-colons --show-keys "$RELEASE_KEY_FILE" |
                awk -F: '$1 == "pub" { print $7; exit }')
            [[ -n "$expires" ]] || { echo "release key $RELEASE_FINGERPRINT does not expire"; return 0; }
            now=$(date +%s)
            days=$(( (expires - now) / 86400 ))
            if (( expires <= now )); then
                echo "release key $RELEASE_FINGERPRINT expired on $(date -d "@$expires" +%F)"
                echo "extend it (gpg --quick-set-expire $RELEASE_FINGERPRINT 2y), re-export packaging/signing-key.asc and install.sh's RELEASE KEY block"
                return 1
            fi
            if (( days < 90 )); then
                echo "WARNING: release key $RELEASE_FINGERPRINT expires in $days days ($(date -d "@$expires" +%F)); extend it before the next release"
            else
                echo "release key $RELEASE_FINGERPRINT valid until $(date -d "@$expires" +%F) ($days days)"
            fi
        }
        run "Release key validity" release_key_validity
    else
        missing "Release key validity" gpg "install gnupg"
    fi
fi

if [[ $ARTIFACTS -eq 1 ]]; then
    run "Changelog section for $VERSION" bash tools/release-notes.sh "$VERSION"
    run "Tarball" bash packaging/tarball/build.sh
    # The oldest glibc the release may need: a binary built on a newer
    # distribution than the documented floor will not start on the older
    # ones (docs/user/supported-platforms.md). Build releases on the floor.
    glibc_floor() {
        local floor=${OPENXTERM_GLIBC_FLOOR:-2.39} needed
        needed=$(objdump -T target/release/openxterm | grep -o 'GLIBC_[0-9.]*' |
            sed 's/GLIBC_//' | sort -uV | tail -1)
        printf 'binary needs glibc %s; documented floor %s\n' "$needed" "$floor"
        [[ "$(printf '%s\n%s\n' "$needed" "$floor" | sort -V | tail -1)" == "$floor" ]]
    }
    run "glibc floor" glibc_floor
    if have dpkg-deb; then
        run "Debian package" bash packaging/deb/build.sh
    else
        missing "Debian package" dpkg-deb "install dpkg-dev"
    fi
    if have rpmbuild; then
        run "RPM package" bash packaging/rpm/build.sh
    else
        missing "RPM package" rpmbuild "install rpm"
    fi
    if have mksquashfs; then
        run "AppImage" bash packaging/appimage/build.sh
    else
        missing "AppImage" mksquashfs "install squashfs-tools"
    fi
    if have cargo-cyclonedx; then
        sbom() {
            cargo cyclonedx --format json --spec-version 1.5 \
                --target x86_64-unknown-linux-gnu --override-filename "openxterm-$VERSION.cdx" &&
                install -Dm644 "openxterm-$VERSION.cdx.json" "$OUT_DIR/openxterm-$VERSION.cdx.json" &&
                rm -f "openxterm-$VERSION.cdx.json"
        }
        run "SBOM (CycloneDX)" sbom
    else
        missing "SBOM (CycloneDX)" cargo-cyclonedx "cargo install cargo-cyclonedx --locked"
    fi
    sums() {
        (
            cd "$OUT_DIR" &&
                shopt -s nullglob &&
                files=(openxterm-"$VERSION"-*.tar.gz openxterm_"$VERSION"_*.deb openxterm-"$VERSION"-1.*.rpm \
                    OpenXterm-"$VERSION"-*.AppImage openxterm-"$VERSION".cdx.json) &&
                [[ ${#files[@]} -gt 0 ]] &&
                sha256sum -- "${files[@]}" >SHA256SUMS &&
                cat SHA256SUMS
        )
    }
    run "SHA256SUMS" sums
    # The release key by default, when its secret half is here.
    if [[ -z "$SIGNING_KEY" ]] && have gpg &&
        gpg --batch --list-secret-keys "$RELEASE_FINGERPRINT" >/dev/null 2>&1; then
        SIGNING_KEY=$RELEASE_FINGERPRINT
    fi
    if [[ -n "$SIGNING_KEY" ]]; then
        if have gpg; then
            sign() {
                local keyring status signer
                rm -f "$OUT_DIR/SHA256SUMS.asc" &&
                    gpg --yes --local-user "$SIGNING_KEY" --armor --detach-sign \
                        --output "$OUT_DIR/SHA256SUMS.asc" "$OUT_DIR/SHA256SUMS" || return 1
                # Verified as install.sh verifies it: against the published
                # release key and nothing else in any keyring.
                keyring=$(mktemp -d) && chmod 700 "$keyring" || return 1
                gpg --homedir "$keyring" --batch --quiet --import "$RELEASE_KEY_FILE"
                status=$(gpg --homedir "$keyring" --batch --status-fd 1 \
                    --verify "$OUT_DIR/SHA256SUMS.asc" "$OUT_DIR/SHA256SUMS" 2>/dev/null)
                rm -rf "$keyring"
                signer=$(sed -n 's/^\[GNUPG:\] VALIDSIG \([0-9A-F]\{40\}\) .*/\1/p' <<<"$status" | head -1)
                echo "signed by ${signer:-nobody the release key recognises}"
                [[ "$signer" == "$RELEASE_FINGERPRINT" ]]
            }
            run "Signature" sign
        else
            missing "Signature" gpg "install gnupg"
        fi
    else
        printf '\n==> Signature\nThe release key %s is not in this keyring (and no --sign given): SHA256SUMS is unsigned.\n' "$RELEASE_FINGERPRINT"
        NAMES+=("Signature")
        RESULTS+=("FAIL (no key)")
        FAILED=1
    fi
fi

printf '\n%-36s %s\n' "Check" "Result"
for i in "${!NAMES[@]}"; do
    printf '%-36s %s\n' "${NAMES[$i]}" "${RESULTS[$i]}"
done
printf '\nFull output of each check: %s\n' "$LOG_DIR"
if [[ $FAILED -ne 0 ]]; then
    printf 'Not releasable.\n'
    exit 1
fi
printf 'All checks passed.\n'
