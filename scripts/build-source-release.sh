#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
tag="${1:-}"
output_dir="${2:-$repo_root/dist}"

if [[ ! "$tag" =~ ^v([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
  printf 'Expected a release tag like v0.1.0; got %s\n' "${tag:-<empty>}" >&2
  exit 2
fi
version="${BASH_REMATCH[1]}"
manifest_version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$repo_root/Cargo.toml" | head -n 1)"
[[ "$version" == "$manifest_version" ]] || {
  printf 'Tag version %s does not match Cargo.toml version %s\n' "$version" "$manifest_version" >&2
  exit 2
}
tag_ref="refs/tags/$tag"
git -C "$repo_root" rev-parse --verify --quiet "$tag_ref^{commit}" >/dev/null || {
  printf 'Release tag %s is not available locally\n' "$tag" >&2
  exit 2
}
[[ "$(git -C "$repo_root" cat-file -t "$tag_ref")" == tag ]] || {
  printf 'Release tag %s must be annotated\n' "$tag" >&2
  exit 2
}

mkdir -p "$output_dir"
archive="$output_dir/linux-live-wallpaper-$version.tar.gz"
checksum="$archive.sha256"
temporary_archive="$(mktemp "$output_dir/.linux-live-wallpaper-$version.XXXXXX")"
trap 'rm -f "$temporary_archive"' EXIT
git -C "$repo_root" archive --format=tar --prefix="linux-live-wallpaper-$version/" "$tag_ref" \
  | gzip -n > "$temporary_archive"
mv "$temporary_archive" "$archive"
trap - EXIT
chmod 0644 "$archive"
(
  cd "$output_dir"
  sha256sum "$(basename "$archive")" > "$(basename "$checksum")"
)
printf 'Created %s\n' "$archive"
printf 'Created %s\n' "$checksum"
