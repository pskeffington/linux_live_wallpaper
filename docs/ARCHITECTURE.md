# Architecture

## Desktop backends

The default app uses Rust for orchestration, GTK 4 for native windows, and WebKitGTK 6 for rendering. On Wayland, GTK Layer Shell places the wallpaper surface on the `Background` layer. The bundled transparent Plasma plugin exposes the background-layer surface beneath Plasma desktop content. On Plasma Wayland, when the optional Qt WebEngine QML module is available, the app automatically selects its native Plasma wallpaper plugin and suppresses its GTK wallpaper surface. It normally uses Plasma scripting to select and configure desktop containments; if that method fails, Plasma's `setWallpaper` D-Bus method provides a current-activity fallback. The controller passes the active URL, pause and browsing state, navigation commands, per-page appearance settings, and host-scoped TLS exceptions through Plasma's wallpaper config. The QML controller sets WebEngine's URL imperatively so page navigation cannot feed back into a binding and cause a URL loop. The D-Bus fallback only targets the current activity, so all-activity selection and restoration still require the scripting path. Plasma owns the native wallpaper surface, keeping desktop icons and panels in the desktop containment above the web content by design. Runtime observations and remaining acceptance checks are recorded in the [compatibility matrix](COMPOSITOR_COMPATIBILITY.md). Other layer-shell compositors use the GTK/WebKitGTK backend. The X11 backend sets EWMH desktop-window type and stacking states with Xlib and has been exercised on KWin through XWayland; other X11 window managers remain unverified. The web engine and GTK libraries are native system dependencies; Rust does not replace those components.

The proposed lifecycle handling and acceptance gate are recorded in [the Plasma layer lifecycle design](decisions/0001-plasma-layer-lifecycle.md).

The app can load explicit command-line URLs or saved sources and creates a full-output surface for the selected monitor. The wallpaper is click-through by default; browsing mode enables input and keyboard focus. A native controller and KDE StatusNotifierItem provide controls while the wallpaper runs in the background. The Garuda helper checks for the required Wayland layer-shell protocol before installation and configures a per-user service for graphical login. See the deployment guide for the tested setup and remaining compositor limits.

## Planned modules

- `app`: lifecycle, CLI, settings and profile management.
- `web`: WebKit view, navigation policy, per-site permissions and reload.
- `desktop`: backend interface; Wayland layer-shell and X11 EWMH implementations. X11 has been exercised on KWin through XWayland; other window managers remain unverified.
- `display`: monitor discovery and wallpaper-to-monitor assignment.
- `ui`: settings and source management.
- `storage`: versioned configuration and migration.

Keep desktop protocol code behind a backend trait so unsupported compositors can fail with actionable diagnostics and alternate backends can evolve independently.

## Security and usability

Arbitrary webpages execute active content. JavaScript is explicitly enabled for dashboard compatibility and optional custom scripts. WebKit navigation accepts only HTTP, HTTPS, and the active local file source; the app blocks popups, cancels downloads, denies WebKit permission and fullscreen requests, and disables cross-file and universal file-URL access. HTTP remains unencrypted, custom JavaScript runs with the loaded page's privileges, and file-based pages may not be able to load sibling files or network resources. TLS exceptions are limited to a canonical ASCII DNS host and unknown-CA errors. Do not embed credentials in saved URLs or diagnostics.

The unit suite checks the pure URI-scheme policy. Redirect, subframe, download, permission, TLS-exception, and local-file behavior still need integration tests against supported WebKitGTK versions; source checks do not substitute for that runtime evidence.
