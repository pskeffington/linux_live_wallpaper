#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
fake_bin="$temporary_dir/bin"
home_dir="$temporary_dir/home"
config_dir="$home_dir/config"
mkdir -p "$fake_bin" "$home_dir"

cat > "$fake_bin/wayland-info" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' 'zwlr_layer_shell_v1'
MOCK
cat > "$fake_bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_SYSTEMCTL_LOG"
MOCK
chmod 0755 "$fake_bin/wayland-info" "$fake_bin/systemctl"

binary="$temporary_dir/linux-live-wallpaper"
cat > "$binary" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
case "$1" in
  --add) printf '%s\n' "$2" >> "$LLW_SOURCES" ;;
  --list) [[ ! -f "$LLW_SOURCES" ]] || cat "$LLW_SOURCES" ;;
  *) exit 2 ;;
esac
MOCK
chmod 0755 "$binary"
session_start="$temporary_dir/linux-live-wallpaper-session"
cat > "$session_start" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' started >> "$LLW_SESSION_LOG"
MOCK
chmod 0755 "$session_start"
session_stop="$temporary_dir/linux-live-wallpaper-session-stop"
cat > "$session_stop" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' 'systemctl --user stop linux-live-wallpaper.service'
MOCK
chmod 0755 "$session_stop"

export HOME="$home_dir"
export XDG_CONFIG_HOME="$config_dir"
export XDG_SESSION_TYPE=wayland
export PATH="$fake_bin:/usr/bin:/bin"
export LLW_BINARY="$binary"
export LLW_SESSION_START="$session_start"
export LLW_SESSION_STOP="$session_stop"
export LLW_SOURCES="$temporary_dir/sources.txt"
export LLW_SYSTEMCTL_LOG="$temporary_dir/systemctl.log"
export LLW_SESSION_LOG="$temporary_dir/session.log"

url='https://wallpaper.example/path with spaces'
bash "$repo_root/scripts/linux-live-wallpaper-setup" --url "$url"
grep -Fxq "$url" "$LLW_SOURCES"
grep -Fxq "ExecStart=$binary --background" \
  "$config_dir/systemd/user/linux-live-wallpaper.service"
grep -Fxq "ExecStopPost=$binary --restore-plasma-wallpaper" \
  "$config_dir/systemd/user/linux-live-wallpaper.service"
grep -Fxq 'Before=graphical-session.target' \
  "$config_dir/systemd/user/linux-live-wallpaper.service"
python "$repo_root/tests/systemd-service-contract.py" \
  "$config_dir/systemd/user/linux-live-wallpaper.service"
if grep -Fxq 'After=graphical-session.target' \
  "$config_dir/systemd/user/linux-live-wallpaper.service"; then
  printf '%s\n' 'The service must not order itself both before and after the graphical session.' >&2
  exit 1
fi
grep -Fxq "Exec=$session_start" "$config_dir/autostart/linux-live-wallpaper-session.desktop"
"$config_dir/plasma-workspace/shutdown/linux-live-wallpaper.sh" \
  | grep -Fxq 'systemctl --user stop linux-live-wallpaper.service'
grep -Fxq -- '--user daemon-reload' "$LLW_SYSTEMCTL_LOG"
grep -Fxq -- '--user is-active --quiet linux-live-wallpaper.service' "$LLW_SYSTEMCTL_LOG"
grep -Fxq started "$LLW_SESSION_LOG"
if rg -Fq "$url" "$config_dir/systemd/user/linux-live-wallpaper.service" \
    "$config_dir/autostart/linux-live-wallpaper-session.desktop"; then
  printf '%s\n' 'A saved website URL leaked into generated service configuration.' >&2
  exit 1
fi

unit="$config_dir/systemd/user/linux-live-wallpaper.service"
autostart="$config_dir/autostart/linux-live-wallpaper-session.desktop"
shutdown="$config_dir/plasma-workspace/shutdown/linux-live-wallpaper.sh"
restore_record="$config_dir/linux-live-wallpaper/previous-plasma-wallpapers.tsv"
mkdir -p "$(dirname "$restore_record")"
printf '42\torg.kde.image\n' > "$restore_record"
if bash "$repo_root/scripts/linux-live-wallpaper-setup" --remove-session; then
  printf '%s\n' 'Session removal must refuse while wallpaper restoration is pending.' >&2
  exit 1
fi
[[ -f "$unit" && -f "$autostart" && -f "$shutdown" ]] || {
  printf '%s\n' 'Session removal deleted recovery files while wallpaper restoration was pending.' >&2
  exit 1
}
rm "$restore_record"
plasma_config="$config_dir/plasma-org.kde.plasma.desktop-appletsrc"
cat > "$plasma_config" <<'PLASMA'
[Containments][42]
plugin=org.kde.plasma.folder
wallpaperplugin=io.github.pskeffington.linux-live-wallpaper-webengine
PLASMA
if bash "$repo_root/scripts/linux-live-wallpaper-setup" --remove-session; then
  printf '%s\n' 'Session removal must refuse while a Linux Live Wallpaper plugin is selected.' >&2
  exit 1
fi
[[ -f "$unit" && -f "$autostart" && -f "$shutdown" ]] || {
  printf '%s\n' 'Session removal deleted startup files while Plasma still selected its plugin.' >&2
  exit 1
}
sed -i 's|wallpaperplugin=io.github.pskeffington.linux-live-wallpaper-webengine|wallpaperplugin=org.kde.image|' \
  "$plasma_config"
bash "$repo_root/scripts/linux-live-wallpaper-setup" --remove-session
[[ ! -e "$unit" && ! -e "$autostart" && ! -e "$shutdown" ]] || {
  printf '%s\n' 'Session removal left the service unit or KDE autostart entry behind.' >&2
  exit 1
}
grep -Fxq "$url" "$LLW_SOURCES"

printf '%s\n' 'One-click setup configured the URL, user service, and KDE autostart.'
