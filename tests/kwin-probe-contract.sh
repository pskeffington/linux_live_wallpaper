#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
probe_dir="$repo_root/diagnostics/kwin-layer-lifecycle-probe"
metadata="$probe_dir/metadata.json"
script="$probe_dir/contents/code/main.js"

python - "$metadata" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as metadata_file:
    metadata = json.load(metadata_file)

assert metadata["KPackageStructure"] == "KWin/Script"
assert metadata["X-Plasma-API"] == "javascript"
assert metadata["X-Plasma-MainScript"] == "code/main.js"
assert metadata["KPlugin"]["Id"] == "io.github.pskeffington.linux-live-wallpaper-probe"
PY

grep -Fq 'workspace.windowAdded.connect' "$script"
grep -Fq 'workspace.windowRemoved.connect' "$script"
grep -Fq 'window.windowShown.connect' "$script"
grep -Fq 'window.windowHidden.connect' "$script"
grep -Fq 'window.outputChanged.connect' "$script"
grep -Fq 'value.endsWith("/" + targetAppId + ".desktop")' "$script"
if grep -Eq 'workspace\.window(Shown|Hidden)\.connect' "$script"; then
  printf '%s\n' 'KWin shown/hidden signals belong to each window, not the workspace.' >&2
  exit 1
fi

app_id="$(sed -n 's/.*application_id("\([^"]*\)").*/\1/p' "$repo_root/src/main.rs" | head -n 1)"
target_app_id="$(sed -n 's/.*var targetAppId = "\([^"]*\)";.*/\1/p' "$script")"
[[ -n "$app_id" && "$app_id" == "$target_app_id" ]] || {
  printf 'Probe app ID %s does not match application ID %s.\n' "$target_app_id" "$app_id" >&2
  exit 1
}

if grep -Eq 'wallpaperPlugin|evaluateScript|kwriteconfig6|setVisible|closeWindow' "$script"; then
  printf '%s\n' 'The lifecycle probe must remain read-only.' >&2
  exit 1
fi

printf '%s\n' 'KWin probe metadata, lifecycle signal placement, application ID, and read-only contract verified.'
