# Architecture

## Initial backend

The app uses Rust for orchestration, GTK 4 for native windows, and WebKitGTK 6 for rendering. Its Wayland backend uses gtk4-layer-shell's Background layer so desktop icons and shell panels stay above the wallpaper while normal windows stay above both. Its X11 backend sets EWMH desktop-window type and stacking states with Xlib. The web engine and GTK libraries are native system dependencies; Rust does not replace those components. Layer ordering must still be verified on each supported compositor.

The initial command-line entry accepts one URL and constructs a full-output layer surface with keyboard focus disabled. This is a capability probe and architecture seed, not yet a validated wallpaper manager.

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
