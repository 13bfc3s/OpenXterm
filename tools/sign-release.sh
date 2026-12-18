#!/usr/bin/env bash

# Sign a published OpenXterm release with the release key.
#
#   tools/sign-release.sh v0.2.0              # sign it and upload the signature
#   tools/sign-release.sh v0.2.0 --dry-run    # sign, but upload nothing
#   tools/sign-release.sh v0.2.0 --from-dir dist --out dist
#                                             # sign local files instead
#
# install.sh installs only a release whose SHA256SUMS is signed by the key in
# packaging/signing-key.asc, so after CI publishes a tag this has to run once
# on the machine that holds that key. It must run in a terminal: gpg asks for
# the key's passphrase there (or in the desktop's pinentry window).
#
# It downloads the release's tarball, deb, rpm, AppImage, CycloneDX SBOM and
# install.sh (whichever of the packages the release has),
# checks each against its .sha256 and the tarball's version against the tag,
# writes SHA256SUMS over them, signs it, and verifies the signature with a keyring holding only the
# published release key before uploading SHA256SUMS and SHA256SUMS.asc to the
# release. Nothing is uploaded unless every check passes.
#
# Needs gpg, and gh (logged in, with write access to the repository) unless
# --from-dir is given.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
REPOSITORY=13bfc3s/OpenXterm
# Overridable for the tests, which sign with a throwaway key.
PUBLIC_KEY=${OPENXTERM_SIGNING_PUBLIC_KEY:-$REPO_ROOT/packaging/signing-key.asc}
FINGERPRINT=${OPENXTERM_SIGNING_FINGERPRINT:-$(tr -d ' \n' < "$REPO_ROOT/packaging/signing-key.fingerprint")}

die() { printf 'sign-release: %s\n' "$*" >&2; exit 1; }

[[ $# -ge 1 ]] || die "usage: tools/sign-release.sh vX.Y.Z [--dry-run] [--from-dir DIR] [--out DIR]"
tag=$1
shift
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || die "'$tag' is not a release tag like v0.2.0"
version=${tag#v}
dry_run=0
from_dir=""
out_dir=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) dry_run=1; shift ;;
        --from-dir) [[ $# -ge 2 ]] || die "--from-dir needs a directory"; from_dir=$2; shift 2 ;;
        --out) [[ $# -ge 2 ]] || die "--out needs a directory"; out_dir=$2; shift 2 ;;
        *) die "unknown argument '$1'" ;;
    esac
done
command -v gpg >/dev/null || die "gpg is not installed"
[[ -n "$from_dir" ]] || command -v gh >/dev/null || die "gh is not installed (or pass --from-dir)"

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
tarball="openxterm-$version-linux-x86_64.tar.gz"
deb="openxterm_${version}_amd64.deb"
sbom="openxterm-$version.cdx.json"
rpm="openxterm-${version}-1.x86_64.rpm"
appimage="OpenXterm-${version}-x86_64.AppImage"

# An expired key signs nothing anyone can verify; one close to expiry needs
# extending (gpg --quick-set-expire) and republishing first.
expires=$(gpg --batch --with-colons --show-keys "$PUBLIC_KEY" 2>/dev/null |
    awk -F: '$1 == "pub" { print $7; exit }')
if [[ -n "$expires" ]]; then
    now=$(date +%s)
    (( expires > now )) || die "the release key expired on $(date -d "@$expires" +%F); extend it first"
    if (( expires - now < 90 * 86400 )); then
        printf 'warning: the release key expires on %s; extend it and republish packaging/signing-key.asc\n' \
            "$(date -d "@$expires" +%F)" >&2
    fi
fi

printf '==> Fetching %s\n' "$tag"
if [[ -n "$from_dir" ]]; then
    for file in "$tarball" "$tarball.sha256" "$deb" "$deb.sha256" "$sbom" "$sbom.sha256" \
        "$rpm" "$rpm.sha256" "$appimage" "$appimage.sha256" install.sh; do
        [[ -f "$from_dir/$file" ]] && cp -- "$from_dir/$file" "$work/"
    done
else
    gh release download "$tag" --repo "$REPOSITORY" --dir "$work" \
        --pattern "$tarball" --pattern "$tarball.sha256" \
        --pattern "$deb" --pattern "$deb.sha256" \
        --pattern "$sbom" --pattern "$sbom.sha256" \
        --pattern "$rpm" --pattern "$rpm.sha256" \
        --pattern "$appimage" --pattern "$appimage.sha256" --pattern install.sh
fi
[[ -f "$work/$tarball" && -f "$work/$tarball.sha256" ]] || die "$tag has no $tarball with its .sha256"

printf '==> Checking what will be signed\n'
signed_files=("$tarball")
(cd "$work" && sha256sum -c "$tarball.sha256")
# Each optional artifact is signed when present, and only with its checksum:
# releases before 0.3.2 have no .rpm or AppImage.
for artifact in "$deb" "$sbom" "$rpm" "$appimage"; do
    [[ -f "$work/$artifact" ]] || continue
    [[ -f "$work/$artifact.sha256" ]] || die "$artifact has no .sha256"
    (cd "$work" && sha256sum -c "$artifact.sha256")
    signed_files+=("$artifact")
done
[[ -f "$work/install.sh" ]] && signed_files+=(install.sh)
inner=$(tar -xOzf "$work/$tarball" openxterm/VERSION 2>/dev/null | tr -d '\n' || true)
[[ "$inner" == "$version" ]] || die "$tarball contains version '$inner', not $version"
(cd "$work" && sha256sum -- "${signed_files[@]}") > "$work/SHA256SUMS"
cat "$work/SHA256SUMS"

printf '==> Signing with %s (gpg may ask for the passphrase)\n' "$FINGERPRINT"
gpg --yes --local-user "$FINGERPRINT" --armor --detach-sign \
    --output "$work/SHA256SUMS.asc" "$work/SHA256SUMS"

printf '==> Verifying against the published release key alone\n'
keyring="$work/keyring"
mkdir -m 700 "$keyring"
gpg --homedir "$keyring" --batch --quiet --import "$PUBLIC_KEY"
status=$(gpg --homedir "$keyring" --batch --status-fd 1 \
    --verify "$work/SHA256SUMS.asc" "$work/SHA256SUMS" 2>/dev/null || true)
signer=$(sed -n 's/^\[GNUPG:\] VALIDSIG \([0-9A-F]\{40\}\) .*/\1/p' <<<"$status" | head -1)
[[ "$signer" == "$FINGERPRINT" ]] ||
    die "the signature does not verify as $FINGERPRINT with $PUBLIC_KEY; nothing uploaded"
printf 'Good signature by %s\n' "$signer"

if [[ -n "$out_dir" ]]; then
    mkdir -p -- "$out_dir"
    cp -- "$work/SHA256SUMS" "$work/SHA256SUMS.asc" "$out_dir/"
    printf 'Wrote SHA256SUMS and SHA256SUMS.asc to %s\n' "$out_dir"
fi
if [[ "$dry_run" -eq 1 || -n "$from_dir" ]]; then
    printf 'Not uploaded (%s).\n' "$([[ $dry_run -eq 1 ]] && echo "--dry-run" || echo "--from-dir")"
    exit 0
fi
printf '==> Uploading to the %s release\n' "$tag"
gh release upload "$tag" --repo "$REPOSITORY" --clobber "$work/SHA256SUMS" "$work/SHA256SUMS.asc"
printf 'Signed %s. install.sh will now install it.\n' "$tag"
