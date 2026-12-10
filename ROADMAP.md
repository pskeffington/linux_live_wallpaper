# Roadmap

The product goal is an independent Linux implementation of Plash's user-visible live-wallpaper workflow, with Arch Linux as the first-class build and packaging target. The original Plash app is no longer open source; parity targets are derived from its public product documentation in [PLASH_PARITY.md](docs/PLASH_PARITY.md). macOS-specific integrations must be reimplemented with native Linux equivalents.

## Current desktop acceptance

The December 10 report records successful startup, startup-message display, page loading, desktop icons above the live wallpaper, application opening and closing, and return to the menu. Browsing mode remains the outstanding reported interaction issue in the [deployment ledger](docs/DEPLOYMENTS.md).

### Next implementation pass

- [ ] Refine browsing mode on the active desktop backend. Reproduce the interaction issue before changing code, then check pointer and keyboard routing, desktop icon/menu access when browsing is disabled, page interaction when enabled, and repeated mode transitions. Preserve login startup, startup-message display, page loading, desktop stacking, and controller open/close/menu behavior.

Associate the reported desktop results with the deployed revision, backend, and QA export. Retain formal acceptance gates for separate lifecycle and release checks until their evidence is recorded.

## Milestone 0 — Project and compatibility contract

- [x] Establish a Rust application and Arch dependency baseline.
- [x] Record initial Wayland layer-shell architecture and constraints.
- [ ] Pin and verify GTK, WebKitGTK and gtk4-layer-shell API versions against current Arch packages.
- [x] Define the supported compositor/version matrix and automated build environment; runtime gaps remain in [the compatibility matrix](docs/COMPOSITOR_COMPATIBILITY.md).

## Milestone 1 — Visible wallpaper prototype

- [x] Implement a full-output Wayland Background layer with a WebKitGTK view and package the Plasma transparency plugin; compositor stacking behavior remains subject to runtime validation.
- [x] Accept one or more web URLs from the command line.
- [x] Add opt-in timed switching between configured URLs.
- [x] Add configurable interval-based page reload; pause elapsed time while the wallpaper surface is hidden (suspend pauses callbacks naturally).
- [x] Reject unsupported URL schemes.
- [x] Resolve `[[screenWidth]]` and `[[screenHeight]]` URL placeholders using monitor geometry and the GDK scale factor (fractional scaling/runtime behavior still needs verification).
- [x] Add launch-time custom CSS and JavaScript injection, invert colors, surface opacity, transparent background request, muted audio, and host-scoped self-signed certificate trust.
- [x] Compile against current Arch packages in the Arch Linux CI container (GitHub Actions run 44289735869, source `bfe792e`).
- [ ] Runtime-test wallpaper placement and rendering on Arch/Garuda with a layer-shell-capable compositor.
- [x] Garuda deployment helper checks the active compositor for `zwlr_layer_shell_v1` and reports the required backend when absent.
- [x] Report WebKit load failures in the controller and service logs while retaining WebKit's stock error page.
- [x] Provide a safe quit action and keep the controller close button hiding the window to the tray.
- [x] Package an opt-in, read-only KWin window lifecycle probe for diagnosing the Plasma wallpaper integration; package installation is verified in an isolated KPackage root.
- [ ] Complete Plasma wallpaper lifecycle recovery: preserve or restore the prior background when paused, quit, crashed, logged out, or uninstalled; do not leave a transparent desktop without a live wallpaper surface. Normal quit, service stop, and an explicit KDE logout hook are implemented; verify restoration in a live Plasma session. See [the lifecycle design](docs/decisions/0001-plasma-layer-lifecycle.md).
- [x] Integrate a native Plasma `WebEngineView` wallpaper with active-source, pause, browsing-mode, navigation-command, per-source appearance/reload interval, and host-scoped TLS exception handoff from the Rust controller; the Garuda service selects it when Qt WebEngine is installed and restores prior wallpaper plugin IDs on stop. Controller state uses typed Plasma wallpaper config in the `General` group rather than local-file XHR, which Qt blocks by default. Runtime acceptance is tracked in the compatibility matrix.
- [ ] Live-validate native Plasma rendering, desktop icon layering, Plasma config updates, and prior-wallpaper recovery before considering the native backend production-ready.
- [ ] Run the KWin lifecycle probe in a live Plasma Wayland session and confirm the wallpaper window identity, visibility events, and output mapping.
- [ ] Runtime-validate the Background layer plus bundled transparent Plasma wallpaper plugin; confirm desktop icons, widgets, pointer input, panels, and normal windows on Garuda/KWin and another supported compositor.

## Milestone 2 — Plash core workflow

- [x] Persist sources in a per-user text configuration file.
- [x] Add, remove and list sources from the command line.
- [x] Start with saved sources or pass temporary sources explicitly.
- [x] Persist per-source zoom, opacity, reload interval, color inversion, audio mute, transparent background, custom CSS, custom JavaScript, and user-agent; the corresponding launch options supply defaults.
- [x] Native controller window with Previous/Next/Reload and browsing-mode toggle.
- [x] Register a KDE StatusNotifierItem tray icon that opens the controller in the running background wallpaper process.
- [x] Expose website navigation, reload, browsing-mode, and controller actions over GApplication D-Bus for desktop shortcuts and automation.
- [x] Register a single-instance URI handler for Plash-style website add/select and workflow commands.
- [x] Add tray context-menu actions for opening the controller and quitting the wallpaper.
- [x] Provide a separate GTK QA companion for live Plasma diagnostics, visual lifecycle checklists, and URL-free private reports.
- [ ] Full settings window and additional native preferences.
- [x] Switch among sources with native Previous/Next controls.
- [x] Add a random source action that never repeats the active website when alternatives exist.
- [x] Add, remove and reorder sources from the native controller; the active saved source is restored by URL after restart.
- [x] Add an opt-in Garuda user-level systemd service that starts saved sources at login; automatic enablement remains installer-driven.
- [x] Record successful Garuda helper deployments in a Git-tracked deployment ledger with artifact SHA-256 and no saved website URLs.
- [x] Add a browsing-mode right-click menu with Back, Forward, Reload and saved per-source Zoom In/Out actions.
- [x] Add a WebKit inspector action to the browsing-mode context menu; inspector window behavior still needs Garuda runtime validation.
- [x] Configure launch-time page zoom and user-agent.
- [x] Persist zoom, opacity, and automatic reload interval per source.
- [x] List available displays and select one by its zero-based GDK monitor index.
- [x] Persist per-source GDK output connector assignments; move the wallpaper on source changes and fall back/reselect when monitors are removed or reconnected (runtime validation remains open).
- [x] Click-through wallpaper surface with a native browsing-mode toggle and on-demand keyboard focus; expose Plash-compatible `is-plash-app` and `plash-is-browsing-mode` document classes.
- [x] Add WebKit Back/Forward history controls to the native controller.
- [x] Add two-point pinch magnification around the gesture centroid in browsing mode and save the resulting per-source zoom; touchscreen/touchpad runtime behavior remains to verify.
- [x] Remember browsing-mode preference for saved-source launches and report loading, committed-response, completion, and failure states; explicit `--url` sessions remain temporary.
- [x] Add persistent battery-aware hiding based on Linux power-supply status with an in-controller override.
- [x] Add CSS aspect-fill behavior for standalone image documents (pending WebKit runtime verification).
- [ ] Add remaining parity items, including richer power-management integration.

## Milestone 3 — Linux desktop integration

- [ ] Wayland layer-shell backend with tested compositor compatibility matrix.
- [x] Add an X11 EWMH desktop-window backend; runtime checked on KWin through XWayland, with other X11 window managers still to validate.
- [x] Add a Garuda user service for desktop session startup; broader desktop autostart support remains open.
- [x] Add focused controller shortcuts for Previous/Next, Reload and browsing mode.
- [ ] Add desktop notifications, further native actions, and expand global-shortcut coverage across desktops.
- [x] Register desktop-wide Reload, Previous/Next/Random, Browsing Mode, and Pause/Resume shortcuts through the freedesktop GlobalShortcuts portal on supporting desktops; user binding and portal runtime still depend on the desktop.
- [ ] Accessibility, localization and high-DPI behavior.

## Milestone 4 — Robustness and feature parity

- [ ] Compare every feature in the public parity matrix and document platform gaps.
- [x] Add manual wallpaper pause/resume to the controller, keyboard shortcut, desktop actions, and URI bridge.
- [ ] Resource controls: refresh throttling, memory visibility and network status.
- [ ] Crash recovery, process isolation, logging controls and diagnostics export.
- [x] Explicitly set WebKit JavaScript and file-origin policy; restrict navigation and TLS exceptions, reject popups/downloads/permissions, and cover URI and TLS-host policy with unit tests. Browser-level redirect, frame, download, permission, and local-file integration checks remain open.
- [ ] UI and browser engine updates through distribution packages.

## Milestone 5 — Arch distribution quality

- [x] Generate and commit Cargo.lock; use locked builds.
- [x] Generate a checked-in SPDX inventory for the locked Rust dependency graph, including archive checksums and declared license expressions.
- [x] Preserve an Arch CI artifact with installed runtime dependency versions and raw license metadata (run 47162835366 at `87ea7add`).
- [ ] Validate signed-tag release evidence containing the installed package dependency closure; review package license texts and optional WebKit components.
- [x] Add an Arch dependency installer and Garuda Dr460nized deployment guide.
- [x] Add a Git-tracking Arch VCS PKGBUILD, generated `.SRCINFO`, desktop launcher, and a tagged source/package artifact workflow with SHA-256 verification; public GitHub Release and AUR publication remain open.
- [x] Add a manual AUR metadata update workflow scoped to `aur-publish` and require signed, version-matched tags in release workflows; reviewer enforcement is a repository environment setting.
- [ ] Configure release/AUR credentials and validate a signed-tag package build and AUR update.
- [x] CI: formatting, clippy, unit tests, release PKGBUILD metadata, source-release archive check, SBOM check and release build on the current Arch image (GitHub Actions run 47146366783 at `d361e21`).
- [x] Add event-driven and weekly scheduled Arch Linux CI against current distribution packages; the tagged release workflow is defined to build and exercise the Arch package artifact.
- [x] Document release package install, upgrade, removal, service troubleshooting and compositor limitations.
- [x] Keep the checkout deploy launcher usable before installation and quote installed launcher paths with Desktop Entry rules; exercise the contract in CI.
- [ ] Validate package installation/removal through a signed-tag artifact run.
- [ ] Release candidate acceptance on clean Arch Wayland and at least one additional compositor.

## Technical constraints and risks

- Wayland does not provide one universal protocol for placing arbitrary application windows behind desktop icons. Layer-shell is an extension, not a core Wayland feature; compositor support varies.
- GNOME Shell/Mutter does not guarantee layer-shell support by default. Do not claim GNOME compatibility until tested with the needed support.
- WebKitGTK availability and crate bindings can change with Arch rolling releases; package versions must be verified continuously.
- X11 placement and input behavior differ from Wayland and require a separately tested backend.
- Exact parity is constrained where Linux has no equivalent API; track each difference in the parity matrix.
