#!/usr/bin/env bash
set -euo pipefail

packages=(
  base-devel
  cargo
  gtk4
  gtk4-layer-shell
  libx11
  plasma-workspace
  python
  qt6-declarative
  qt6-webengine
  wayland-utils
  webkitgtk-6.0
  xdg-utils
)

usage() {
  cat <<'EOF'
Usage: scripts/install-arch-deps.sh [--dry-run] [--help]

Install build and complete Plasma runtime packages for linux-live-wallpaper on
Arch Linux, including Garuda Dr460nized. Xlib supports the X11 backend; the
Wayland and Qt packages enable protocol checks and native Plasma rendering.

Options:
  --dry-run  Print the pacman command without changing the system.
  --help     Show this help.

This script does not upgrade the system, install the application, change
desktop settings, or start the wallpaper. On Garuda, keep the rolling system
updated with Garuda's normal update tool before installing packages.
Review the package list; pacman will ask for confirmation.
EOF
}

if (( $# > 1 )); then
  usage >&2
  exit 2
fi

dry_run=0
case "${1-}" in
  "")
    ;;
  --dry-run)
    dry_run=1
    ;;
  --help|-h)
    usage
    exit 0
    ;;
  *)
    usage >&2
    exit 2
    ;;
esac

if ! command -v pacman >/dev/null 2>&1 || [[ ! -e /etc/arch-release ]]; then
  printf '%s\n' "This installer requires Arch Linux or an Arch-based distribution with pacman." >&2
  exit 1
fi

if (( dry_run )); then
  printf 'sudo pacman -S --needed'
  printf ' %q' "${packages[@]}"
  printf '\n'
  exit 0
fi

missing_packages=()
for package in "${packages[@]}"; do
  pacman -Q "$package" >/dev/null 2>&1 || missing_packages+=("$package")
done
if (( ${#missing_packages[@]} == 0 )); then
  printf '%s\n' 'All Linux Live Wallpaper build and runtime packages are already installed.'
  exit 0
fi

if [[ ! -t 0 || ! -t 1 ]]; then
  printf '%s\n' "Run this script from a terminal so sudo and pacman can request confirmation." >&2
  exit 1
fi

if (( EUID == 0 )); then
  pacman -S --needed "${missing_packages[@]}"
else
  if ! command -v sudo >/dev/null 2>&1; then
    printf '%s\n' "sudo is required when this script is not run as root." >&2
    exit 1
  fi
  sudo pacman -S --needed "${missing_packages[@]}"
fi
