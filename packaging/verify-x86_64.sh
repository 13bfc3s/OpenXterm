#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
  printf 'usage: %s <executable>\n' "${0##*/}" >&2
  exit 2
fi
if ! command -v readelf >/dev/null 2>&1; then
  printf 'readelf is required to verify OpenXterm release architecture.\n' >&2
  exit 2
fi

if ! header=$(LC_ALL=C readelf -h -- "$1" 2>/dev/null); then
  printf 'unsupported executable architecture for %s: not a readable ELF file (expected x86_64).\n' \
    "$1" >&2
  exit 1
fi
readelf_field() {
  local name=$1 line value
  while IFS= read -r line; do
    [[ "$line" =~ ^[[:space:]]*${name}: ]] || continue
    value=${line#*:}
    value=${value#"${value%%[![:space:]]*}"}
    value=${value%"${value##*[![:space:]]}"}
    printf '%s\n' "$value"
    return 0
  done <<<"$header"
  return 1
}
class=$(readelf_field Class || true)
data=$(readelf_field Data || true)
machine=$(readelf_field Machine || true)
if [[ "$class" != "ELF64" || "$data" != "2's complement, little endian" || \
  "$machine" != "Advanced Micro Devices X86-64" ]]; then
  printf 'unsupported executable architecture for %s: %s, %s, %s (expected little-endian ELF64 x86_64).\n' \
    "$1" "${class:-unknown class}" "${data:-unknown data}" \
    "${machine:-unknown machine}" >&2
  exit 1
fi

printf 'Verified x86_64 ELF: %s\n' "$1"
