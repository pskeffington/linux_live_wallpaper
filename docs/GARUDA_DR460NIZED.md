# Garuda Dr460nized deployment

This guide covers Garuda Dr460nized with KDE Plasma on Wayland. The app uses GTK 4 and WebKitGTK 6. Its Wayland backend uses GTK Layer Shell, and KWin must advertise `zwlr_layer_shell_v1`. An X11 EWMH backend is also implemented and has been exercised on KWin through XWayland; that path does not have the Garuda systemd helper's protocol checks and has not been verified on other X11 window managers.

## Verified local deployment — 2026-11-18

- Garuda provided `gtk4`, `libx11`, and the Rust toolchain. The deployment also required `gtk4-layer-shell` and `webkitgtk-6.0`.
- `wayland-info` reported `zwlr_layer_shell_v1` version 5.
- The configured Tar1090 web root returned HTTP 200 and rendered on the desktop. The host address is omitted from this public guide.
- The previous `Bottom` layer overlapped desktop icons. The app now uses the Wayland `Background` layer and includes a transparent Plasma wallpaper plugin; the icon stacking fix needs live Plasma validation.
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

The script installs `base-devel`, `cargo`, `gtk4`, `gtk4-layer-shell`, `libx11`, `wayland-utils`, and `webkitgtk-6.0` through pacman. It does not run a system upgrade or change desktop settings. Preview package installation with `bash scripts/install-arch-deps.sh --dry-run`.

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

The Garuda helper installs a Plasma wallpaper plugin named **Linux Live Wallpaper (transparent desktop)**. In Plasma's desktop settings, select that wallpaper type on each display where the live wallpaper is used. It makes the desktop surface transparent so icons and widgets can render above the app's Wayland `Background` layer. This changes the desktop wallpaper type; choose the previous wallpaper type in the same settings to restore the prior background. Live icon stacking still needs validation on the target Plasma release. Stop a foreground run with Ctrl+C or close its controller window. For a self signed HTTPS dashboard, pass `--allow-self-signed HOST`; hostname mismatches and expired certificates remain errors.

## Start automatically at login

Install the app, save the Tar1090 source, and enable the per user service:

```sh
bash scripts/garuda-deploy.sh install --url http://YOUR_FEEDER_HOST:8504/ --monitor 0
```

The helper builds the release binary, installs it to `~/.local/bin/linux-live-wallpaper`, saves the source, installs the custom app icon and launcher, and writes `~/.config/systemd/user/linux-live-wallpaper.service`. A KDE XDG autostart entry waits for the Wayland socket, imports the live display and bus variables into the user manager, then restarts the service. If the hook lacks `WAYLAND_DISPLAY`, it uses the socket only when exactly one is present in the user runtime directory; it fails with a diagnostic if there are none or several. The unit is not enabled against `default.target`, which could start it before the compositor; `PartOf=graphical-session.target` stops it on logout. The helper uses the same session hook to start and verify it immediately during installation. Use `bash scripts/garuda-deploy.sh diagnose` to inspect autostart registration and recent service logs after a failed login start. The wallpaper runs with a small icon in Plasma's system tray; click it to open the controller. Clicking the controller's top-left close button hides it while leaving the wallpaper active; use **Quit wallpaper** to exit. The installer confirms the app's ID with KDE's StatusNotifierWatcher before recording success in [the deployment ledger](DEPLOYMENTS.md). The ledger records the artifact digest and service result without website URLs; commit it to preserve the record in Git.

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

If the transparent wallpaper plugin is selected, first restore another wallpaper type on every affected desktop. Then remove the user service and installed binary with `bash scripts/garuda-deploy.sh remove`; the helper refuses to remove a plugin still selected by Plasma, and saved website configuration is preserved. For a package install, change the wallpaper type before removing the package with pacman. The helper only changes files in the current user's home and uses systemd user commands.

## Garuda and KDE notes

- The app requires a layer shell capable Wayland compositor; protocol availability alone does not guarantee identical behavior on other compositors.
- WebKitGTK uses the system WebKit engine. GPU rendering and transparency depend on WebKitGTK, graphics drivers, and KWin.
- Monitor connector assignments and GDK indices are subject to hotplug and desktop changes.
- The current Tar1090 deployment uses one selected display. See [Plash parity](PLASH_PARITY.md) and the [roadmap](../ROADMAP.md) for known gaps and planned work.
