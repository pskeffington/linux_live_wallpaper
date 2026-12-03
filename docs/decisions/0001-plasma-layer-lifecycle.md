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

## Prototype sequence

1. Add a temporary KWin script that logs only whether `windowAdded` and `windowRemoved` observe the GTK Layer Shell surface, its Wayland app ID, output, and hidden/shown transitions. Do not change wallpaper settings in this probe.
2. If KWin exposes enough identity and output information, use those events to ask Plasma to switch only the matching activity/screen desktop. The Plasma scripting API can enumerate desktops by activity and read/write `wallpaperPlugin`; invoke it through `org.kde.PlasmaShell.evaluateScript`.
3. Persist the original plugin ID per containment before changing it. Restore on hidden, removed, logout, helper removal, and service failure; make the operation idempotent and leave unrelated screens/activities untouched.
4. If layer-shell surfaces are not visible to KWin scripting or screen mapping is ambiguous, stop this route and prototype an in-process state signal plus a systemd stop hook instead.

### Read-only KWin probe

The opt-in KWin script is installed under `/usr/share/doc/linux-live-wallpaper-git/kwin-layer-lifecycle-probe/` by the VCS package and `/usr/share/doc/linux-live-wallpaper/kwin-layer-lifecycle-probe/` by release packages. It is also in the source tree at `diagnostics/kwin-layer-lifecycle-probe/`. It records matching app window lifecycle events and output geometry. It does not change windows or wallpaper configuration. Copy the package directory to a temporary writable directory, then test it only in a Plasma Wayland session:

```sh
probe_source=/usr/share/doc/linux-live-wallpaper/kwin-layer-lifecycle-probe
if [[ ! -d "$probe_source" ]]; then
  probe_source=/usr/share/doc/linux-live-wallpaper-git/kwin-layer-lifecycle-probe
fi
test -d "$probe_source"
cp -a "$probe_source" "$HOME/kwin-layer-lifecycle-probe"
kpackagetool6 --type KWin/Script --install "$HOME/kwin-layer-lifecycle-probe"
kwriteconfig6 --file kwinrc --group Plugins --key io.github.pskeffington.linux-live-wallpaper-probeEnabled true
qdbus6 org.kde.KWin /KWin reconfigure
journalctl --user -f -g linux-live-wallpaper-probe
```

Start the wallpaper, hide and resume it, then quit it while the journal is open. The `desktopFileName`, `resourceClass`, and `resourceName` fields reveal whether KWin can identify the layer-shell surface; the filter accepts either the desktop ID or a full `.desktop` path. `outputName` and `outputGeometry` show the available screen mapping. To disable and remove the probe afterward:

```sh
kwriteconfig6 --file kwinrc --group Plugins --key io.github.pskeffington.linux-live-wallpaper-probeEnabled false
qdbus6 org.kde.KWin /KWin reconfigure
kpackagetool6 --type KWin/Script --remove io.github.pskeffington.linux-live-wallpaper-probe
```

Do not enable this probe as part of installation. Its live-session observations are still required before the lifecycle design can advance.

The development host has Plasma `6.8.3-1` and KWin `6.8.3-3`; `/usr/share/dbus-1/interfaces/org.kde.PlasmaShell.xml` declares `evaluateScript`. The execution sandbox denies access to `/run/user/1000/bus`, so the probe and runtime settings changes have not been performed.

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
- KDE documents executing a desktop script through `org.kde.PlasmaShell.evaluateScript` in the [Plasma scripting guide](https://develop.kde.org/docs/plasma/scripting/).
- The [KWin scripting API](https://develop.kde.org/docs/plasma/kwin/api/) documents `windowAdded` and `windowRemoved` on the workspace, `windowShown`, `windowHidden`, and `outputChanged` on each window, plus the identity and output properties used by the read-only probe.
- Current-session D-Bus access is denied in the implementation sandbox, so no live prototype or runtime claim is available yet.
