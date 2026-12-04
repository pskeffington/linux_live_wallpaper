#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
home_dir="$temporary_dir/home"
config_dir="$home_dir/.config"
mkdir -p "$config_dir" "$temporary_dir/bin"

cat > "$temporary_dir/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$SYSTEMCTL_LOG"
MOCK
chmod +x "$temporary_dir/bin/systemctl"
export SYSTEMCTL_LOG="$temporary_dir/systemctl.log"

cat > "$config_dir/plasma-org.kde.plasma.desktop-appletsrc" <<'CONFIG'
[Containments][42]
wallpaperplugin=io.github.pskeffington.linux-live-wallpaper
CONFIG
if HOME="$home_dir" XDG_CONFIG_HOME="$config_dir" PATH="$temporary_dir/bin:$PATH" \
  bash "$repo_root/scripts/garuda-deploy.sh" remove \
  >"$temporary_dir/remove.out" 2>"$temporary_dir/remove.err"; then
  printf '%s\n' 'Remove unexpectedly succeeded while the Plasma plugin was selected.' >&2
  exit 1
fi
grep -Fq 'Choose another wallpaper type on every desktop' "$temporary_dir/remove.err"
grep -Fqx -- '--user stop linux-live-wallpaper.service' "$SYSTEMCTL_LOG"
! grep -Fq -- '--user disable linux-live-wallpaper.service' "$SYSTEMCTL_LOG"

cat > "$config_dir/plasma-org.kde.plasma.desktop-appletsrc" <<'CONFIG'
[Containments][42]
wallpaperplugin=org.kde.image
CONFIG
mkdir -p "$config_dir/linux-live-wallpaper"
printf 'v1\n42\t6f72672e6b64652e696d616765\n' \
  > "$config_dir/linux-live-wallpaper/previous-plasma-wallpapers.tsv"
if HOME="$home_dir" XDG_CONFIG_HOME="$config_dir" PATH="$temporary_dir/bin:$PATH" \
  bash "$repo_root/scripts/garuda-deploy.sh" remove \
  >"$temporary_dir/remove.out" 2>"$temporary_dir/remove.err"; then
  printf '%s\n' 'Remove unexpectedly succeeded while wallpaper restoration was pending.' >&2
  exit 1
fi
grep -Fq 'Wallpaper restoration is still pending' "$temporary_dir/remove.err"
! grep -Fq -- '--user disable linux-live-wallpaper.service' "$SYSTEMCTL_LOG"
rm "$config_dir/linux-live-wallpaper/previous-plasma-wallpapers.tsv"
HOME="$home_dir" XDG_CONFIG_HOME="$config_dir" PATH="$temporary_dir/bin:$PATH" \
  bash "$repo_root/scripts/garuda-deploy.sh" remove >"$temporary_dir/remove.out"
grep -Fq 'Removed the user service and installed binary.' "$temporary_dir/remove.out"
grep -Fq -- '--user stop linux-live-wallpaper.service' "$SYSTEMCTL_LOG"
grep -Fq -- '--user disable linux-live-wallpaper.service' "$SYSTEMCTL_LOG"
printf '%s\n' 'Garuda removal preserves a selected Plasma wallpaper and removes safely after switching back.'
