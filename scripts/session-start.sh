#!/usr/bin/env bash
set -euo pipefail

[[ "${XDG_SESSION_TYPE:-}" == wayland ]] || exit 0

# KDE's phase-2 autostart can run before the compositor exports its display to
# this process. Wait for the session environment instead of silently skipping
# startup during that race.
ready_timeout_seconds="${LLW_SESSION_READY_TIMEOUT_SECONDS:-30}"
if [[ ! "$ready_timeout_seconds" =~ ^[0-9]+$ ]]; then
  printf 'Invalid LLW_SESSION_READY_TIMEOUT_SECONDS: %s\n' "$ready_timeout_seconds" >&2
  exit 2
fi
for ((attempt = 0; attempt < ready_timeout_seconds * 10; attempt++)); do
  [[ -n "${WAYLAND_DISPLAY:-}" ]] && break
  sleep 0.1
done
if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then
  printf 'Wayland display was not available after %s seconds; skipping wallpaper startup.\n' \
    "$ready_timeout_seconds" >&2
  exit 1
fi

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
