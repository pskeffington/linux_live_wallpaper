#!/usr/bin/env bash
set -euo pipefail

bundle_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
package="$(printf '%s\n' "$bundle_dir"/linux-live-wallpaper-[0-9]*.pkg.tar.zst \
  | sort -V | tail -n 1)"
[[ -f "$package" ]] || {
  printf 'No linux-live-wallpaper Arch package is beside this installer.\n' >&2
  exit 1
}
[[ -f "$bundle_dir/SHA256SUMS" ]] || {
  printf 'The one-click package checksum manifest is missing.\n' >&2
  exit 1
}
(cd "$bundle_dir" && sha256sum --check --status SHA256SUMS) || {
  printf 'A one-click bundle file failed its SHA-256 check.\n' >&2
  exit 1
}
command -v pacman >/dev/null || {
  printf 'This package bundle requires Arch Linux or Garuda with pacman.\n' >&2
  exit 1
}
if (( EUID == 0 )); then
  pacman -U --needed "$package"
else
  command -v sudo >/dev/null || {
    printf 'sudo is required to install the package and its dependencies.\n' >&2
    exit 1
  }
  sudo pacman -U --needed "$package"
fi

exec linux-live-wallpaper-setup "$@"
