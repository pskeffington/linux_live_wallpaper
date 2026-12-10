# Garuda Dr460nized deployment

This guide covers Garuda Dr460nized with KDE Plasma on Wayland. The app uses GTK 4 and WebKitGTK 6. Its Wayland backend uses GTK Layer Shell, and KWin must advertise `zwlr_layer_shell_v1`. An X11 EWMH backend is also implemented and has been exercised on KWin through XWayland; that path does not have the Garuda systemd helper's protocol checks and has not been verified on other X11 window managers.

## Deployment history — 2026-11-18

- Garuda provided `gtk4`, `libx11`, and the Rust toolchain. The deployment also required `gtk4-layer-shell` and `webkitgtk-6.0`.
- `wayland-info` reported `zwlr_layer_shell_v1` version 5.
- The configured Tar1090 web root returned HTTP 200 and rendered on the desktop. The host address is omitted from this public guide.
- The previous `Bottom` layer overlapped desktop icons. The app now uses the Wayland `Background` layer and includes a transparent Plasma wallpaper plugin; the Background layer and native Plasma renderer are intended to keep desktop content in front of the web surface.
- `scripts/garuda-deploy.sh install --url http://YOUR_FEEDER_HOST:8504/ --monitor 0` installed the binary and enabled the user service. `systemctl --user is-enabled` returned `enabled`; `systemctl --user is-active` returned `active`.
- The installed service is attached to `graphical-session.target`; the live service was confirmed running in the current Wayland session.
- The release build completed successfully with `CARGO_TARGET_DIR=/tmp/linux-live-wallpaper-target cargo build --release --locked` after the controller update.

These checks establish the single display Tar1090 workflow on this machine. They do not establish behavior across every Garuda update, multi display arrangement, sleep/wake cycle, GPU, or KWin configuration.

## Dependencies and preflight

Run the read only preflight from the repository:

```sh
bash scripts/garuda-deploy.sh preflight
```

If native dependencies are missing, install them with:

```sh
bash scripts/install-arch-deps.sh
```

The script installs the Rust build tools plus the GTK, WebKitGTK, Wayland, Plasma, and Qt WebEngine runtime packages through pacman. It installs only missing packages; it does not run a system upgrade or change desktop settings. Preview the package list with `bash scripts/install-arch-deps.sh --dry-run`. The **Deploy or Update Linux Live Wallpaper** application icon performs this dependency check automatically and prompts for a website URL on first setup.

Confirm that the session is Wayland and exposes layer shell:

```sh
printf 'session=%s\n' "${XDG_SESSION_TYPE:-unset}"
wayland-info | rg zwlr_layer_shell_v1
```

The session must report `wayland`, and `wayland-info` must list `zwlr_layer_shell_v1`. The deployment helper repeats both protocol and native dependency checks before build or run actions.

## Run the Tar1090 dashboard

Build and list connected displays, then run the dashboard:

```sh
cargo build --release --locked
cargo run --release -- --list-monitors
cargo run --release -- --url http://YOUR_FEEDER_HOST:8504/ --monitor 0
```

Use the zero based index reported by `--list-monitors`. The app needs the Tar1090 web root, not its `data/aircraft.json` endpoint. Confirm that the root opens from the same desktop session if loading fails. In the controller, page settings can pin a source to its GDK connector; unplugged assignments fall back to the launch output and resume when the display returns.

The Garuda helper installs a Plasma wallpaper plugin named **Linux Live Wallpaper (transparent desktop)** and a native WebEngine wallpaper plugin. If `qt6-webengine` is installed, the controller selects the native plugin for current desktop containments and suppresses its GTK wallpaper surface. It saves existing wallpaper plugin IDs and restores them on quit or service stop, unless you changed a desktop wallpaper yourself while the app was running. Without the Qt WebEngine QML module, the GTK layer-shell renderer remains active. The native renderer receives controller state through typed Plasma wallpaper configuration. Desktop placement and startup status are tracked in the [deployment record](DEPLOYMENTS.md). The bridge carries the active URL, pause and browsing state, navigation commands, and per-page appearance settings; browser context-menu behavior and full WebKit feature parity remain incomplete. Stop a foreground run with Ctrl+C or choose **Quit wallpaper**. For a self-signed HTTPS dashboard, pass `--allow-self-signed HOST`; hostname mismatches and expired certificates remain errors.

## Start automatically at login

Install the app, save the Tar1090 source, and enable the per user service:

```sh
bash scripts/garuda-deploy.sh install --url http://YOUR_FEEDER_HOST:8504/ --monitor 0
```

The helper builds the release binary, installs it to `~/.local/bin/linux-live-wallpaper`, saves the source, installs the custom app icon and launcher, and writes `~/.config/systemd/user/linux-live-wallpaper.service`. A KDE XDG autostart entry waits for the Wayland socket, imports the live display and bus variables into the user manager, then restarts the service. If the hook lacks `WAYLAND_DISPLAY`, it uses the socket only when exactly one is present in the user runtime directory; it fails with a diagnostic if there are none or several. The unit is not enabled against `default.target`, which could start it before the compositor; `PartOf=graphical-session.target` stops it on logout, while `Before=graphical-session.target` orders wallpaper restoration before that target stops. A KDE Plasma shutdown hook also explicitly stops the service during logout as a fallback and triggers its `ExecStopPost` wallpaper restoration. When the native plugin and `qt6-webengine` are installed, the app selects the native Plasma wallpaper for existing desktop containments and records their previous wallpaper plugin IDs. Normal quit and both service stop paths restore those selections, including service failure stops. The controller falls back to the GTK layer-shell renderer when the native dependencies are unavailable. The [compatibility matrix](COMPOSITOR_COMPATIBILITY.md) tracks login startup and recovery acceptance separately. The helper uses the same session hook to start and verify it immediately during installation. Use `bash scripts/garuda-deploy.sh diagnose` to inspect session startup, configured desktop wallpaper plugins, pending restoration state, native plugin files, the Qt WebEngine QML module, `qdbus6`, session D-Bus access, and recent service logs. The wallpaper runs with a small icon in Plasma's system tray; click it to open the controller. Clicking the controller's top-left close button hides it while leaving the wallpaper active. Reopen it from the tray or installed application menu. Use **Quit wallpaper** to exit; closing the controller and quitting the wallpaper are distinct actions. The installer confirms the app's ID with KDE's StatusNotifierWatcher before recording success in [the deployment ledger](DEPLOYMENTS.md). The ledger records the artifact digest and service result without website URLs; commit it to preserve the record in Git.

## Validate native Plasma wallpaper and icon layering

Run this check from a terminal inside the active Plasma Wayland session, with the user service installed and running. The native backend requires `plasma-workspace`, `qt6-webengine`, and the Qt WebEngine QML module.

```sh
bash scripts/garuda-deploy.sh diagnose
```

Before checking the screen, confirm that the diagnostic reports `Session D-Bus: accessible`, `Plugin package files: complete`, `qdbus6 executable: available`, and `Qt WebEngine QML module: available`. Every desktop containment should list `io.github.pskeffington.linux-live-wallpaper-webengine`, and an active service should have a pending wallpaper restoration record. If any prerequisite is missing or a different plugin is listed, save the diagnostic output and service log before changing the desktop.

With the live page visible, verify on every display that desktop icons, selection rectangles, right-click menus, desktop widgets, and panels remain above it and respond to input. Open the controller from the tray, confirm its close button hides the window without stopping the wallpaper, then choose **Quit wallpaper** from the tray menu. Run `diagnose` again: the prior wallpaper plugin should be restored on every desktop and the restoration record should be gone. Start the service again and verify the native plugin is selected again.

Also test a user wallpaper change while the service is active: select another wallpaper in Plasma settings, stop the service, and confirm that choice remains selected. For multi-display or multi-activity setups, repeat the checks after switching activities and adding or removing a display. Record Plasma, KWin, and Qt versions, tested displays, each result, and any service error in [the deployment ledger](DEPLOYMENTS.md); omit private wallpaper URLs. Export the QA Companion report for these checks and attach it to the matching deployment record.

Check service state and logs:

```sh
bash scripts/garuda-deploy.sh status
systemctl --user is-enabled linux-live-wallpaper.service
systemctl --user is-active linux-live-wallpaper.service
journalctl --user -u linux-live-wallpaper.service
```

To open a foreground controller session from a terminal, use `bash scripts/garuda-deploy.sh run --monitor 0`. This stops the background service before launching the foreground controller. Restart the background service when finished:

```sh
systemctl --user start linux-live-wallpaper.service
```

Remove the user service and installed binary with `bash scripts/garuda-deploy.sh remove`; the helper stops the service, restores the wallpaper selections it saved, and refuses to remove a plugin Plasma still uses. For a package install, first run `linux-live-wallpaper-setup --remove-session` from the current KDE Wayland session. It stops the service, checks that wallpaper restoration completed, and removes the login hook while preserving saved settings. Then remove the package with `sudo pacman -Rns linux-live-wallpaper`. The helper only changes files in the current user's home and uses systemd user commands.

## Garuda and KDE notes

- The app requires a layer shell capable Wayland compositor; protocol availability alone does not guarantee identical behavior on other compositors.
- WebKitGTK uses the system WebKit engine. GPU rendering and transparency depend on WebKitGTK, graphics drivers, and KWin.
- Monitor connector assignments and GDK indices are subject to hotplug and desktop changes.
- The current Tar1090 deployment uses one selected display. See [Plash parity](PLASH_PARITY.md) and the [roadmap](../ROADMAP.md) for known gaps and planned work.
