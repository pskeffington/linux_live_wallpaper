#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
mkdir -p "$temporary_dir/bin"
cat > "$temporary_dir/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_SYSTEMCTL_LOG"
exit "${LLW_SYSTEMCTL_EXIT:-0}"
MOCK
cat > "$temporary_dir/bin/timeout" <<'MOCK'
#!/usr/bin/env bash
shift 2
exec "$@"
MOCK
chmod 0755 "$temporary_dir/bin/systemctl" "$temporary_dir/bin/timeout"
export PATH="$temporary_dir/bin:$PATH"
export LLW_SYSTEMCTL_LOG="$temporary_dir/systemctl.log"
export XDG_RUNTIME_DIR="$temporary_dir/runtime"
export XDG_STATE_HOME="$temporary_dir/state"
export HOME="$temporary_dir/home"
mkdir -p "$XDG_RUNTIME_DIR" "$HOME"

bash "$repo_root/scripts/session-stop.sh"
grep -Fxq -- '--user stop linux-live-wallpaper.service' "$LLW_SYSTEMCTL_LOG"
[[ ! -e "$XDG_STATE_HOME/linux-live-wallpaper/logout-restore-failed" ]]

cat > "$temporary_dir/bin/linux-live-wallpaper" <<'MOCK'
#!/usr/bin/env bash
[[ "$1" == --restore-plasma-wallpaper ]]
exit 1
MOCK
chmod 0755 "$temporary_dir/bin/linux-live-wallpaper"
export LLW_BINARY="$temporary_dir/bin/linux-live-wallpaper"
export LLW_SYSTEMCTL_EXIT=1
if bash "$repo_root/scripts/session-stop.sh"; then
  printf '%s\n' 'Logout fallback should report failure when service stop fails.' >&2
  exit 1
fi
failure_file="$XDG_STATE_HOME/linux-live-wallpaper/logout-restore-failed"
grep -Fq 'Could not stop the wallpaper service' "$failure_file"
[[ "$(stat -c '%a' "$failure_file")" == 600 ]]
printf '%s\n' 'KDE logout hook stops the service and records restoration failures safely.'
