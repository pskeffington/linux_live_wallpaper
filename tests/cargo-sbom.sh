#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
generator="$repo_root/scripts/generate-cargo-sbom.py"
sbom="$repo_root/sbom/linux-live-wallpaper.spdx.json"
temporary_sbom="$(mktemp)"
trap 'rm -f "$temporary_sbom"' EXIT

python "$generator" --check --output "$sbom"
created="$(python -c 'import json,sys; print(json.load(open(sys.argv[1]))["creationInfo"]["created"])' "$sbom")"
python "$generator" --output "$temporary_sbom" --created "$created"
cmp --silent "$sbom" "$temporary_sbom"
cp "$sbom" "$temporary_sbom"
python - "$temporary_sbom" <<'PY'
import json
import sys
from pathlib import Path

path = Path(sys.argv[1])
document = json.loads(path.read_text(encoding="utf-8"))
document["packages"][1]["licenseDeclared"] = "NOASSERTION"
path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
PY

if output="$(python "$generator" --check --output "$temporary_sbom" 2>&1)"; then
  echo "SBOM verification accepted a modified inventory." >&2
  exit 1
fi
case "$output" in
  *"is stale"*) printf '%s\n' "SBOM verification rejected changed package metadata." ;;
  *) printf '%s\n' "$output" >&2; exit 1 ;;
esac
