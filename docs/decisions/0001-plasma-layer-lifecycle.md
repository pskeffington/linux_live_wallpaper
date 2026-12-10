# Plasma wallpaper layer lifecycle

- Status: accepted direction; native plugin activation and prior-wallpaper restoration are implemented, while live Plasma validation remains pending.
- Baseline: `a4c59fd4899f14868c227284460853f912269d35`.
- Scope: Plasma wallpaper rendering, desktop layering, controller integration, and lifecycle recovery. The existing GTK/WebKitGTK renderer remains the non-Plasma backend.

## Problem

The current Plasma Wayland path runs a separate GTK/WebKitGTK layer-shell window at the background layer and relies on a transparent Plasma wallpaper plugin to expose that window. The desktop's icons and widgets can still end up behind the live page, and the empty plugin does not own the renderer or its lifecycle. The selected design makes the Plasma wallpaper plugin the actual wallpaper surface. Plasma then owns its size, stacking, and restoration as part of normal wallpaper management.

## Options

1. Keep a separate GTK/WebKitGTK surface and repair its stacking with KWin scripts. This retains the current renderer but leaves a second surface lifecycle outside Plasma's wallpaper ownership and depends on compositor-specific behavior.
2. Render the website inside a Plasma wallpaper plugin. This gives Plasma ownership of the wallpaper surface and lifecycle, and is the selected direction. It requires a QML-accessible web engine and a control bridge from the existing Rust controller.
3. Dynamically switch between a transparent plugin and the previous wallpaper through KWin/Plasma scripting. This keeps the renderer but adds state recovery, per-activity/per-screen mapping, and crash handling to the deployment integration.

## Proposed direction

Implement the Plasma backend as a native wallpaper plugin that loads the configured page into a QML web view. Retain the Rust/GTK/WebKitGTK application as the controller and non-Plasma renderer. Define a versioned local control interface for source selection, reload, pause/resume, browsing mode, and settings; the Plasma plugin remains responsible for the wallpaper view and its per-screen instances. Keep the architecture independent of private Plasma APIs where possible and isolate the plugin packaging from the GTK renderer.

Before treating the Plasma path as production-ready, confirm a supported Qt WebEngine QML module is available on supported Plasma 6 distributions and document the extra runtime dependency and license inventory. Port the current URL/navigation policy, muted audio default, custom CSS/JavaScript, per-source settings, and transparency behavior with parity tests. The GTK implementation remains available on other Wayland compositors and X11. The current controller selects the native plugin automatically when its runtime dependencies are available, but that backend remains experimental until live acceptance checks pass; retain the GTK fallback and existing transparent plugin for migration and unsupported environments.

## Prototype sequence

1. Inventory Qt WebEngine QML module/package availability and licensing on supported Arch/Plasma 6 systems; keep it an optional dependency for the Plasma backend. **Initial host evidence:** Arch `qt6-webengine` 6.140.0-2 provides `/usr/lib/qt6/qml/QtWebEngine/qmldir` and `WebEngineView`, is 283.84 MiB installed, and declares `GPL-3.0-only`, `LGPL-3.0-only`, `LicenseRef-Qt-Commercial`, and `Qt-GPL-exception-1.0`. This package metadata is not a legal conclusion or an inventory of the full Chromium license notices. Package and module availability are confirmed on this host; verify the supported target distributions and inventory bundled Chromium notices before release.
2. Build a wallpaper plugin that displays a URL, supports multiple screen instances, and proves desktop icons/widgets/panels remain interactive above it. A QML plugin package exists at `data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper-webengine/`, with a per-wallpaper URL field and Plasma configuration files. The Arch CI installs it into an isolated package root with `kpackagetool6`, verifies the plugin ID appears in the package list, and runs `qmllint`; these package checks pass, but do not exercise a Plasma session. The controller selects it automatically on Plasma Wayland when the plugin and Qt WebEngine QML module are available. This uses KDE's documented Plasma scripting API: `desktopById(id)` returns the desktop containment and its writable `wallpaperPlugin` property selects the wallpaper package ([API documentation](https://develop.kde.org/docs/plasma/scripting/api/)); KDE's scripting guide documents the `org.kde.PlasmaShell.evaluateScript` D-Bus entry point ([guide](https://develop.kde.org/docs/plasma/scripting/)). The same API publishes per-wallpaper settings with `writeConfig()` followed by `reloadConfig()`. QML reads the typed Plasma configuration map; it does not use local-file XMLHttpRequest, which Qt disables by default for filesystem reads. These sources support the API choice, but do not verify this package's live rendering or icon layering. The separate `active-source.txt` remains the Rust controller's resume state. The earlier standalone `qml6` attempt aborted with exit 134. The `plasmawindowed` attempt is not a valid wallpaper test: its applet loader reported that it could not load this `Plasma/Wallpaper` package. Live rendering and desktop icon layering remain unverified.
3. Specify and implement the local Rust-controller ↔ QML-plugin control interface with explicit ownership for page settings, navigation, pause, reload, browsing mode, TLS host exceptions, external-link preference, and process exit. The file-based interface uses a versioned `v1` atomic URL-and-settings snapshot and `v1` navigation commands, plus small per-user state files for pause, browsing, TLS exceptions, and external-link preference. The settings snapshot carries zoom, opacity, automatic reload interval, mute, inversion, transparency, user agent, custom CSS, and custom JavaScript. The native view toggles input and the `plash-is-browsing-mode` document class, injects custom JavaScript at document creation, and applies CSS at document ready on the top frame; browser context-menu parity and live handoff validation remain open.
4. Complete the web security/navigation policies and per-source settings before treating the automatically selected plugin as production-ready. The QML plugin rejects unsupported navigation, popups, downloads, and permissions. It mirrors the controller's host allowlist for overridable certificate-authority errors only, while other certificate errors remain rejected. Clicked HTTP/HTTPS links can be routed to the default browser according to the controller preference; live TLS and external-link behavior remain unverified.
5. Add safe migration/removal behavior that restores the prior wallpaper plugin and settings. The controller selects the native plugin for existing Plasma desktop containments when the package and Qt WebEngine QML module are available, saves each replaced plugin ID, and restores selections on normal quit or through the user-service stop hook. While active, it watches Plasma's desktop configuration for newly created containments, saves their prior plugin, and selects the native plugin; an inherited native selection uses the saved plugin for the same screen, with `org.kde.image` as a deterministic fallback when that screen has no saved mapping. Pending changes are retried, and a wallpaper change made by the user is preserved. Live checks remain for crash/service stop, logout, uninstall, monitor changes, and activity changes.
6. Keep and validate the GTK/WebKitGTK backend for non-Plasma compositors and X11; then remove the separate GTK background surface from the Plasma-only route.

### Read-only KWin probe

The repository also contains a read-only KWin lifecycle probe at `diagnostics/kwin-layer-lifecycle-probe/`. It is useful only if the selected native plugin architecture later needs a compositor-side diagnostic; it does not change windows or wallpaper configuration. Copy the package directory to a temporary writable directory, then test it only in a Plasma Wayland session:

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

The development host has Plasma `6.8.3-1`, KWin `6.8.3-3`, Qt Declarative `6.12.1-1`, and Qt WebEngine `6.140.0-2`. Earlier desktop observation confirmed that the separate live map surface can cover desktop icons. On Dec. 4, a live launch selected the WebEngine plugin for containment 113 and wrote the configured URL plus `TransportInitialized=true`; the controller then exited, and the desktop showed a white wallpaper. A Konsole log visible in the screen capture reported `Binding loop detected for property "url"` on the configured URL. The QML now updates `WebEngineView.url` imperatively and only when the desired URL changes, so WebEngine navigation cannot feed back into a declarative URL binding. This correction has passed QML lint and the source contract check, but it has not yet been reloaded into the running Plasma plugin. On startup, the app uses Plasma's scripting API to select the native plugin across desktop containments when that method is available. If Plasma rejects `evaluateScript`, the controller uses `org.kde.PlasmaShell.setWallpaper` to select and configure the wallpaper for screens in the current activity; URL, pause state, browsing state, navigation commands, appearance settings, and TLS exceptions use the same fallback when publishing settings. The scripting path still provides all-activity coverage. The D-Bus fallback is limited to the current activity because Plasma's `setWallpaper` method does not accept an activity identifier. Previous plugin IDs remain in a private config file and are restored on app shutdown or service stop, with the same current-activity limit in the fallback path. The user D-Bus is inaccessible in the current sandbox, so the fallback could be compiled and its argument signature checked but not exercised against the live shell. Live rendering, recovery, file handoff, and desktop layering remain unverified.

## Acceptance criteria

- Desktop icons, widgets, context menus, selection rectangles, and panels remain visible and interactive above the live wallpaper on supported Plasma 6 versions.
- Plasma pause, quit, crash, logout, wallpaper change, and uninstall restore the expected prior wallpaper without leaving a transparent desktop.
- Multiple screens and activities each render the correct source and preserve their wallpaper configuration during monitor and activity changes.
- The Rust controller can select, reload, pause/resume, and configure the active Plasma wallpaper through a versioned local interface.
- URL security policy, muted audio, custom CSS/JavaScript, per-source settings, and supported interactions match the existing GTK/WebKitGTK backend.
- Arch package install/remove and Garuda helper install/remove are exercised on a live Plasma Wayland session; the GTK backend remains usable without Plasma packages.
- The non-Plasma layer-shell path remains independently usable and does not depend on Plasma packages.

## Evidence and references

- KDE documents QML wallpaper plugins in the [Plasma developer documentation](https://develop.kde.org/docs/plasma/).
- The existing Rust app uses GTK 4 and WebKitGTK 6 as declared in `Cargo.toml`; the current Plasma plugin is a minimal `WallpaperItem` host at `data/plasma/wallpapers/io.github.pskeffington.linux-live-wallpaper/contents/ui/main.qml`.
- The Qt WebEngine QML module/package is verified on this Arch host. Target-distribution compatibility and complete Chromium license notices still require review.
