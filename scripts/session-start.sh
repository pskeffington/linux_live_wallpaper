#!/usr/bin/env bash
set -euo pipefail

[[ "${XDG_SESSION_TYPE:-}" == wayland ]] || exit 0
[[ -n "${WAYLAND_DISPLAY:-}" ]] || exit 0

environment_variables=(
  DISPLAY
  WAYLAND_DISPLAY
  XDG_SESSION_TYPE
  XDG_SESSION_DESKTOP
  XDG_CURRENT_DESKTOP
  XDG_RUNTIME_DIR
  DBUS_SESSION_BUS_ADDRESS
)
imported_variables=()
for name in "${environment_variables[@]}"; do
  if [[ -n "${!name:-}" ]]; then
    imported_variables+=("$name")
  fi
done

systemctl --user daemon-reload
if (( ${#imported_variables[@]} )); then
  systemctl --user import-environment "${imported_variables[@]}"
fi
systemctl --user reset-failed linux-live-wallpaper.service 2>/dev/null || true
systemctl --user restart linux-live-wallpaper.service
