#!/usr/bin/env bash
set -euo pipefail

[[ "${XDG_SESSION_TYPE:-}" == wayland ]] || exit 0

# KDE's phase-2 autostart can start before the Wayland socket is ready. If the
# hook did not inherit WAYLAND_DISPLAY, discover it only when exactly one live
# socket exists for this user; never guess between concurrent sessions.
ready_timeout_seconds="${LLW_SESSION_READY_TIMEOUT_SECONDS:-30}"
if [[ ! "$ready_timeout_seconds" =~ ^[0-9]+$ ]]; then
  printf 'Invalid LLW_SESSION_READY_TIMEOUT_SECONDS: %s\n' "$ready_timeout_seconds" >&2
  exit 2
fi
if [[ -z "${XDG_RUNTIME_DIR:-}" ]]; then
  XDG_RUNTIME_DIR="/run/user/$(id -u)"
  export XDG_RUNTIME_DIR
fi
display_ready=false
ambiguous_display=false
for ((attempt = 0; attempt <= ready_timeout_seconds * 10; attempt++)); do
  if [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
    if [[ "$WAYLAND_DISPLAY" == /* ]]; then
      display_socket="$WAYLAND_DISPLAY"
    else
      display_socket="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
    fi
    if [[ -S "$display_socket" ]]; then
      display_ready=true
      break
    fi
  else
    socket_count=0
    discovered_display=""
    for display_socket in "$XDG_RUNTIME_DIR"/wayland-*; do
      [[ -S "$display_socket" ]] || continue
      ((socket_count += 1))
      discovered_display="${display_socket##*/}"
    done
    if (( socket_count == 1 )); then
      WAYLAND_DISPLAY="$discovered_display"
      export WAYLAND_DISPLAY
      display_ready=true
      break
    fi
    if (( socket_count > 1 )); then
      ambiguous_display=true
    fi
  fi
  (( attempt < ready_timeout_seconds * 10 )) && sleep 0.1
done
if [[ "$display_ready" != true ]]; then
  if [[ "$ambiguous_display" == true ]]; then
    printf 'Multiple Wayland sockets were found in %s; refusing to guess the active session.\n' \
      "$XDG_RUNTIME_DIR" >&2
  elif [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
    printf 'Wayland socket %s was not ready after %s seconds.\n' \
      "$WAYLAND_DISPLAY" "$ready_timeout_seconds" >&2
  else
    printf 'Wayland display was not available after %s seconds.\n' \
      "$ready_timeout_seconds" >&2
  fi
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
