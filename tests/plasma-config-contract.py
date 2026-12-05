#!/usr/bin/env python3
"""Validate the native Plasma wallpaper settings contract."""

from __future__ import annotations

import sys
import xml.etree.ElementTree as ET
from pathlib import Path


EXPECTED = {
    "Url": "String",
    "PageSettings": "String",
    "AllowedTlsHosts": "String",
    "Paused": "Bool",
    "BrowsingMode": "Bool",
    "OpenExternalLinks": "Bool",
    "Command": "String",
    "TransportInitialized": "Bool",
}


def main() -> int:
    config_path = Path(sys.argv[1])
    qml_path = Path(sys.argv[2])
    root = ET.parse(config_path).getroot()
    groups = root.findall("group")
    if len(groups) != 1 or groups[0].get("name") != "General":
        raise SystemExit("wallpaper settings must be declared in the General group")

    entries = {
        entry.get("name"): entry
        for entry in groups[0].findall("entry")
        if entry.get("name")
    }
    if set(entries) != set(EXPECTED):
        raise SystemExit(
            f"wallpaper setting keys differ: expected {sorted(EXPECTED)}, got {sorted(entries)}"
        )
    for key, expected_type in EXPECTED.items():
        actual_type = entries[key].get("type")
        if actual_type != expected_type:
            raise SystemExit(f"{key} must be KConfig type {expected_type}, got {actual_type}")

    qml = qml_path.read_text(encoding="utf-8")
    config_qml_path = qml_path.with_name("config.qml")
    config_qml = config_qml_path.read_text(encoding="utf-8")
    for injected_property in ("property var configDialog", "property var wallpaperConfiguration"):
        if injected_property not in config_qml:
            raise SystemExit(f"wallpaper config.qml must declare Plasma's injected {injected_property[13:]}")
    if "signal configurationChanged()" not in config_qml:
        raise SystemExit("wallpaper config.qml must notify Plasma when configuration changes")
    if "property var wallpaperConfiguration: root.configuration" not in qml:
        raise SystemExit("QML must expose Plasma's dynamic configuration map explicitly")
    missing = [key for key in EXPECTED if f"wallpaperConfiguration.{key}" not in qml]
    if missing:
        raise SystemExit(f"QML does not consume declared settings: {', '.join(missing)}")
    background = qml.find('color: root.paused ? "#000000"')
    web_view = qml.find("WebEngineView {")
    status_overlay = qml.find('color: "#15191f"')
    if min(background, web_view, status_overlay) < 0 or not background < web_view < status_overlay:
        raise SystemExit("QML must paint its background below WebEngine and its status overlay")
    if 'import "url-utils.js" as UrlUtils' not in qml or "UrlUtils.withScreenDimensions(" not in qml:
        raise SystemExit("QML must use the tested Qt-compatible URL placeholder helper")
    web_view_z = qml.find("z: 1", web_view)
    overlay_z = qml.find("z: 2", status_overlay)
    if web_view_z < 0 or overlay_z < 0:
        raise SystemExit("WebEngine and the status overlay must be above the wallpaper background")
    if "function updatePagePauseState(callback)" not in qml or "webView.runJavaScript(" not in qml:
        raise SystemExit("pause and resume must update the page's animation and media state")
    lifecycle = qml.find("function syncWebViewLifecycle()")
    hide_page = qml.find("webView.visible = false", lifecycle)
    show_page = qml.find("webView.visible = true", lifecycle)
    if min(lifecycle, hide_page, show_page) < 0 or hide_page >= show_page:
        raise SystemExit("pause must hide the WebEngine page and resume must show it")
    lifecycle_control = qml[lifecycle:]
    if "lifecycleState" in lifecycle_control or "LifecycleState.Frozen" in qml:
        raise SystemExit("pause/resume must keep WebEngine Active to avoid blank frozen-page restores")
    if qml.find("webView.reload()", lifecycle, show_page) >= 0:
        raise SystemExit("resume must preserve the existing document without forcing a navigation")
    if "animation.pause()" not in qml or "media.pause()" not in qml:
        raise SystemExit("pausing must suspend running web animations and media")
    if "enabled: root.browsingMode && !root.paused" not in qml:
        raise SystemExit("a paused wallpaper must remain visible but stop accepting browsing input")
    if "grabToImage" in qml:
        raise SystemExit("pause must not replace the page with a captured image")
    web_view_section = qml[web_view:status_overlay]
    if any(line.strip().startswith("url:") for line in web_view_section.splitlines()):
        raise SystemExit("WebEngineView.url must be updated imperatively, not through a QML binding")
    if "function syncWebViewUrl()" not in qml or "webView.url = nextUrl" not in qml:
        raise SystemExit("QML must update WebEngineView.url imperatively to avoid a navigation binding loop")
    unchanged_settings = qml.split("if (value === root.lastSettingsToken)", 1)[1].split("            }", 1)[0]
    if "root.activeSourceUrl =" in unchanged_settings:
        raise SystemExit("unchanged page settings must not rewrite the active URL and retrigger navigation")
    for trigger in (
        "onConfiguredUrlChanged:",
        "onActiveSourceUrlChanged:",
        "onPageSettingsLoadedChanged:",
        "onTlsHostsLoadedChanged:",
    ):
        if trigger not in qml:
            raise SystemExit(f"QML must refresh the web URL when {trigger[:-1]} changes")
    for diagnostic in (
        "onRenderProcessTerminated:",
        "WebEngineView.CrashedTerminationStatus",
        "root.startupError = request.errorString",
        "text: root.startupError",
    ):
        if diagnostic not in qml:
            raise SystemExit(f"QML must expose renderer and page-load diagnostics: {diagnostic}")
    print("Plasma wallpaper config and renderer diagnostics verified.")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ET.ParseError) as error:
        raise SystemExit(f"Plasma wallpaper configuration contract failed: {error}") from error
