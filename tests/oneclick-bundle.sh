#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf "$temporary_dir"' EXIT
bundle_dir="$temporary_dir/bundle with spaces"
fake_bin="$temporary_dir/bin"
mkdir -p "$fake_bin"
package="$temporary_dir/linux-live-wallpaper-0.1.0-1-x86_64.pkg.tar.zst"
new_package="$temporary_dir/linux-live-wallpaper-0.1.0-2-x86_64.pkg.tar.zst"
debug_package="$temporary_dir/linux-live-wallpaper-debug-0.1.0-9-x86_64.pkg.tar.zst"
printf '%s\n' 'package fixture' > "$package"
printf '%s\n' 'new package fixture' > "$new_package"
printf '%s\n' 'debug package fixture' > "$debug_package"
bash "$repo_root/scripts/build-oneclick-bundle.sh" "$new_package" "$bundle_dir"
bundle_package="$bundle_dir/$(basename "$new_package")"
bundle_archive="$(dirname "$bundle_dir")/linux-live-wallpaper-oneclick.tar.gz"
(cd "$(dirname "$bundle_archive")" && sha256sum --check "$(basename "$bundle_archive").sha256")
tar -tzf "$bundle_archive" | grep -Fxq './install-oneclick.sh'
tar -tzf "$bundle_archive" | grep -Fxq "./$(basename "$new_package")"
extracted_dir="$temporary_dir/extracted bundle"
mkdir -p "$extracted_dir"
tar -xzf "$bundle_archive" -C "$extracted_dir"
cp -- "$package" "$extracted_dir/"
cp -- "$debug_package" "$extracted_dir/"
bundle_package="$extracted_dir/$(basename "$new_package")"

cat > "$fake_bin/pacman" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$LLW_INSTALL_LOG"
MOCK
cat > "$fake_bin/sudo" <<'MOCK'
#!/usr/bin/env bash
exec "$@"
MOCK
cat > "$fake_bin/linux-live-wallpaper-setup" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" > "$LLW_SETUP_ARGS"
MOCK
chmod 0755 "$fake_bin"/*
export PATH="$fake_bin:/usr/bin:/bin"
export LLW_INSTALL_LOG="$temporary_dir/install.log"
export LLW_SETUP_ARGS="$temporary_dir/setup.args"
bash "$extracted_dir/install-oneclick.sh" --url 'https://wallpaper.example/feeds with spaces'

grep -Fxq -- "-U --needed $bundle_package" "$LLW_INSTALL_LOG"
grep -Fxq -- "--url https://wallpaper.example/feeds with spaces" "$LLW_SETUP_ARGS"
printf '%s\n' 'One-click bundle verified files, installed the package, and launched setup.'
