# Plasma wallpaper layer lifecycle

- Status: proposed; requires a live Plasma/KWin prototype before acceptance.
- Baseline: `5105ed4527f6fe82c1e0c22b528ce91c4411cff1`.
- Scope: Plasma Wayland desktop icons, transparent wallpaper plugin, and the GTK Layer Shell surface lifecycle.

## Problem

KWin places the current Wayland `Bottom` layer above the Plasma desktop surface, so desktop icons can be covered. The app now uses `Background` and ships a transparent Plasma wallpaper plugin to expose that surface. The plugin is selected manually and stays selected when the wallpaper surface is paused, quits, crashes, or is removed. In those states the desktop may remain transparent with no live surface underneath. The current approach therefore does not yet meet the lifecycle or recovery requirements for a production wallpaper.

## Options

1. Keep the transparent plugin selected and leave recovery to the user. This is the current prototype and is not acceptable for production because pause or process exit can leave the desktop without its prior wallpaper.
2. Render the website inside a Plasma wallpaper plugin. This gives Plasma ownership of the full wallpaper lifecycle but requires replacing or bridging the existing GTK/WebKit renderer and its controller.
3. Add an opt-in Plasma/KWin lifecycle integration. Detect the app's Wayland surface, select the transparent desktop plugin only while that surface is shown, and restore the prior per-desktop wallpaper plugin when it hides, closes, or the session ends. Keep the current renderer and controller.

## Proposed direction

Prototype option 3 as an optional Plasma 6 integration. KWin scripting exposes window lifecycle signals; Plasma scripting exposes per-desktop wallpaper plugin selection and configuration. Preserve existing per-activity and per-screen wallpaper configuration. Treat pause as a hidden surface and restore the prior wallpaper while paused; reapply the transparent plugin when the wallpaper surface is shown again. On quit, crash, service stop, or logout, restore the prior plugin. Keep manual recovery instructions as a fallback if the integration script fails.

Do not make the Plasma wallpaper transparent permanently at install time. Do not claim the behavior is safe until restoration works after forced process termination and across multiple activities and displays.

## Acceptance criteria

- Desktop icons, widgets, context menus, selection rectangles, and panels remain visible and interactive above the live wallpaper.
- The previous wallpaper plugin and its settings are restored after pause, normal quit, forced termination, service failure, logout, and app removal.
- Resume re-enables the live layer without losing the configured wallpaper or per-source app settings.
- Per-screen and per-activity configuration is preserved; monitor add/remove and desktop/activity switching do not leave a transparent desktop behind.
- A missing or disabled KWin script fails with a clear diagnostic and a recoverable desktop.
- Arch package install/remove and Garuda helper install/remove are exercised on a live Plasma Wayland session.
- The non-Plasma layer-shell path remains independently usable and does not depend on Plasma packages.

## Evidence and references

- KDE documents per-screen `Desktop` objects and the writable `wallpaperPlugin` property in the [Plasma scripting API](https://develop.kde.org/docs/plasma/scripting/api/).
- KDE documents KWin `windowAdded` and `windowRemoved` lifecycle signals in the [KWin scripting API](https://develop.kde.org/docs/plasma/kwin/api/).
- Current-session D-Bus access is denied in the implementation sandbox, so no live prototype or runtime claim is available yet.
