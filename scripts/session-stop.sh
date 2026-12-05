#!/usr/bin/env bash
set -euo pipefail

# KDE runs this hook during logout. Keep the stop bounded because the user
# manager may already be shutting down, then make one direct restoration
# attempt if its bus is gone. This also covers service-manager teardown races.
runtime_dir="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
state_dir="${XDG_STATE_HOME:-${HOME:-}/.local/state}/linux-live-wallpaper"
failure_file="${state_dir}/logout-restore-failed"
binary="${LLW_BINARY:-/usr/bin/linux-live-wallpaper}"

if command -v timeout >/dev/null 2>&1 \
  && timeout --signal=TERM 8s systemctl --user stop linux-live-wallpaper.service; then
  rm -f "$failure_file"
  exit 0
fi

if [[ -x "$binary" ]] && "$binary" --restore-plasma-wallpaper; then
  rm -f "$failure_file"
  exit 0
fi

install -d -m 0700 "$state_dir" 2>/dev/null || exit 1
umask 077
printf 'Could not stop the wallpaper service or restore Plasma wallpaper during logout.\n' \
  > "$failure_file"
exit 1
