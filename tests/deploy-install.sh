#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
socket_server_pid=""
cleanup() {
  if [[ -n "$socket_server_pid" ]]; then
    kill "$socket_server_pid" 2>/dev/null || true
  fi
  rm -rf "$temporary_dir"
}
trap cleanup EXIT
fake_bin="$temporary_dir/fake-bin"
checkout="$temporary_dir/checkout with spaces"
home_dir="$temporary_dir/home with spaces"
target_dir="$temporary_dir/build output"
mkdir -p \
  "$fake_bin" "$home_dir" \
  "$checkout/scripts" \
  "$checkout/data/icons/hicolor/scalable/apps" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/contents/ui" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config" \
  "$checkout/docs"
for script in garuda-deploy.sh install-arch-deps.sh share-url.sh session-start.sh session-stop.sh; do
  cp "$repo_root/scripts/$script" "$checkout/scripts/$script"
done
for desktop in \
  linux-live-wallpaper.desktop \
  linux-live-wallpaper-qa.desktop \
  linux-live-wallpaper-share.desktop \
  linux-live-wallpaper-deploy.desktop \
  linux-live-wallpaper-session.desktop; do
  cp "$repo_root/data/$desktop" "$checkout/data/$desktop"
done
cp "$repo_root/data/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg" \
  "$checkout/data/icons/hicolor/scalable/apps/"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/metadata.json" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/metadata.json"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/contents/ui/main.qml" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/contents/ui/main.qml"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml"
cp "$repo_root/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml" \
  "$checkout/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml"
cp "$repo_root/docs/DEPLOYMENTS.md" "$checkout/docs/DEPLOYMENTS.md"
cp "$repo_root/docs/QA_COMPANION.md" "$checkout/docs/QA_COMPANION.md"

cat > "$fake_bin/wayland-info" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' 'zwlr_layer_shell_v1'
MOCK

cat > "$fake_bin/pkg-config" <<'MOCK'
#!/usr/bin/env bash
[[ "$1" == --exists ]]
MOCK

cat > "$fake_bin/pacman" <<'MOCK'
#!/usr/bin/env bash
if [[ "$1" == -Q ]]; then
  exit 1
fi
printf '%s\n' "$*" >> "$LLW_PACMAN_LOG"
MOCK

cat > "$fake_bin/sudo" <<'MOCK'
#!/usr/bin/env bash
exec "$@"
MOCK

cat > "$fake_bin/cargo" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
[[ "$1" == build ]]
mkdir -p "$CARGO_TARGET_DIR/release"
cat > "$CARGO_TARGET_DIR/release/linux-live-wallpaper" <<'APP'
#!/usr/bin/env bash
set -euo pipefail
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}/linux-live-wallpaper"
mkdir -p "$config_dir"
case "${1:-}" in
  --add)
    printf '%s\n' "$2" >> "$config_dir/sources.txt"
    ;;
  --list)
    [[ ! -f "$config_dir/sources.txt" ]] || cat "$config_dir/sources.txt"
    ;;
esac
APP
chmod 0755 "$CARGO_TARGET_DIR/release/linux-live-wallpaper"
cat > "$CARGO_TARGET_DIR/release/linux-live-wallpaper-qa" <<'QA_APP'
#!/usr/bin/env bash
exit 0
QA_APP
chmod 0755 "$CARGO_TARGET_DIR/release/linux-live-wallpaper-qa"
MOCK

cat > "$fake_bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_SYSTEMCTL_LOG"
if [[ "${*: -2}" == 'is-active --quiet' ]]; then
  exit 0
fi
MOCK

cat > "$fake_bin/xdg-mime" <<'MOCK'
#!/usr/bin/env bash
if [[ "$1" == query && "$2" == default ]]; then
  printf '%s\n' 'io.github.pskeffington.LinuxLiveWallpaper.desktop'
fi
MOCK

cat > "$fake_bin/update-desktop-database" <<'MOCK'
#!/usr/bin/env bash
exit 0
MOCK

cat > "$fake_bin/busctl" <<'MOCK'
#!/usr/bin/env bash
if [[ "$6" == RegisteredStatusNotifierItems ]]; then
  printf '%s\n' 'as 1 "org.kde.StatusNotifierItem-1-linux_live_wallpaper/StatusNotifierItem"'
elif [[ "$6" == Id ]]; then
  printf '%s\n' 's "linux-live-wallpaper"'
else
  exit 1
fi
MOCK

chmod 0755 "$fake_bin"/*
export HOME="$home_dir"
export PATH="$fake_bin:/usr/bin:/bin"
export XDG_SESSION_TYPE=wayland
export WAYLAND_DISPLAY=wayland-test
export XDG_RUNTIME_DIR="$temporary_dir/runtime"
export CARGO_TARGET_DIR="$target_dir"
export LLW_SYSTEMCTL_LOG="$temporary_dir/systemctl.log"
export LLW_PACMAN_LOG="$temporary_dir/pacman.log"
mkdir -p "$XDG_RUNTIME_DIR"
if [[ -n "${LLW_TEST_WAYLAND_SOCKET:-}" ]]; then
  socket_target="$LLW_TEST_WAYLAND_SOCKET"
else
  socket_target="$temporary_dir/wayland-source"
  python3 - "$socket_target" <<'PY' &
import socket
import sys
import time

with socket.socket(socket.AF_UNIX) as server:
    server.bind(sys.argv[1])
    server.listen()
    time.sleep(60)
PY
  socket_server_pid=$!
  for _ in {1..100}; do
    [[ -S "$socket_target" ]] && break
    sleep 0.01
  done
fi
if [[ ! -S "$socket_target" ]]; then
  printf 'Wayland test socket is unavailable: %s\n' "$socket_target" >&2
  exit 1
fi
ln -s "$socket_target" "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"

printf '%s\n' 'https://wallpaper.example/path with spaces' \
  | script -qec "bash \"$checkout/scripts/garuda-deploy.sh\" install" /dev/null

applications="$HOME/.local/share/applications"
desktop="$applications/io.github.pskeffington.LinuxLiveWallpaper.desktop"
qa_desktop="$applications/io.github.pskeffington.LinuxLiveWallpaperQA.desktop"
share_desktop="$applications/linux-live-wallpaper-share.desktop"
deploy_desktop="$applications/linux-live-wallpaper-deploy.desktop"
session_desktop="$HOME/.config/autostart/linux-live-wallpaper-session.desktop"
unit="$HOME/.config/systemd/user/linux-live-wallpaper.service"
plugin="$HOME/.local/share/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper"
native_plugin="$HOME/.local/share/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine"

for path in \
  "$HOME/.local/bin/linux-live-wallpaper" \
  "$HOME/.local/bin/linux-live-wallpaper-qa" \
  "$HOME/.local/bin/linux-live-wallpaper-share" \
  "$HOME/.local/bin/linux-live-wallpaper-session" \
  "$HOME/.local/bin/linux-live-wallpaper-session-stop" \
  "$HOME/.config/plasma-workspace/shutdown/linux-live-wallpaper.sh" \
  "$HOME/.local/share/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg" \
  "$desktop" "$qa_desktop" "$share_desktop" "$deploy_desktop" "$session_desktop" "$unit" \
  "$plugin/metadata.json" "$plugin/contents/ui/main.qml" \
  "$native_plugin/metadata.json" "$native_plugin/contents/ui/main.qml" \
  "$native_plugin/contents/ui/config.qml" "$native_plugin/contents/config/main.xml"; do
  [[ -e "$path" ]] || { printf 'Missing installed path: %s\n' "$path" >&2; exit 1; }
done

desktop-file-validate "$desktop" "$qa_desktop" "$share_desktop" "$deploy_desktop" "$session_desktop"
grep -Fq "Exec=\"$HOME/.local/bin/linux-live-wallpaper\" %u" "$desktop"
grep -Fq "Exec=\"$HOME/.local/bin/linux-live-wallpaper-qa\"" "$qa_desktop"
grep -Fq "Exec=\"$HOME/.local/bin/linux-live-wallpaper-share\" %u" "$share_desktop"
grep -Fq "Exec=bash \"$checkout/scripts/garuda-deploy.sh\" install" "$deploy_desktop"
grep -Fq "Exec=\"$HOME/.local/bin/linux-live-wallpaper-session\"" "$session_desktop"
grep -Fq "TryExec=$HOME/.local/bin/linux-live-wallpaper-session" "$session_desktop"
shutdown_hook="$HOME/.config/plasma-workspace/shutdown/linux-live-wallpaper.sh"
grep -Fq 'timeout --signal=TERM 8s systemctl --user stop linux-live-wallpaper.service' \
  "$shutdown_hook"
grep -Fq '"$binary" --restore-plasma-wallpaper' "$shutdown_hook"
grep -Fq 'logout-restore-failed' "$shutdown_hook"
grep -Fq "ExecStart=$HOME/.local/bin/linux-live-wallpaper --background" "$unit"
grep -Fq "ExecStopPost=$HOME/.local/bin/linux-live-wallpaper --restore-plasma-wallpaper" "$unit"
grep -Fxq 'Before=graphical-session.target' "$unit"
python "$repo_root/tests/systemd-service-contract.py" "$unit"
if grep -Fxq 'After=graphical-session.target' "$unit"; then
  printf '%s\n' 'The service must not order itself both before and after the graphical session.' >&2
  exit 1
fi
grep -Fq -- '--user restart linux-live-wallpaper.service' "$LLW_SYSTEMCTL_LOG"
grep -Fq -- '--user is-active --quiet linux-live-wallpaper.service' "$LLW_SYSTEMCTL_LOG"
grep -Fq -- '-S --needed base-devel cargo gtk4 gtk4-layer-shell libx11 plasma-workspace python qt6-declarative qt6-webengine wayland-utils webkitgtk-6.0 xdg-utils' "$LLW_PACMAN_LOG"
if rg -Fq 'wallpaper.example' "$checkout/docs/DEPLOYMENTS.md"; then
  printf '%s\n' 'Deployment ledger must not contain saved website URLs.' >&2
  exit 1
fi
if rg -Fq 'wallpaper.example' "$checkout/docs/QA_COMPANION.md"; then
  printf '%s\n' 'QA companion documentation must not contain saved website URLs.' >&2
  exit 1
fi

printf '%s\n' 'Deploy integration installed launchers, QA companion, icon, Plasma plugin, session hook, and service with spaced paths.'
