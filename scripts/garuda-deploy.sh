#!/usr/bin/env bash
set -euo pipefail

app_name="linux-live-wallpaper"
bin_dir="${HOME}/.local/bin"
unit_dir="${HOME}/.config/systemd/user"
unit_file="${unit_dir}/linux-live-wallpaper.service"
binary="${bin_dir}/${app_name}"
qa_binary="${bin_dir}/linux-live-wallpaper-qa"
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
desktop_dir="${HOME}/.local/share/applications"
desktop_file="${desktop_dir}/io.github.pskeffington.LinuxLiveWallpaper.desktop"
qa_desktop_file="${desktop_dir}/io.github.pskeffington.LinuxLiveWallpaperQA.desktop"
legacy_desktop_file="${desktop_dir}/linux-live-wallpaper.desktop"
share_desktop_file="${desktop_dir}/linux-live-wallpaper-share.desktop"
deploy_desktop_file="${desktop_dir}/linux-live-wallpaper-deploy.desktop"
autostart_dir="${HOME}/.config/autostart"
autostart_file="${autostart_dir}/linux-live-wallpaper-session.desktop"
session_start_script="${bin_dir}/linux-live-wallpaper-session"
session_stop_script="${bin_dir}/linux-live-wallpaper-session-stop"
session_shutdown_file="${HOME}/.config/plasma-workspace/shutdown/linux-live-wallpaper.sh"
icon_source="${repo_root}/data/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg"
icon_file="${HOME}/.local/share/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg"
plasma_wallpaper_source="${repo_root}/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper"
plasma_wallpaper_dir="${HOME}/.local/share/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper"
native_plasma_source="${repo_root}/data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine"
native_plasma_dir="${HOME}/.local/share/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine"
plasma_desktop_config="${XDG_CONFIG_HOME:-${HOME}/.config}/plasma-org.kde.plasma.desktop-appletsrc"
plasma_wallpaper_id="io.github.pskeffington.linux-live-wallpaper"
native_plasma_id="io.github.pskeffington.linux-live-wallpaper-webengine"

usage() {
  cat <<'EOF'
Usage: scripts/garuda-deploy.sh <preflight|install|remove|run|status|diagnose> [--url URL] [--monitor INDEX] [--allow-self-signed HOST]

preflight Check the active layer-shell protocol and native libraries without changes.
install  Build and install the binary, service, and KDE session autostart hook.
remove   Stop/disable the service and remove app files created by this script.
run      Run the app in the current Wayland session with the native controller.
status   Show the user service status.
diagnose Show login session, autostart, service, and recent log diagnostics.

Options:
  --url URL  install: add URL to persistent sources before enabling.
             run: use URL temporarily for this session.
             Without --url, existing saved sources are used.
  --monitor INDEX
             Select a zero-based GDK monitor for install or run.
  --allow-self-signed HOST
             Trust only unknown-CA certificate errors for HOST. Repeatable.
EOF
}

die() { printf '%s\n' "$*" >&2; exit 2; }

record_successful_deployment() {
  local timestamp revision branch source_state artifact_sha distro desktop source_count service_state
  timestamp="$(date --iso-8601=seconds)"
  revision="$(git -C "$repo_root" rev-parse --short HEAD 2>/dev/null || printf 'unknown')"
  branch="$(git -C "$repo_root" branch --show-current 2>/dev/null || printf 'unknown')"
  if [[ -n "$(git -C "$repo_root" status --porcelain 2>/dev/null)" ]]; then
    source_state="working tree modified"
  else
    source_state="clean working tree"
  fi
  artifact_sha="$(sha256sum "$binary" | awk '{print $1}')"
  distro="Linux"
  if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    distro="${PRETTY_NAME:-${NAME:-Linux}}"
  fi
  desktop="${XDG_CURRENT_DESKTOP:-unknown} (${XDG_SESSION_TYPE:-unknown})"
  source_count="$("$binary" --list | awk 'NF { count++ } END { print count + 0 }')"
  service_state="$(systemctl --user is-active linux-live-wallpaper.service 2>/dev/null || true)"
  if ! {
    printf '\n### %s\n\n' "$timestamp"
    printf -- '- **Result:** install completed; user service `%s`\n' "${service_state:-enabled for next graphical login}"
    printf -- '- **System:** %s; %s; monitor `%s`\n' "$distro" "$desktop" "${monitor_index:-default}"
    printf -- '- **Source:** `%s` on `%s` (%s)\n' "$revision" "$branch" "$source_state"
    printf -- '- **Artifact SHA-256:** `%s`\n' "$artifact_sha"
    printf -- '- **Saved websites:** %s (URLs omitted)\n' "$source_count"
  } >> "$repo_root/docs/DEPLOYMENTS.md"; then
    printf 'Deployment succeeded, but could not append to %s.\n' "$repo_root/docs/DEPLOYMENTS.md" >&2
    return 0
  fi
  printf 'Recorded deployment success in %s.\n' "$repo_root/docs/DEPLOYMENTS.md"
}

verify_tray_registration() {
  command -v busctl >/dev/null || die "busctl is required to verify the KDE system tray registration."
  local attempt items item bus_name object_path item_id
  for attempt in {1..15}; do
    items="$(busctl --user get-property org.kde.StatusNotifierWatcher /StatusNotifierWatcher org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems 2>/dev/null || true)"
    while IFS= read -r item; do
      [[ -n "$item" ]] || continue
      bus_name="${item%/*}"
      object_path="/${item#*/}"
      item_id="$(busctl --user get-property "$bus_name" "$object_path" org.kde.StatusNotifierItem Id 2>/dev/null || true)"
      [[ "$item_id" == *linux-live-wallpaper* ]] && return 0
    done < <(awk -F '"' '{ for (i = 2; i <= NF; i += 2) print $i }' <<<"$items")
    sleep 0.2
  done
  die "The wallpaper service is active, but its icon did not register with the KDE system tray. Check journalctl --user -u linux-live-wallpaper.service."
}

[[ $# -ge 1 ]] || { usage >&2; exit 2; }
action="$1"
shift
url=""
monitor_index=""
tls_hosts=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --url)
      [[ $# -ge 2 ]] || die "--url requires a URL"
      url="$2"
      shift 2
      ;;
    --monitor)
      [[ $# -ge 2 ]] || die "--monitor requires an index"
      monitor_index="$2"
      shift 2
      ;;
    --allow-self-signed)
      [[ $# -ge 2 ]] || die "--allow-self-signed requires a host"
      tls_hosts+=("$2")
      shift 2
      ;;
    --help|-h)
      usage
      exit 0
      ;;
    *)
      die "Unknown argument: $1"
      ;;
  esac
done

if [[ -n "$monitor_index" && ! "$monitor_index" =~ ^[0-9]+$ ]]; then
  die "Invalid monitor index: $monitor_index"
fi

for host in "${tls_hosts[@]}"; do
  [[ "$host" =~ ^[A-Za-z0-9][A-Za-z0-9.-]*$ ]] || die "Invalid TLS host: $host"
done

check_wayland() {
  [[ "${XDG_SESSION_TYPE:-}" == wayland ]] || die "Start this from a Garuda Wayland session (XDG_SESSION_TYPE=wayland)."
  command -v wayland-info >/dev/null || die "wayland-info is missing; install dependencies with bash scripts/install-arch-deps.sh."
  local protocols
  protocols="$(wayland-info 2>/dev/null)" || die "Could not query the active Wayland compositor."
  [[ "$protocols" == *zwlr_layer_shell_v1* ]] || die "This compositor does not advertise zwlr_layer_shell_v1; Linux Live Wallpaper needs a layer-shell-capable Wayland session."
}

check_native_deps() {
  command -v pkg-config >/dev/null || die "pkg-config is missing; install dependencies with bash scripts/install-arch-deps.sh."
  local missing=()
  for package in gtk4 gtk4-x11 webkitgtk-6.0 x11; do
    pkg-config --exists "$package" || missing+=("$package")
  done
  pkg-config --exists gtk4-layer-shell-0 || missing+=("gtk4-layer-shell")
  (( ${#missing[@]} == 0 )) || die "Missing native development/runtime packages: ${missing[*]}. Run bash scripts/install-arch-deps.sh."
}

add_url() {
  [[ -n "$url" ]] || return 0
  "$binary" --add "$url"
}

ensure_plasma_wallpaper_not_selected() {
  [[ -r "$plasma_desktop_config" ]] || return 0
  if grep -Fq "wallpaperplugin=$plasma_wallpaper_id" "$plasma_desktop_config" \
    || grep -Fq "wallpaperplugin=$native_plasma_id" "$plasma_desktop_config"; then
    die "A Linux Live Wallpaper Plasma wallpaper is selected. Choose another wallpaper type on every desktop before removing Linux Live Wallpaper."
  fi
}

desktop_exec_quote() {
  # Desktop Entry Exec arguments use their own quoting rules, not shell quoting.
  local value="$1" escaped="" character index
  [[ "$value" != *"="* ]] || die "Desktop Entry executable paths cannot contain '=': $value"
  [[ "$value" != *$'\n'* && "$value" != *$'\t'* ]] || die "Desktop Entry executable paths cannot contain tabs or newlines."
  for ((index = 0; index < ${#value}; index++)); do
    character="${value:index:1}"
    case "$character" in
      \\) escaped+='\\\\' ;;
      '"') escaped+='\\\"' ;;
      '$') escaped+='\\$' ;;
      '`') escaped+='\\`' ;;
      '%') escaped+='%%' ;;
      *) escaped+="$character" ;;
    esac
  done
  printf '"%s"' "$escaped"
}

rewrite_desktop_entry_key() {
  local desktop_file="$1" key="$2" value="$3" temporary_file in_main_entry=false found=false
  temporary_file="$(mktemp "${desktop_file}.XXXXXX")"
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in
      '[Desktop Entry]') in_main_entry=true ;;
      '['*']') in_main_entry=false ;;
    esac
    if [[ "$in_main_entry" == true && "$line" == "$key="* ]]; then
      if [[ "$found" == true ]]; then
        rm -f "$temporary_file"
        die "Desktop entry $desktop_file has multiple $key keys in [Desktop Entry]."
      fi
      printf '%s=%s\n' "$key" "$value" >> "$temporary_file"
      found=true
    else
      printf '%s\n' "$line" >> "$temporary_file"
    fi
  done < "$desktop_file"
  if [[ "$found" != true ]]; then
    rm -f "$temporary_file"
    die "Desktop entry $desktop_file has no $key key in [Desktop Entry]."
  fi
  chmod --reference="$desktop_file" "$temporary_file"
  mv -f -- "$temporary_file" "$desktop_file"
}

case "$action" in
  preflight)
    check_wayland
    check_native_deps
    printf '%s\n' "Wayland layer shell and native build/runtime dependencies are ready."
    ;;
  install)
    check_wayland
    if command -v pacman >/dev/null 2>&1 && [[ -e /etc/arch-release ]]; then
      bash "$repo_root/scripts/install-arch-deps.sh"
    fi
    check_native_deps
    command -v cargo >/dev/null || die "Install Rust/Cargo first: bash scripts/install-arch-deps.sh"
    command -v systemctl >/dev/null || die "systemctl is required for the user service."
    target_dir="${CARGO_TARGET_DIR:-target}"
    if [[ "$target_dir" != /* ]]; then
      target_dir="$repo_root/$target_dir"
    fi
    (cd "$repo_root" && CARGO_TARGET_DIR="$target_dir" cargo build --release --locked)
    built_binary="$target_dir/release/$app_name"
    [[ -x "$built_binary" ]] || die "The release binary was not produced by cargo build."
    built_qa_binary="$target_dir/release/linux-live-wallpaper-qa"
    [[ -x "$built_qa_binary" ]] || die "The QA companion binary was not produced by cargo build."
    if [[ -n "$url" ]]; then
      "$built_binary" --add "$url"
    fi
    sources="$("$built_binary" --list)"
    if [[ -z "${sources//[[:space:]]/}" ]]; then
      printf 'Website URL to use as your live wallpaper: '
      IFS= read -r url || die "Could not read a website URL."
      [[ -n "$url" ]] || die "A website URL is required for first setup."
      "$built_binary" --add "$url"
      sources="$("$built_binary" --list)"
      [[ -n "${sources//[[:space:]]/}" ]] || die "The wallpaper URL was not saved."
    fi
    systemctl --user stop linux-live-wallpaper.service 2>/dev/null || true
    install -Dm755 "$built_binary" "$binary"
    install -Dm755 "$built_qa_binary" "$qa_binary"
    install -Dm644 "$repo_root/data/linux-live-wallpaper.desktop" "$desktop_file"
    binary_exec="$(desktop_exec_quote "$binary")"
    rewrite_desktop_entry_key "$desktop_file" Exec "$binary_exec %u"
    install -Dm644 "$repo_root/data/linux-live-wallpaper-qa.desktop" "$qa_desktop_file"
    qa_binary_exec="$(desktop_exec_quote "$qa_binary")"
    rewrite_desktop_entry_key "$qa_desktop_file" Exec "$qa_binary_exec"
    rm -f "$legacy_desktop_file"
    install -Dm644 "$repo_root/data/linux-live-wallpaper-share.desktop" "$share_desktop_file"
    install -Dm755 "$repo_root/scripts/share-url.sh" "${bin_dir}/linux-live-wallpaper-share"
    share_exec="$(desktop_exec_quote "${bin_dir}/linux-live-wallpaper-share")"
    rewrite_desktop_entry_key "$share_desktop_file" Exec "$share_exec %u"
    install -Dm644 "$icon_source" "$icon_file"
    install -Dm644 "$plasma_wallpaper_source/metadata.json" "$plasma_wallpaper_dir/metadata.json"
    install -Dm644 "$plasma_wallpaper_source/contents/ui/main.qml" "$plasma_wallpaper_dir/contents/ui/main.qml"
    native_plasma_installed=false
    if [[ -f "$native_plasma_source/metadata.json" ]]; then
      install -Dm644 "$native_plasma_source/metadata.json" "$native_plasma_dir/metadata.json"
      install -Dm644 "$native_plasma_source/contents/ui/main.qml" "$native_plasma_dir/contents/ui/main.qml"
      install -Dm644 "$native_plasma_source/contents/ui/config.qml" "$native_plasma_dir/contents/ui/config.qml"
      install -Dm644 "$native_plasma_source/contents/config/main.xml" "$native_plasma_dir/contents/config/main.xml"
      native_plasma_installed=true
    fi
    install -Dm644 "$repo_root/data/linux-live-wallpaper-deploy.desktop" "$deploy_desktop_file"
    deploy_script_exec="$(desktop_exec_quote "$repo_root/scripts/garuda-deploy.sh")"
    rewrite_desktop_entry_key "$deploy_desktop_file" Exec "bash $deploy_script_exec install"
    install -Dm755 "$repo_root/scripts/session-start.sh" "$session_start_script"
    install -Dm755 "$repo_root/scripts/session-stop.sh" "$session_stop_script"
    install -Dm755 "$session_stop_script" "$session_shutdown_file"
    install -Dm644 "$repo_root/data/linux-live-wallpaper-session.desktop" "$autostart_file"
    session_exec="$(desktop_exec_quote "$session_start_script")"
    rewrite_desktop_entry_key "$autostart_file" Exec "$session_exec"
    rewrite_desktop_entry_key "$autostart_file" TryExec "$session_start_script"
    update-desktop-database "$desktop_dir" 2>/dev/null || true
    env -u KDE_SESSION_VERSION XDG_CURRENT_DESKTOP=X-Generic xdg-mime default io.github.pskeffington.LinuxLiveWallpaper.desktop x-scheme-handler/linux-live-wallpaper
    [[ "$(env -u KDE_SESSION_VERSION XDG_CURRENT_DESKTOP=X-Generic xdg-mime query default x-scheme-handler/linux-live-wallpaper)" == io.github.pskeffington.LinuxLiveWallpaper.desktop ]] || die "The linux-live-wallpaper URI handler was not registered."
    install -d "$unit_dir"
    service_exec="$binary --background"
    if [[ -n "$monitor_index" ]]; then
      service_exec+=" --monitor $monitor_index"
    fi
    for host in "${tls_hosts[@]}"; do
      service_exec+=" --allow-self-signed $host"
    done
    cat > "$unit_file" <<EOF
[Unit]
Description=Linux Live Wallpaper
PartOf=graphical-session.target
Before=graphical-session.target

[Service]
Type=simple
Environment=GDK_BACKEND=wayland
Environment=XDG_SESSION_TYPE=wayland
ExecStart=$service_exec
ExecStopPost=$binary --restore-plasma-wallpaper
Restart=on-failure
RestartSec=5
EOF
    systemctl --user daemon-reload
    import_vars=(DISPLAY WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_SESSION_DESKTOP XDG_CURRENT_DESKTOP XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS)
    import_args=()
    for name in "${import_vars[@]}"; do
      if [[ -n "${!name:-}" ]]; then
        import_args+=("$name")
      fi
    done
    if (( ${#import_args[@]} )); then
      systemctl --user import-environment "${import_args[@]}"
    fi
    systemctl --user disable linux-live-wallpaper.service 2>/dev/null || true
    "$session_start_script"
    systemctl --user is-active --quiet linux-live-wallpaper.service || die "The user service did not start successfully."
    verify_tray_registration
    printf 'Installed %s and configured KDE session autostart.\n' "$binary"
    printf 'The QA companion is available from the application menu or %s.\n' "$qa_binary"
    printf '%s\n' 'The wallpaper icon is available in the Plasma system tray; click it to open the controller.'
    if [[ "$native_plasma_installed" == true ]]; then
      printf '%s\n' 'With qt6-webengine installed, the service selects the native Plasma wallpaper automatically and restores the previous wallpaper when it stops.'
      printf '%s\n' 'Install qt6-webengine to enable native wallpaper rendering; otherwise the GTK background renderer remains active.'
    fi
    printf '%s\n' 'For the existing GTK renderer, select “Linux Live Wallpaper (transparent desktop)” in Plasma desktop wallpaper settings.'
    record_successful_deployment
    ;;
  run)
    check_wayland
    check_native_deps
    [[ -x "$binary" ]] || die "Not installed; run scripts/garuda-deploy.sh install first."
    systemctl --user stop linux-live-wallpaper.service 2>/dev/null || true
    run_args=()
    if [[ -n "$url" ]]; then
      run_args+=(--url "$url")
    fi
    if [[ -n "$monitor_index" ]]; then
      run_args+=(--monitor "$monitor_index")
    fi
    for host in "${tls_hosts[@]}"; do
      run_args+=(--allow-self-signed "$host")
    done
    exec "$binary" "${run_args[@]}"
    ;;
  status)
    systemctl --user status linux-live-wallpaper.service
    ;;
  diagnose)
    printf 'Session type: %s\nWayland display: %s\nDesktop: %s\n' \
      "${XDG_SESSION_TYPE:-unset}" "${WAYLAND_DISPLAY:-unset}" "${XDG_CURRENT_DESKTOP:-unset}"
    printf '\nAutostart entry:\n'
    if [[ -f "$autostart_file" ]]; then
      cat "$autostart_file"
    else
      printf 'not installed\n'
    fi
    printf '\nService unit state:\n'
    systemctl --user show linux-live-wallpaper.service \
      -p LoadState -p ActiveState -p SubState -p Result -p ExecMainStatus 2>&1 || true
    printf '\nUser manager session variables:\n'
    systemctl --user show-environment 2>/dev/null \
      | grep -E '^(WAYLAND_DISPLAY|XDG_SESSION_TYPE|XDG_CURRENT_DESKTOP|DISPLAY)=' || true
    printf '\nPlasma desktop wallpaper selections:\n'
    if [[ -r "$plasma_desktop_config" ]]; then
      awk '
        function report() {
          if (containment_id != "" && is_desktop && wallpaper_plugin != "") {
            printf "Containment %s: %s\n", containment_id, wallpaper_plugin
          }
        }
        /^\[Containments\]\[[0-9]+\]$/ {
          report()
          containment_id = $0
          sub(/^\[Containments\]\[/, "", containment_id)
          sub(/\]$/, "", containment_id)
          is_desktop = 0
          wallpaper_plugin = ""
          next
        }
        /^\[/ {
          report()
          containment_id = ""
          next
        }
        containment_id != "" && ($0 == "plugin=org.kde.plasma.folder" || $0 == "plugin=org.kde.desktopcontainment") {
          is_desktop = 1
        }
        containment_id != "" && /^wallpaperplugin=/ {
          wallpaper_plugin = $0
          sub(/^wallpaperplugin=/, "", wallpaper_plugin)
        }
        END { report() }
      ' "$plasma_desktop_config"
    else
      printf 'Plasma desktop configuration is unavailable: %s\n' "$plasma_desktop_config"
    fi
    restoration_record="${XDG_CONFIG_HOME:-${HOME}/.config}/linux-live-wallpaper/previous-plasma-wallpapers.tsv"
    if [[ -s "$restoration_record" ]]; then
      printf 'Wallpaper restoration record: pending (%s)\n' "$restoration_record"
    else
      printf '%s\n' 'Wallpaper restoration record: none'
    fi
    logout_failure_file="${XDG_STATE_HOME:-${HOME}/.local/state}/linux-live-wallpaper/logout-restore-failed"
    if [[ -s "$logout_failure_file" ]]; then
      printf 'Previous logout restore: failed (%s)\n' "$logout_failure_file"
    else
      printf '%s\n' 'Previous logout restore: no recorded failure'
    fi
    printf '\nNative Plasma wallpaper prerequisites:\n'
    native_plugin_status=incomplete
    data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
    for plugin_dir in \
      "$native_plasma_dir" \
      "$data_home/plasma/wallpapers/$native_plasma_id" \
      "/usr/local/share/plasma/wallpapers/$native_plasma_id" \
      "/usr/share/plasma/wallpapers/$native_plasma_id"; do
      if [[ -f "$plugin_dir/metadata.json" \
        && -f "$plugin_dir/contents/ui/main.qml" \
        && -f "$plugin_dir/contents/ui/config.qml" \
        && -f "$plugin_dir/contents/config/main.xml" ]] \
        && grep -Fq "\"Id\": \"$native_plasma_id\"" "$plugin_dir/metadata.json"; then
        native_plugin_status=complete
        break
      fi
    done
    printf 'Plugin package files: %s\n' "$native_plugin_status"
    if command -v qdbus6 >/dev/null 2>&1; then
      printf 'qdbus6 executable: available\n'
    else
      printf 'qdbus6 executable: missing\n'
    fi
    qml_path_list="${QML2_IMPORT_PATH:-}:${QT_INSTALL_QML:-}:/usr/lib/qt6/qml:/usr/lib64/qt6/qml:/usr/local/lib/qt6/qml"
    IFS=: read -r -a qml_paths <<< "$qml_path_list"
    webengine_qml_status=missing
    for qml_path in "${qml_paths[@]}"; do
      if [[ -n "$qml_path" && -f "$qml_path/QtWebEngine/qmldir" ]]; then
        webengine_qml_status=available
        break
      fi
    done
    printf 'Qt WebEngine QML module: %s\n' "$webengine_qml_status"
    if command -v busctl >/dev/null 2>&1 && busctl --user list >/dev/null 2>&1; then
      printf 'Session D-Bus: accessible\n'
    else
      printf 'Session D-Bus: inaccessible\n'
    fi
    printf '\nRecent service logs:\n'
    journalctl --user -u linux-live-wallpaper.service -b -n 65 --no-pager 2>&1 || true
    ;;
  remove)
    systemctl --user stop linux-live-wallpaper.service 2>/dev/null || true
    restoration_record="${XDG_CONFIG_HOME:-${HOME}/.config}/linux-live-wallpaper/previous-plasma-wallpapers.tsv"
    [[ ! -s "$restoration_record" ]] \
      || die "Wallpaper restoration is still pending; keep Linux Live Wallpaper installed and run diagnose before removing it."
    ensure_plasma_wallpaper_not_selected
    systemctl --user disable linux-live-wallpaper.service 2>/dev/null || true
    rm -f "$unit_file" "$binary" "$qa_binary" "$desktop_file" "$qa_desktop_file" "$legacy_desktop_file" "$share_desktop_file" "$deploy_desktop_file" "$autostart_file" "$session_start_script" "$session_stop_script" "$session_shutdown_file" "${bin_dir}/linux-live-wallpaper-share" "$icon_file" "$plasma_wallpaper_dir/metadata.json" "$plasma_wallpaper_dir/contents/ui/main.qml" "$native_plasma_dir/metadata.json" "$native_plasma_dir/contents/ui/main.qml" "$native_plasma_dir/contents/ui/config.qml" "$native_plasma_dir/contents/config/main.xml"
    rmdir "$plasma_wallpaper_dir/contents/ui" "$plasma_wallpaper_dir/contents" "$plasma_wallpaper_dir" "$native_plasma_dir/contents/ui" "$native_plasma_dir/contents/config" "$native_plasma_dir/contents" "$native_plasma_dir" 2>/dev/null || true
    systemctl --user daemon-reload 2>/dev/null || true
    printf 'Removed the user service and installed binary. Saved sources are preserved.\n'
    ;;
  *)
    usage >&2
    exit 2
    ;;
esac
