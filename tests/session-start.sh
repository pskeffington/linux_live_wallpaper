#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
mkdir -p "$temporary_dir/bin"
cat > "$temporary_dir/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_SYSTEMCTL_LOG"
MOCK
chmod 0755 "$temporary_dir/bin/systemctl"
cat > "$temporary_dir/socket-server.py" <<'PY'
import socket
import sys
import time

with socket.socket(socket.AF_UNIX) as server:
    server.bind(sys.argv[1])
    server.listen()
    time.sleep(10)
PY
socket_pids=()
cleanup() {
  for pid in "${socket_pids[@]}"; do
    kill "$pid" 2>/dev/null || true
  done
  rm -rf "$temporary_dir"
}
trap cleanup EXIT

start_socket() {
  if [[ -n "${LLW_TEST_WAYLAND_SOCKET:-}" ]]; then
    ln -s "$LLW_TEST_WAYLAND_SOCKET" "$1"
    return 0
  fi
  /usr/bin/python3 "$temporary_dir/socket-server.py" "$1" &
  socket_pids+=("$!")
  for _ in {1..100}; do
    [[ -S "$1" ]] && return 0
    /usr/bin/sleep 0.01
  done
  printf 'Wayland socket did not appear: %s\n' "$1" >&2
  return 1
}

runtime_dir="$temporary_dir/runtime"
mkdir -p "$runtime_dir"
start_socket "$runtime_dir/wayland-test"

env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  WAYLAND_DISPLAY=wayland-test \
  XDG_SESSION_TYPE=wayland \
  XDG_SESSION_DESKTOP=plasma \
  XDG_CURRENT_DESKTOP=KDE \
  XDG_RUNTIME_DIR="$runtime_dir" \
  DBUS_SESSION_BUS_ADDRESS="unix:path=$runtime_dir/bus" \
  bash "$repo_root/scripts/session-start.sh"

cat > "$temporary_dir/expected.log" <<'EXPECTED'
--user daemon-reload
--user import-environment WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_SESSION_DESKTOP XDG_CURRENT_DESKTOP XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS
--user reset-failed linux-live-wallpaper.service
--user restart linux-live-wallpaper.service
EXPECTED
diff -u "$temporary_dir/expected.log" "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
cat > "$temporary_dir/bash-env" <<'BASH_ENV'
sleep() {
  if [[ -n "${LLW_TEST_WAYLAND_SOCKET:-}" ]]; then
    ln -s "$LLW_TEST_WAYLAND_SOCKET" "$LLW_RUNTIME_DIR/wayland-delayed"
  else
    /usr/bin/python3 "$LLW_SOCKET_SERVER" "$LLW_RUNTIME_DIR/wayland-delayed" &
    socket_server_pid=$!
    printf '%s\n' "$socket_server_pid" > "$LLW_RUNTIME_DIR/server.pid"
  fi
  for _ in {1..100}; do
    [[ -S "$LLW_RUNTIME_DIR/wayland-delayed" ]] && return 0
    /usr/bin/sleep 0.01
  done
  return 1
}
BASH_ENV
delayed_runtime_dir="$temporary_dir/runtime-delayed"
mkdir -p "$delayed_runtime_dir"
env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  BASH_ENV="$temporary_dir/bash-env" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  LLW_SOCKET_SERVER="$temporary_dir/socket-server.py" \
  LLW_TEST_WAYLAND_SOCKET="${LLW_TEST_WAYLAND_SOCKET:-}" \
  LLW_RUNTIME_DIR="$delayed_runtime_dir" \
  LLW_SESSION_READY_TIMEOUT_SECONDS=1 \
  XDG_RUNTIME_DIR="$delayed_runtime_dir" \
  XDG_SESSION_TYPE=wayland \
  bash "$repo_root/scripts/session-start.sh"
if [[ -f "$delayed_runtime_dir/server.pid" ]]; then
  kill "$(cat "$delayed_runtime_dir/server.pid")" 2>/dev/null || true
fi
grep -q -- '--user import-environment WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_RUNTIME_DIR$' "$temporary_dir/calls.log"
grep -q -- '--user restart linux-live-wallpaper.service$' "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
timeout_runtime_dir="$temporary_dir/runtime-timeout"
mkdir -p "$timeout_runtime_dir"
if env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  LLW_SESSION_READY_TIMEOUT_SECONDS=0 \
  XDG_RUNTIME_DIR="$timeout_runtime_dir" \
  XDG_SESSION_TYPE=wayland \
  bash "$repo_root/scripts/session-start.sh" 2>"$temporary_dir/timeout.log"; then
  printf 'Expected startup to fail when Wayland never becomes ready.\n' >&2
  exit 1
fi
grep -q 'Wayland display was not available' "$temporary_dir/timeout.log"
test ! -s "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
ambiguous_runtime_dir="$temporary_dir/runtime-ambiguous"
mkdir -p "$ambiguous_runtime_dir"
start_socket "$ambiguous_runtime_dir/wayland-a"
start_socket "$ambiguous_runtime_dir/wayland-b"
if env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  LLW_SESSION_READY_TIMEOUT_SECONDS=0 \
  XDG_RUNTIME_DIR="$ambiguous_runtime_dir" \
  XDG_SESSION_TYPE=wayland \
  bash "$repo_root/scripts/session-start.sh" 2>"$temporary_dir/ambiguous.log"; then
  printf 'Expected startup to reject ambiguous Wayland sockets.\n' >&2
  exit 1
fi
grep -q 'refusing to guess the active session' "$temporary_dir/ambiguous.log"
test ! -s "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  XDG_SESSION_TYPE=x11 \
  WAYLAND_DISPLAY=wayland-test \
  bash "$repo_root/scripts/session-start.sh"
test ! -s "$temporary_dir/calls.log"
