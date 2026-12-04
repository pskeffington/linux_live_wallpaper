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
    if "property var wallpaperConfiguration: root.configuration" not in qml:
        raise SystemExit("QML must expose Plasma's dynamic configuration map explicitly")
    missing = [key for key in EXPECTED if f"wallpaperConfiguration.{key}" not in qml]
    if missing:
        raise SystemExit(f"QML does not consume declared settings: {', '.join(missing)}")
    background = qml.find('color: root.transparentBackground ? "transparent" : "white"')
    web_view = qml.find("WebEngineView {")
    status_overlay = qml.find('color: "#15191f"')
    if min(background, web_view, status_overlay) < 0 or not background < web_view < status_overlay:
        raise SystemExit("QML must paint its background below WebEngine and its status overlay")
    if ".replaceAll(" in qml:
        raise SystemExit("QML URL substitution must use methods supported by Qt's JavaScript engine")
    for token in ("[[screenWidth]]", "[[screenHeight]]"):
        if f'.split("{token}").join(' not in qml:
            raise SystemExit(f"QML must expand the {token} placeholder compatibly")
    web_view_z = qml.find("z: 1", web_view)
    overlay_z = qml.find("z: 2", status_overlay)
    if web_view_z < 0 or overlay_z < 0:
        raise SystemExit("WebEngine and the status overlay must be above the wallpaper background")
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
