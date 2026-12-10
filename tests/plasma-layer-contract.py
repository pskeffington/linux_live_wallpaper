#!/usr/bin/env python3
"""Guard the compositor surface ordering used for Plasma desktop icons."""

from pathlib import Path


SOURCE = Path(__file__).resolve().parents[1] / "src" / "main.rs"


def main() -> int:
    source = SOURCE.read_text(encoding="utf-8")
    wayland_start = source.find("DesktopBackend::Wayland => {")
    x11_start = source.find("DesktopBackend::X11 => {", wayland_start)
    if wayland_start < 0 or x11_start < 0:
        raise SystemExit("wallpaper window must configure both Wayland and X11 backends")

    wayland = source[wayland_start:x11_start]
    if "window.set_layer(Layer::Background);" not in wayland:
        raise SystemExit("Wayland wallpaper surface must use the background layer below desktop items")
    if "Layer::Bottom" in wayland:
        raise SystemExit("Wayland wallpaper must not use the bottom layer, which can cover desktop icons")
    for edge in ("Top", "Bottom", "Left", "Right"):
        if f"window.set_anchor(Edge::{edge}, true);" not in wayland:
            raise SystemExit(f"Wayland wallpaper surface must cover the {edge.lower()} screen edge")

    native_detection = source.find("let native_plugin_selected =")
    if native_detection < 0:
        raise SystemExit("the Wayland session must detect Plasma's native wallpaper plugin")
    detection = source[native_detection : source.find("if plasma_native_wallpaper", native_detection)]
    if "backend == DesktopBackend::Wayland && ensure_native_plasma_wallpaper_selected()?" not in detection:
        raise SystemExit("Wayland startup must select the native Plasma wallpaper plugin when available")

    if "if !plasma_native_wallpaper {\n        window.present();\n    }" not in source:
        raise SystemExit("the GTK wallpaper surface must stay hidden when Plasma owns the wallpaper layer")

    print("Wayland wallpaper stays below Plasma desktop icons and native Plasma owns its wallpaper surface.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
