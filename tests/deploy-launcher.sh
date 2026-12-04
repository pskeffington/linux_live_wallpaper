#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
script="$repo_root/scripts/garuda-deploy.sh"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT

# The installed desktop command uses Desktop Entry argument quoting, which
# differs from shell quoting. Exercise spaces, quotes and backslashes.
quote_function="$(sed -n '/^desktop_exec_quote()/,/^}/p' "$script")"
[[ -n "$quote_function" ]]
rewrite_function="$(sed -n '/^rewrite_desktop_entry_key()/,/^}/p' "$script")"
[[ -n "$rewrite_function" ]]

probe_executable="$temporary_dir/Wallpaper checkout/executable"
mkdir -p "${probe_executable%/*}"
cat > "$probe_executable" <<'PROBE'
#!/usr/bin/env bash
printf '%s\n' "$#" > "$LLW_ARGV_CAPTURE.count"
printf '%s\n' "$@" > "$LLW_ARGV_CAPTURE"
PROBE
chmod 0755 "$probe_executable"

quoted="$(bash -c "$quote_function; desktop_exec_quote \"\$1\"" _ "$probe_executable")"
special_value='/tmp/Wall "quote" dollar$ backtick` backslash\ percent%'
special_quoted="$(bash -c "$quote_function; desktop_exec_quote \"\$1\"" _ "$special_value")"
python3 - "$special_quoted" "$special_value" <<'PY'
import sys

actual, value = sys.argv[1:]
escaped = {
    "\\": "\\" * 4,
    '"': "\\" * 3 + '"',
    "$": "\\" * 2 + "$",
    "`": "\\" * 2 + "`",
    "%": "%%",
}
expected = '"' + "".join(escaped.get(character, character) for character in value) + '"'
if actual != expected:
    raise SystemExit(f"Desktop Entry Exec escaping mismatch: {actual!r} != {expected!r}")
PY
desktop_file="$temporary_dir/launcher.desktop"
cat > "$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=Desktop Entry argument probe
Exec=$quoted %u
Terminal=false
Actions=KeepAction;

[Desktop Action KeepAction]
Name=Keep this action
Exec=/usr/bin/true
EOF
desktop-file-validate "$desktop_file"
export LLW_ARGV_CAPTURE="$temporary_dir/argv"
gio launch "$desktop_file" 'https://example.invalid/path%20with%20space'
for _ in {1..100}; do
  [[ -f "$LLW_ARGV_CAPTURE" ]] && break
  sleep 0.05
done
test "$(cat "$LLW_ARGV_CAPTURE.count")" = 1
test "$(cat "$LLW_ARGV_CAPTURE")" = 'https://example.invalid/path%20with%20space'

rewrite_test_functions='die() { printf "%s\n" "$*" >&2; exit 2; }'
bash -c "$rewrite_test_functions"$'\n'"$quote_function"$'\n'"$rewrite_function"$'\n''rewrite_desktop_entry_key "$1" Exec "$2"' _ "$desktop_file" "$quoted %u"
grep -Fxq "Exec=$quoted %u" "$desktop_file"
grep -Fxq 'Exec=/usr/bin/true' "$desktop_file"

# The checked-in template must be usable before installation and contain no
# developer-specific checkout path.
if rg -n '^Exec=.*(/path/to/|/home/)' "$repo_root/data/linux-live-wallpaper-deploy.desktop"; then
  printf '%s\n' 'Deploy launcher template contains a machine-specific path.' >&2
  exit 1
fi

grep -Fxq 'Exec=bash linux-live-wallpaper-deploy install' \
  "$repo_root/data/linux-live-wallpaper-deploy.desktop"
grep -Fxq 'Categories=Utility;' "$repo_root/data/linux-live-wallpaper-deploy.desktop"
grep -Fxq 'Keywords=wallpaper;deploy;install;update;Plasma;' \
  "$repo_root/data/linux-live-wallpaper-deploy.desktop"
printf '%s\n' 'Installed Desktop Entry paths preserve special characters and launcher arguments.'
