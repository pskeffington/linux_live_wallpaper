#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$repo_root/Cargo.toml" | head -n 1)"
checksum="$(printf '0%.0s' {1..64})"
source_url="https://github.com/pskeffington/linux_live_wallpaper/releases/download/v${version}/linux-live-wallpaper-${version}.tar.gz"
bash "$repo_root/scripts/render-arch-release.sh" "$version" "$checksum" "$source_url" "$temporary_dir/PKGBUILD"
if (( EUID == 0 )); then
  chown -R nobody:nobody "$temporary_dir"
  runuser -u nobody -- bash -c 'cd "$1" && makepkg --printsrcinfo' _ "$temporary_dir" > "$temporary_dir/.SRCINFO"
else
  (cd "$temporary_dir" && makepkg --printsrcinfo > .SRCINFO)
fi
grep -Fq "pkgbase = linux-live-wallpaper" "$temporary_dir/.SRCINFO"
grep -Fq "pkgver = $version" "$temporary_dir/.SRCINFO"
grep -Fq "source = linux-live-wallpaper-$version.tar.gz::$source_url" "$temporary_dir/.SRCINFO"
grep -Fq "sha256sums = $checksum" "$temporary_dir/.SRCINFO"
grep -Fq 'pkgrel = 12' "$temporary_dir/.SRCINFO"
for package in gtk4 gtk4-layer-shell webkitgtk-6.0 wayland-utils plasma-workspace qt6-webengine qt6-declarative; do
  grep -Fq "depends = $package" "$temporary_dir/.SRCINFO"
done
grep -Fq 'data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'linux-live-wallpaper-qa' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'data/linux-live-wallpaper-qa.desktop' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'data/linux-live-wallpaper-setup.desktop' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'scripts/linux-live-wallpaper-setup' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'scripts/session-start.sh' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'scripts/session-stop.sh' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'scripts/session-stop.sh' "$repo_root/packaging/arch/PKGBUILD"
grep -Fq 'docs/QA_COMPANION.md' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'diagnostics/kwin-layer-lifecycle-probe/metadata.json' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'diagnostics/kwin-layer-lifecycle-probe/contents/code/main.js' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'pkgrel=12' "$repo_root/packaging/arch/PKGBUILD.release.in"
grep -Fq 'linux-live-wallpaper-${RELEASE_VERSION}-*.pkg.tar.zst' "$repo_root/.github/workflows/release-source.yml"
grep -Fq "! -name '*-debug-*'" "$repo_root/.github/workflows/release-source.yml"
grep -Fq "linux-live-wallpaper-*.pkg.tar.zst' ! -name '*-debug-*'" "$repo_root/.github/workflows/release-source.yml"
bash "$repo_root/scripts/render-arch-release.sh" "$version" "$checksum" \
  "file:///tmp/linux-live-wallpaper-$version.tar.gz" "$temporary_dir/PKGBUILD.local"
grep -Fq "source=(\"linux-live-wallpaper-\${pkgver}.tar.gz::file:///tmp/linux-live-wallpaper-$version.tar.gz\")" \
  "$temporary_dir/PKGBUILD.local"
printf '%s\n' 'Rendered release PKGBUILD and verified generated .SRCINFO.'
