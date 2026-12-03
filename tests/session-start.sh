#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
mkdir -p "$temporary_dir/bin"
cat > "$temporary_dir/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_SYSTEMCTL_LOG"
MOCK
chmod 0755 "$temporary_dir/bin/systemctl"

env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  WAYLAND_DISPLAY=wayland-test \
  XDG_SESSION_TYPE=wayland \
  XDG_SESSION_DESKTOP=plasma \
  XDG_CURRENT_DESKTOP=KDE \
  XDG_RUNTIME_DIR=/run/user/1000 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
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
  export WAYLAND_DISPLAY=wayland-delayed
}
BASH_ENV
env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  BASH_ENV="$temporary_dir/bash-env" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  LLW_SESSION_READY_TIMEOUT_SECONDS=1 \
  XDG_SESSION_TYPE=wayland \
  bash "$repo_root/scripts/session-start.sh"
grep -q -- '--user import-environment WAYLAND_DISPLAY XDG_SESSION_TYPE$' "$temporary_dir/calls.log"
grep -q -- '--user restart linux-live-wallpaper.service$' "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
if env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  LLW_SESSION_READY_TIMEOUT_SECONDS=0 \
  XDG_SESSION_TYPE=wayland \
  bash "$repo_root/scripts/session-start.sh" 2>"$temporary_dir/timeout.log"; then
  printf 'Expected startup to fail when Wayland never becomes ready.\n' >&2
  exit 1
fi
grep -q 'Wayland display was not available' "$temporary_dir/timeout.log"
test ! -s "$temporary_dir/calls.log"

: > "$temporary_dir/calls.log"
env -i \
  PATH="$temporary_dir/bin:/usr/bin:/bin" \
  LLW_SYSTEMCTL_LOG="$temporary_dir/calls.log" \
  XDG_SESSION_TYPE=x11 \
  WAYLAND_DISPLAY=wayland-test \
  bash "$repo_root/scripts/session-start.sh"
test ! -s "$temporary_dir/calls.log"
