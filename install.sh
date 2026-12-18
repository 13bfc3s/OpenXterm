#!/usr/bin/env bash

# Install or update OpenXterm for the current user, from a release.
#
#   install.sh                     # install or update to the latest release
#   install.sh --version v0.2.0    # a named release
#   install.sh --check             # say whether an update exists; change nothing
#   install.sh --from-dir DIR      # use release files already downloaded to DIR
#   install.sh --uninstall         # remove what this script installed
#   install.sh --prefix DIR        # install under DIR instead of ~/.local
#
# It downloads the release tarball and its checksum over HTTPS from the
# OpenXterm GitHub repository, verifies them, and only then runs anything it
# downloaded. No root: everything goes under ~/.local (bin/, share/).
#
# What the verification proves, and what it does not:
#
#   - The .sha256 proves the tarball arrived intact. It does not prove who made
#     it: whoever could replace the tarball on the release page could replace
#     its checksum too.
#   - Origin comes from a signature. The OpenXterm release key is written into
#     this script (RELEASE KEY below, the same key as
#     https://github.com/13bfc3s.gpg), so a copy downloaded on its own still
#     carries it. The release's SHA256SUMS must carry a valid signature by
#     exactly that key, and must list the tarball's checksum, or nothing is
#     installed. A key the release itself supplies is never trusted. (A build
#     of this script with the block emptied checks integrity only, and says
#     so.)
#
# Safety:
#   - The installed binary is replaced by a rename, so it is either the old
#     one or the new one, never half of each. The previous binary is kept as
#     bin/.openxterm.previous and put back if the new one does not run.
#   - The archive is listed and checked before extraction: every entry must be
#     a plain file or directory under openxterm/, with no absolute path and no
#     "..".
#   - A binary this script did not install (a `cargo install` copy, say) is
#     never overwritten unless --replace is given.
#   - Configuration, saved sessions, history and keyring entries are never
#     touched, not even by --uninstall.
#
# Exit status: 0 done or up to date, 1 failed (the existing installation is
# left as it was), 2 bad usage or unsupported machine, 10 an update is
# available (--check only).
set -euo pipefail
umask 077

REPOSITORY=13bfc3s/OpenXterm
RELEASES="https://github.com/$REPOSITORY/releases"
GLIBC_FLOOR=2.39

# BEGIN RELEASE KEY
# Generated from packaging/signing-key.asc and packaging/signing-key.fingerprint
# (tests/install_script.rs checks they agree). Verify the fingerprint
# independently before trusting this script: it is published in
# docs/user/security.md and on the owner's GitHub profile.
RELEASE_KEY_FINGERPRINT=019C6BBFAC908D9119618BE036B3490B44936147
RELEASE_KEY='-----BEGIN PGP PUBLIC KEY BLOCK-----

mDMEauLgWRYJKwYBBAHaRw8BAQdAn4WYlBFoeyWCNW+cMfyQ0728BhhGZShIKyDC
OBrkSuW0HzEzYmZjM3MgPGM0eGJyeDRsY0Btb3ptYWlsLmNvbT6IlgQTFgoAPhYh
BAGca7+skI2RGWGL4DazSQtEk2FHBQJq4uBZAhsDBQkDwmcABQsJCAcCBhUKCQgL
AgQWAgMBAh4BAheAAAoJEDazSQtEk2FHLOEBANgYuGnpCHpaVcqj+sqM/8nN6zxp
04bQsyrZu7Bo56c+AQCjsHOgx4doa9sRWkE5E+FfJOiCXb7voB8QoeBUYz1xCw==
=rwPi
-----END PGP PUBLIC KEY BLOCK-----'
# END RELEASE KEY

prefix="${HOME:?HOME is not set}/.local"
want=""
from_dir=""
mode=install
replace=0

die() { printf 'openxterm install: %s\n' "$*" >&2; exit 1; }
usage_error() { printf 'openxterm install: %s\n' "$*" >&2; exit 2; }
say() { printf '%s\n' "$*"; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version) [[ $# -ge 2 ]] || usage_error "--version needs a tag, like v0.2.0"; want=$2; shift 2 ;;
        --prefix) [[ $# -ge 2 ]] || usage_error "--prefix needs a directory"; prefix=$2; shift 2 ;;
        --from-dir) [[ $# -ge 2 ]] || usage_error "--from-dir needs a directory"; from_dir=$2; shift 2 ;;
        --check) mode=check; shift ;;
        --uninstall) mode=uninstall; shift ;;
        --replace) replace=1; shift ;;
        -h|--help) sed -n '3,11p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) usage_error "unknown argument '$1' (see --help)" ;;
    esac
done

[[ "$prefix" == /* ]] || usage_error "--prefix must be an absolute path"
bin_dir="$prefix/bin"
binary="$bin_dir/openxterm"
previous="$bin_dir/.openxterm.previous"
data_dir="$prefix/share/openxterm"
manifest="$data_dir/install-manifest"
desktop="$prefix/share/applications/openxterm.desktop"
doc_dir="$prefix/share/doc/openxterm"
icon_theme="$prefix/share/icons/hicolor"
# Every icon a release ships, relative to the hicolor theme. Older releases
# shipped only the scalable one; uninstalling removes whichever are present.
icons=(scalable/apps/openxterm.svg symbolic/apps/openxterm-symbolic.svg)
for size in 16 24 32 48 64 96 128 256 512; do
    icons+=("${size}x${size}/apps/openxterm.png")
done

# A release tag: v, then a dotted version, optionally a pre-release suffix.
# Anything else read from the network is refused rather than used in a path.
valid_tag() { [[ "$1" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; }

manifest_value() {
    [[ -f "$manifest" ]] || return 0
    sed -n "s/^$1=//p" "$manifest" | head -1
}

installed_version() { manifest_value version; }

# --- uninstall ---------------------------------------------------------------

if [[ "$mode" == uninstall ]]; then
    [[ -f "$manifest" ]] || die "no installation by this script under $prefix (no $manifest); nothing removed"
    rm -f -- "$binary" "$previous" "$bin_dir/.openxterm.new" "$desktop"
    for icon in "${icons[@]}"; do
        rm -f -- "$icon_theme/$icon"
    done
    rm -rf -- "$data_dir" "$doc_dir"
    command -v update-desktop-database >/dev/null 2>&1 &&
        update-desktop-database -q "$prefix/share/applications" 2>/dev/null || true
    say "Removed OpenXterm from $prefix."
    say "Your settings and saved sessions (~/.config/openxterm) and stored passwords are left in place."
    exit 0
fi

# --- which release -----------------------------------------------------------

# The tag the release page's "latest" redirect names, read from the Location
# header without following it.
#
# curl's exit 22 is an HTTP error: GitHub answered, and has no "latest" to
# redirect to, because nothing is published yet (or the repository moved).
# That used to be reported as "could not reach", sending people to check a
# network that was working.
latest_tag() {
    local location status=0
    location=$(curl --proto '=https' --tlsv1.2 -fsS -o /dev/null -w '%{redirect_url}' \
        "$RELEASES/latest") || status=$?
    case $status in
        0) ;;
        22) die "no OpenXterm release is published at $RELEASES yet; nothing was installed" ;;
        *) die "could not reach $RELEASES (check the network connection or proxy)" ;;
    esac
    location=${location##*/releases/tag/}
    valid_tag "$location" || die "the latest release could not be identified (got '$location')"
    printf '%s\n' "$location"
}

if [[ -n "$from_dir" ]]; then
    [[ -d "$from_dir" ]] || usage_error "--from-dir: $from_dir is not a directory"
    from_dir=$(cd -- "$from_dir" && pwd)
    if [[ -z "$want" ]]; then
        shopt -s nullglob
        found=("$from_dir"/openxterm-*-linux-x86_64.tar.gz)
        shopt -u nullglob
        [[ ${#found[@]} -eq 1 ]] ||
            die "expected one openxterm-<version>-linux-x86_64.tar.gz in $from_dir, found ${#found[@]}"
        name=${found[0]##*/}
        want="v${name#openxterm-}"
        want=${want%-linux-x86_64.tar.gz}
    fi
fi
if [[ -z "$want" ]]; then
    want=$(latest_tag)
fi
valid_tag "$want" || usage_error "'$want' is not a release tag like v0.2.0"
version=${want#v}
current=$(installed_version)

newer() { # is version $1 newer than $2? A release is newer than its own pre-releases.
    [[ "$1" != "$2" ]] || return 1
    local a=${1%%-*} b=${2%%-*}
    if [[ "$a" != "$b" ]]; then
        [[ "$(printf '%s\n%s\n' "$a" "$b" | sort -V | tail -1)" == "$a" ]]
        return
    fi
    [[ "$1" != *-* ]] && return 0 # $1 is the release, $2 a pre-release of it
    [[ "$2" != *-* ]] && return 1
    [[ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" == "$1" ]]
}

if [[ "$mode" == check ]]; then
    if [[ -z "$current" ]]; then
        say "OpenXterm is not installed under $prefix by this installer; the latest release is $want."
        exit 10
    fi
    if newer "$version" "$current"; then
        say "OpenXterm $current is installed; $want is available. Run this installer again (or \`openxterm --update\`) to install it."
        exit 10
    fi
    say "OpenXterm $current is up to date (latest release: $want)."
    exit 0
fi

if [[ -n "$current" && "$current" == "$version" ]]; then
    say "OpenXterm $current is already installed under $prefix."
    exit 0
fi

# --- the machine -------------------------------------------------------------

arch=$(uname -m)
[[ "$arch" == x86_64 ]] ||
    { printf 'openxterm install: OpenXterm releases are built for x86_64 Linux only; this machine is %s.\n' "$arch" >&2; exit 2; }
[[ "$(uname -s)" == Linux ]] ||
    { printf 'openxterm install: OpenXterm runs on Linux only.\n' >&2; exit 2; }
glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
glibc=${glibc#glibc }
if [[ ! "$glibc" =~ ^[0-9]+\.[0-9]+ ]]; then
    printf 'openxterm install: this system does not use glibc (musl?); OpenXterm releases need glibc %s or newer.\n' "$GLIBC_FLOOR" >&2
    exit 2
fi
if [[ "$(printf '%s\n%s\n' "$glibc" "$GLIBC_FLOOR" | sort -V | head -1)" != "$GLIBC_FLOOR" ]]; then
    printf 'openxterm install: this system has glibc %s; OpenXterm releases need %s or newer (Ubuntu 24.04, Debian 13). Build from source instead.\n' "$glibc" "$GLIBC_FLOOR" >&2
    exit 2
fi

if [[ -e "$binary" && ! -f "$manifest" && "$replace" -ne 1 ]]; then
    die "$binary exists but was not installed by this script (a cargo install?). Remove it, or pass --replace to overwrite it."
fi

# --- fetch and verify --------------------------------------------------------

stage=$(mktemp -d "${TMPDIR:-/tmp}/openxterm-install.XXXXXXXX")
trap 'rm -rf -- "$stage"; rm -f -- "$bin_dir/.openxterm.new"' EXIT
# Cancelled (the window's Cancel sends SIGTERM to this process group): exit
# through the EXIT trap so the staging directory goes too.
trap 'exit 143' TERM
trap 'exit 130' INT
tarball="openxterm-$version-linux-x86_64.tar.gz"

fetch() { # fetch NAME [optional]: into $stage, from the release or --from-dir
    local name=$1 optional=${2:-}
    if [[ -n "$from_dir" ]]; then
        if [[ -f "$from_dir/$name" ]]; then
            cp -- "$from_dir/$name" "$stage/$name"
        elif [[ -z "$optional" ]]; then
            die "$from_dir has no $name"
        fi
        return 0
    fi
    local url="$RELEASES/download/$want/$name"
    # An optional file's absence is reported by the caller, in words; curl's
    # own "(22) ... 404" before it read as a failure of its own.
    local show_errors=-S
    [[ -z "$optional" ]] || show_errors=""
    if ! curl --proto '=https' --tlsv1.2 -fsL $show_errors --retry 2 -o "$stage/$name" "$url"; then
        rm -f -- "$stage/$name"
        [[ -n "$optional" ]] || die "could not download $url"
    fi
}

say "Fetching OpenXterm $want..."
fetch "$tarball"
fetch "$tarball.sha256"
say "Verifying OpenXterm $want..."

# Exactly one line naming exactly this tarball: a checksum file listing other
# names, or this name with a path, is not the one the release produced.
expected=$(sed -n "s/^\([0-9a-f]\{64\}\)  $tarball\$/\1/p" "$stage/$tarball.sha256")
[[ -n "$expected" && "$(wc -l < "$stage/$tarball.sha256")" -eq 1 ]] ||
    die "$tarball.sha256 is not a checksum for $tarball"
actual=$(sha256sum -- "$stage/$tarball" | cut -d' ' -f1)
[[ "$actual" == "$expected" ]] ||
    die "checksum mismatch for $tarball (expected $expected, got $actual): the download is damaged or was altered; nothing was installed"

pinned=$(tr 'a-f' 'A-F' <<<"$RELEASE_KEY_FINGERPRINT")
if [[ -n "$pinned" ]]; then
    command -v gpg >/dev/null || die "gpg is needed to verify this release's signature (install gnupg)"
    fetch SHA256SUMS optional
    fetch SHA256SUMS.asc optional
    [[ -f "$stage/SHA256SUMS" && -f "$stage/SHA256SUMS.asc" ]] ||
        die "release $want is not signed (no SHA256SUMS.asc). If it was published moments ago, its signature may not be uploaded yet; try again later. Nothing was installed."
    gnupg_home="$stage/gnupg"
    mkdir -m 700 "$gnupg_home"
    # A keyring holding the release key and nothing else: no other key the
    # user trusts can stand in for it.
    gpg --homedir "$gnupg_home" --batch --quiet --import <<<"$RELEASE_KEY" 2>/dev/null ||
        die "the release key built into this installer could not be read"
    status=$(gpg --homedir "$gnupg_home" --batch --status-fd 1 \
        --verify "$stage/SHA256SUMS.asc" "$stage/SHA256SUMS" 2>/dev/null || true)
    signer=$(sed -n 's/^\[GNUPG:\] VALIDSIG \([0-9A-F]\{40\}\) .*/\1/p' <<<"$status" | head -1)
    [[ -n "$signer" && "$signer" == "$pinned" ]] ||
        die "SHA256SUMS is not signed by the OpenXterm release key $pinned; nothing was installed"
    signed=$(sed -n "s/^\([0-9a-f]\{64\}\)  $tarball\$/\1/p" "$stage/SHA256SUMS")
    [[ "$signed" == "$actual" ]] ||
        die "the signed SHA256SUMS does not list this tarball's checksum; nothing was installed"
    verified="checksum and signature (key $pinned) verified"
else
    fetch SHA256SUMS.asc optional
    if [[ -f "$stage/SHA256SUMS.asc" ]]; then
        verified="checksum verified. The release is signed, but this installer has no key to check the signature against, so its origin is not verified"
    else
        verified="checksum verified (this proves the download is intact, not who made it: the release is not signed)"
    fi
fi

# --- unpack ------------------------------------------------------------------

listing=$(tar -tvzf "$stage/$tarball") || die "$tarball is not a readable archive"
while IFS= read -r entry; do
    type=${entry:0:1}
    [[ "$type" == - || "$type" == d ]] ||
        die "$tarball contains something other than files and directories: $entry"
done <<<"$listing"
while IFS= read -r path; do
    [[ "$path" == openxterm/* || "$path" == openxterm ]] && [[ "$path" != /* ]] &&
        [[ "/$path/" != */../* ]] ||
        die "$tarball contains an entry outside openxterm/: $path"
done < <(tar -tzf "$stage/$tarball")
mkdir "$stage/unpacked"
tar -xzf "$stage/$tarball" -C "$stage/unpacked" --no-same-owner --no-same-permissions
unpacked="$stage/unpacked/openxterm"
new="$unpacked/bin/openxterm"
[[ -f "$new" && ! -L "$new" ]] || die "$tarball has no bin/openxterm"

# An x86-64 ELF executable: magic, 64-bit class, machine 0x3e.
header=$(od -An -tx1 -N20 -- "$new" | tr -d ' \n')
[[ "${header:0:10}" == 7f454c4602 && "${header:36:4}" == 3e00 ]] ||
    die "the packaged binary is not an x86-64 Linux executable"

# Verified: from here running it is no different from running an installed copy.
chmod 755 "$new"
reported=$("$new" --version 2>/dev/null | head -1 || true)
# The second line, when there is one, names the source commit it was built from.
built_from=$("$new" --version 2>/dev/null | sed -n '2s/^commit //p' || true)
[[ "$reported" == "OpenXterm $version" ]] ||
    die "the packaged binary reports '$reported', not 'OpenXterm $version'; nothing was installed"

# --- install -----------------------------------------------------------------

# The window's updater stops offering Cancel from this line on: what follows
# changes the installation (atomically, with rollback, but it is past the point
# where cancelling means nothing happened).
say "Installing OpenXterm $version into $bin_dir..."

mkdir -p -- "$bin_dir" "$data_dir" "$doc_dir" "$prefix/share/applications"
cp -- "$new" "$bin_dir/.openxterm.new"
chmod 755 "$bin_dir/.openxterm.new"
if [[ -f "$binary" ]]; then
    cp -p -- "$binary" "$previous"
fi
# The switch itself: a rename, atomic on one filesystem.
mv -f -- "$bin_dir/.openxterm.new" "$binary"
if ! "$binary" --version >/dev/null 2>&1; then
    if [[ -f "$previous" ]]; then
        mv -f -- "$previous" "$binary"
        die "the new binary would not run in place; the previous one is restored"
    fi
    rm -f -- "$binary"
    die "the new binary would not run in place; it was removed"
fi

# The desktop entry runs this binary by its full path: ~/.local/bin is not on
# every desktop session's PATH.
if [[ -f "$unpacked/share/applications/openxterm.desktop" ]]; then
    sed "s|^Exec=openxterm|Exec=$binary|" "$unpacked/share/applications/openxterm.desktop" \
        > "$desktop.new"
    chmod 644 "$desktop.new"
    mv -f -- "$desktop.new" "$desktop"
    command -v update-desktop-database >/dev/null 2>&1 &&
        update-desktop-database -q "$prefix/share/applications" 2>/dev/null || true
fi
installed_icon=false
for icon in "${icons[@]}"; do
    if [[ -f "$unpacked/share/icons/hicolor/$icon" ]]; then
        install -Dm644 -- "$unpacked/share/icons/hicolor/$icon" "$icon_theme/$icon"
        installed_icon=true
    fi
done
if $installed_icon; then
    command -v gtk-update-icon-cache >/dev/null 2>&1 &&
        gtk-update-icon-cache -q -t "$icon_theme" 2>/dev/null || true
fi
for doc in README.md INSTALL.md LICENSE; do
    [[ -f "$unpacked/$doc" ]] && install -m644 -- "$unpacked/$doc" "$doc_dir/$doc"
done
[[ -d "$unpacked/LICENSES" ]] && cp -R -- "$unpacked/LICENSES" "$doc_dir/"

# The installer that updates this installation next time is the one from
# inside the tarball just verified, not whatever ran now.
if [[ -f "$unpacked/install.sh" ]]; then
    install -m755 -- "$unpacked/install.sh" "$data_dir/install.sh.new"
    mv -f -- "$data_dir/install.sh.new" "$data_dir/install.sh"
fi

{
    printf 'version=%s\n' "$version"
    printf 'tag=%s\n' "$want"
    printf 'sha256=%s\n' "$actual"
    printf 'commit=%s\n' "${built_from:-unknown}"
    printf 'source=%s\n' "${from_dir:-$RELEASES/download/$want}"
    printf 'verified=%s\n' "${verified%% (*}"
} > "$manifest.new"
chmod 644 "$manifest.new"
mv -f -- "$manifest.new" "$manifest"

if [[ -n "$current" ]]; then
    say "Updated OpenXterm $current to $version in $bin_dir."
else
    say "Installed OpenXterm $version in $bin_dir."
fi
say "Integrity: $verified."
case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) say "Note: $bin_dir is not on your PATH; add it, or start OpenXterm from your application menu." ;;
esac
