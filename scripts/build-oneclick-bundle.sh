#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
package="${1:-}"
output_dir="${2:-}"
[[ -f "$package" ]] || { printf 'Package file is required.\n' >&2; exit 2; }
[[ "$package" == *.pkg.tar.zst ]] || { printf 'Expected an Arch .pkg.tar.zst package.\n' >&2; exit 2; }
[[ -n "$output_dir" ]] || { printf 'Output directory is required.\n' >&2; exit 2; }

mkdir -p "$output_dir"
cp -- "$package" "$output_dir/"
install -Dm755 "$repo_root/scripts/install-oneclick-bundle.sh" \
  "$output_dir/install-oneclick.sh"
cat > "$output_dir/README.txt" <<'EOF'
Linux Live Wallpaper one-click installer for Garuda and Arch Linux

Run ./install-oneclick.sh from a terminal in this folder. It installs the
package and all declared runtime dependencies with pacman, then opens the
setup flow. Enter your wallpaper website URL when prompted. The setup checks
Wayland layer-shell support, creates the KDE user service and login hook, and
starts the wallpaper. The Deploy Linux Live Wallpaper icon is also added to
the application menu for later setup or repair.

After deployment, open Linux Live Wallpaper QA Companion from the application
menu to check service, Plasma plugin, tray, and startup state. Use the tray
icon's Quit Wallpaper action to restore the previous desktop wallpaper.
EOF
(cd "$output_dir" && sha256sum ./*.pkg.tar.zst install-oneclick.sh README.txt > SHA256SUMS)
bundle_archive="$(dirname -- "$output_dir")/linux-live-wallpaper-oneclick.tar.gz"
tar --sort=name --mtime='UTC 2020-01-01' --owner=0 --group=0 --numeric-owner \
  -C "$output_dir" -cf - . | gzip -n > "$bundle_archive"
(cd "$(dirname -- "$bundle_archive")" && sha256sum "$(basename -- "$bundle_archive")" \
  > "$(basename -- "$bundle_archive").sha256")
printf 'Created one-click bundle in %s\n' "$output_dir"
printf 'Created %s\n' "$bundle_archive"
