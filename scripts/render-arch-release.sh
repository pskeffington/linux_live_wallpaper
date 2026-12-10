#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
version="${1:-}"
checksum="${2:-}"
source_url="${3:-}"
output="${4:-}"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  printf 'Expected a release version like 0.1.0; got %s\n' "${version:-<empty>}" >&2
  exit 2
fi
if [[ ! "$checksum" =~ ^[[:xdigit:]]{64}$ ]]; then
  printf 'Expected a SHA-256 digest; got %s\n' "${checksum:-<empty>}" >&2
  exit 2
fi
release_url="https://github.com/pskeffington/linux_live_wallpaper/releases/download/v${version}/linux-live-wallpaper-${version}.tar.gz"
if [[ "$source_url" != "$release_url" && ! "$source_url" =~ ^file:///[A-Za-z0-9_./-]+$ ]]; then
  printf 'Source URL must be the versioned GitHub release asset or a local file URL.\n' >&2
  exit 2
fi
[[ -n "$output" ]] || { printf 'Output path is required.\n' >&2; exit 2; }
mkdir -p "$(dirname -- "$output")"
sed \
  -e "s/@PKGVER@/$version/g" \
  -e "s|@SOURCE_URL@|$source_url|g" \
  -e "s/@SHA256@/$checksum/g" \
  "$repo_root/packaging/arch/PKGBUILD.release.in" > "$output"
