#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$repo_root/Cargo.toml" | head -n 1)"
tag="v$version"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
source_repo="$temporary_dir/source"
mkdir -p "$source_repo"
tar -C "$repo_root" --exclude='./.git' --exclude='./target' --exclude='./dist' -cf - . \
  | tar -xf - -C "$source_repo"
export GIT_CONFIG_COUNT=1
export GIT_CONFIG_KEY_0=safe.directory
export GIT_CONFIG_VALUE_0="$source_repo"
git -C "$source_repo" init --quiet
git -C "$source_repo" -c user.name='Source release test' -c user.email='test@example.invalid' \
  add --all
git -C "$source_repo" -c user.name='Source release test' -c user.email='test@example.invalid' \
  commit --quiet -m "Temporary source archive test"
git -C "$source_repo" -c user.name='Source release test' -c user.email='test@example.invalid' \
  tag -a "$tag" -m "Temporary source archive test"

bash "$source_repo/scripts/build-source-release.sh" "$tag" "$temporary_dir/first"
bash "$source_repo/scripts/build-source-release.sh" "$tag" "$temporary_dir/second"
archive="$temporary_dir/first/linux-live-wallpaper-$version.tar.gz"
cmp --silent "$archive" "$temporary_dir/second/linux-live-wallpaper-$version.tar.gz"
(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256")
archive_members="$(tar -tzf "$archive")"
for member in Cargo.lock LICENSE src/main.rs src/bin/linux-live-wallpaper-qa.rs \
  data/linux-live-wallpaper-qa.desktop data/linux-live-wallpaper-setup.desktop \
  scripts/linux-live-wallpaper-setup scripts/session-start.sh scripts/session-stop.sh scripts/install-oneclick-bundle.sh \
  scripts/build-oneclick-bundle.sh docs/QA_COMPANION.md tests/arch-ci.sh \
  tests/systemd-service-contract.py tests/session-stop.sh tests/plasma-config-contract.py \
  tests/plasma-layer-contract.py \
  tests/aur-workflow-contract.py \
  tests/tst-plasma-url-utils.qml tests/tst-plasma-config-ui.qml \
  tests/arch-vcs-metadata.sh docs/SUPPLY_CHAIN.md \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/metadata.json \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/contents/ui/main.qml \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/url-utils.js \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml \
  diagnostics/kwin-layer-lifecycle-probe/metadata.json \
  diagnostics/kwin-layer-lifecycle-probe/contents/code/main.js; do
  grep -Fqx "linux-live-wallpaper-$version/$member" <<<"$archive_members"
done
printf '%s\n' 'Verified deterministic tagged source archive and SHA-256 checksum.'
