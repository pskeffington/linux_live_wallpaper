# Architecture

## Desktop backends

The app uses Rust for orchestration, GTK 4 for native windows, and WebKitGTK 6 for rendering. On Wayland, GTK Layer Shell places the wallpaper surface on the `Background` layer. The bundled Plasma 6 wallpaper plugin leaves the desktop surface transparent so icons and widgets can render above the live page. Users must select this wallpaper type in Plasma settings; the live stacking behavior has not yet been validated on the target compositor. **Lifecycle recovery is incomplete:** pausing hides the layer surface, and quitting or a crash removes it while the Plasma desktop may remain transparent. Do not treat the Plasma integration as production-ready until the previous/fallback background is restored for pause, quit, crash, logout, and uninstall. Other layer-shell compositors do not use the Plasma plugin and still need runtime validation. The X11 backend sets EWMH desktop-window type and stacking states with Xlib and has been exercised on KWin through XWayland. Other X11 window managers remain unverified. The web engine and GTK libraries are native system dependencies; Rust does not replace those components.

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
