#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
cp "$repo_root/packaging/arch/PKGBUILD" "$temporary_dir/PKGBUILD"

if (( EUID == 0 )); then
  chown -R nobody:nobody "$temporary_dir"
  runuser -u nobody -- bash -c 'cd "$1" && makepkg --printsrcinfo' _ "$temporary_dir" > "$temporary_dir/.SRCINFO.generated"
else
  (cd "$temporary_dir" && makepkg --printsrcinfo > .SRCINFO.generated)
fi

diff -u "$repo_root/packaging/arch/.SRCINFO" "$temporary_dir/.SRCINFO.generated"
printf '%s\n' 'Checked-in Arch VCS .SRCINFO matches generated PKGBUILD metadata.'
