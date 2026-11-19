#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  printf 'Usage: share-url.sh URL\n' >&2
  exit 2
fi

url="$1"
case "$url" in
  http://*|https://*|file://*) ;;
  *)
    printf 'Only http://, https://, and file:// URLs can be shared.\n' >&2
    exit 2
    ;;
esac

encoded_url="$(python3 -c 'import sys; print(sys.argv[1].encode().hex())' "$url")"
exec xdg-open "linux-live-wallpaper:add?urlhex=${encoded_url}"
