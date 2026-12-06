#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

cargo fmt --all -- --check
cargo fetch --locked
for script in scripts/*.sh tests/*.sh; do
  bash -n "$script"
done
bash -n scripts/linux-live-wallpaper-setup
bash -n scripts/session-stop.sh

bash tests/controller-close-behavior.sh
bash tests/kwin-probe-contract.sh
bash tests/session-start.sh
bash tests/session-stop.sh
bash tests/deploy-launcher.sh
bash tests/deploy-install.sh
bash tests/oneclick-setup.sh
bash tests/oneclick-bundle.sh
bash tests/garuda-remove-safety.sh
python tests/aur-workflow-contract.py
bash tests/source-release.sh
bash tests/arch-release-package.sh
bash tests/arch-vcs-metadata.sh

desktop-file-validate data/*.desktop
xmllint --noout data/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg
python -m json.tool data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/metadata.json > /dev/null
python -m json.tool data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json > /dev/null
xmllint --noout data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml
qt6_qmllint="${QT6_QMLLINT:-/usr/lib/qt6/bin/qmllint}"
[[ -x "$qt6_qmllint" ]] || { echo "Qt 6 qmllint is missing; install qt6-declarative." >&2; exit 1; }
"$qt6_qmllint" \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/config.qml
if rg -n 'FileSystemWatcher' data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml; then
  echo "Wallpaper QML must not use the unavailable FileSystemWatcher type" >&2
  exit 1
fi
if rg -n '^\s*focusOnNavigationEnabled:' data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml; then
  echo "focusOnNavigationEnabled belongs to WebEngineView.settings, not WebEngineView" >&2
  exit 1
fi
rg -q '^\s*settings\.focusOnNavigationEnabled:' \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml
if rg -n 'XMLHttpRequest|StandardPaths\.ConfigLocation|file://.*plasma-(state|paused|browsing|tls|command)' \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml; then
  echo "Wallpaper QML must use the Plasma configuration API, not local-file XHR" >&2
  exit 1
fi
python tests/plasma-config-contract.py \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/config/main.xml \
  data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml
python tests/plasma-layer-contract.py
QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner \
  -input tests/tst-plasma-url-utils.qml
QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner \
  -input tests/tst-plasma-config-ui.qml
if rg -n '^\s*acceptedButtons:' data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/main.qml; then
  echo "acceptedButtons is not a WebEngineView property" >&2
  exit 1
fi
plasma_package_root="$(mktemp -d)"
trap 'rm -rf "$plasma_package_root"' EXIT
kpackagetool6 --type Plasma/Wallpaper --packageroot "$plasma_package_root" \
  --install data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine
kpackagetool6 --type Plasma/Wallpaper --packageroot "$plasma_package_root" --list \
  | grep -Fxq 'io.github.pskeffington.linux-live-wallpaper-webengine'
test -f "$plasma_package_root/io.github.pskeffington.linux-live-wallpaper-webengine/metadata.json"
test -f "$plasma_package_root/io.github.pskeffington.linux-live-wallpaper-webengine/contents/ui/url-utils.js"

cargo test --locked
cargo test --release --frozen
cargo clippy --all-targets --locked
cargo build --release --locked
bash tests/cargo-sbom.sh
