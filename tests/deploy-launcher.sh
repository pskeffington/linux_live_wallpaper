#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
script="$repo_root/scripts/garuda-deploy.sh"

# The installed desktop command uses Desktop Entry argument quoting, which
# differs from shell quoting. Exercise spaces, quotes and backslashes.
quote_function="$(sed -n '/^desktop_exec_quote()/,/^}/p' "$script")"
[[ -n "$quote_function" ]]
quoted="$(bash -c "$quote_function; desktop_exec_quote \"\$1\"" _ '/tmp/Wallpaper checkout/garuda"deploy\\helper.sh')"
expected='"/tmp/Wallpaper checkout/garuda\"deploy\\\\helper.sh"'
expected=${expected//\\\//}
[[ "$quoted" == "$expected" ]]

# The checked-in template must be usable before installation and contain no
# developer-specific checkout path.
if rg -n '^Exec=.*(/path/to/|/home/)' "$repo_root/data/linux-live-wallpaper-deploy.desktop"; then
  printf '%s\n' 'Deploy launcher template contains a machine-specific path.' >&2
  exit 1
fi

grep -Fxq 'Exec=bash linux-live-wallpaper-deploy install' \
  "$repo_root/data/linux-live-wallpaper-deploy.desktop"
printf '%s\n' 'Deploy launcher template and Desktop Entry path quoting verified.'
