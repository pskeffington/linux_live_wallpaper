# Linux Live Wallpaper

[![Arch build](https://github.com/pskeffington/linux_live_wallpaper/actions/workflows/arch-build.yml/badge.svg?branch=feature%2Fplash-aligned-controller)](https://github.com/pskeffington/linux_live_wallpaper/actions/workflows/arch-build.yml?query=branch%3Afeature%2Fplash-aligned-controller)

Linux Live Wallpaper turns a web page into a persistent desktop dashboard. Keep live Tar1090 aircraft tracking, Windy weather maps, local monitoring dashboards, or other web applications behind the desktop without dedicating a browser window to them.

The Rust application provides a GTK controller, a native Plasma WebEngine wallpaper for KDE, a GTK/WebKitGTK Wayland background renderer, and an X11 EWMH desktop backend.

## Desktop experience

- Live web content occupies the wallpaper surface beneath desktop icons, panels, and application windows.
- The KDE login hook starts the saved wallpaper with the graphical session.
- Open the controller from the desktop menu or tray icon. Close the controller to return it to the system tray while the wallpaper continues running. Use the explicit Quit action to exit.
- The controller manages websites, navigation, browsing mode, appearance, refresh intervals, and display assignments.
- Pause, resume, or quit from the controller or supported desktop actions.

## Compatibility and status

Garuda Dr460nized (KDE Plasma Wayland) is the primary deployment target. The native Plasma plugin renders inside the desktop containment when Qt WebEngine is available; the GTK Background-layer renderer provides a fallback. The X11 backend has been exercised through KWin/XWayland.

The [deployment record](docs/DEPLOYMENTS.md) tracks the December 10 desktop status and previous installation evidence. [Arch CI run 47637326409](https://github.com/pskeffington/linux_live_wallpaper/actions/runs/47637326409) passed at implementation revision `958c24c`. The December 10 desktop report covers startup, page loading, icon stacking, opening and closing the application, and return to the menu. Browsing mode remains the current interaction refinement. Desktop acceptance and release qualification are tracked in the [compatibility matrix](docs/COMPOSITOR_COMPATIBILITY.md) and [roadmap](ROADMAP.md).

## Install on Arch or Garuda

When a tagged one-click bundle is available, download `linux-live-wallpaper-oneclick.tar.gz` from
the tagged source workflow artifact, extract it, then run
`./install-oneclick.sh`. Pacman installs the app and its declared Plasma,
WebEngine, GTK, and Wayland runtime
dependencies; setup then prompts for the wallpaper URL and configures login
startup. The package also adds **Deploy Linux Live Wallpaper** to the
application menu for later setup or repair, plus the QA Companion icon.

Install native dependencies and build:

```sh
bash scripts/install-arch-deps.sh
cargo build --release --locked
```

For Garuda, use the deployment helper to save the Tar1090 source, install the binary, and enable it at login:

```sh
bash scripts/garuda-deploy.sh preflight
bash scripts/garuda-deploy.sh install --url http://YOUR_FEEDER_HOST:8504/ --monitor 0
```

The helper installs to `~/.local/bin/linux-live-wallpaper`, adds a compact monochrome wallpaper icon to the Plasma top panel system tray, installs the transparent plugin and the native WebEngine plugin, and configures a systemd user service managed by a KDE/XDG login hook. The hook waits for a live Wayland socket and imports its environment before starting the service. If `WAYLAND_DISPLAY` is missing, it uses the socket only when exactly one exists in the user runtime directory; multiple sockets produce a diagnostic instead of guessing. The unit stops with `graphical-session.target`, restores the previous wallpaper on stop, and restarts after failures. With `qt6-webengine` installed, the controller selects the native wallpaper plugin automatically. Click the tray icon to open the controller in the running app; its tooltip identifies this action, secondary click hides it back to the wallpaper, and its context menu provides **Open Controller** and **Quit Wallpaper**. The installed desktop launcher also opens the existing controller. On uninstall, the helper stops the service and restores its saved wallpaper selection before removing the plugins; it refuses to remove a plugin Plasma still uses. The install also adds **Deploy or Update Linux Live Wallpaper** to the desktop application launcher. It opens a terminal and runs the same install action from this checkout, so you can rebuild and update the installed app by clicking the launcher entry. The entry is removed by the helper's `remove` action.

To put the wallpaper app on a Plasma panel or dock, open the application launcher, search for **Linux Live Wallpaper**, right-click the result, and choose **Add to Panel**. Plasma keeps this pin in the user's panel layout. See the [Plasma panel guide](https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/panel.html).

Maintainers can prepare a tagged source archive, Arch package, checksums, SPDX file and AUR metadata with the [release guide](docs/RELEASING.md). The build workflow verifies the artifacts; a separate manually triggered workflow can update AUR after the GitHub Release is published. Configure required reviewers on its `aur-publish` environment before using it.

To run a foreground controller session:

```sh
bash scripts/garuda-deploy.sh run --monitor 0
```

The helper verifies the tray item is registered with KDE before recording a successful deployment in [the deployment ledger](docs/DEPLOYMENTS.md). Its record includes the built binary's SHA-256 and service state, and omits saved website URLs. The `run` action stops the background service for a foreground controller session. Start it again afterward with `systemctl --user start linux-live-wallpaper.service`. Use `bash scripts/garuda-deploy.sh diagnose` to inspect login variables, autostart registration, and recent service logs after a failed boot start.

The **Linux Live Wallpaper QA Companion** is a separate desktop app for checking the active Plasma session. It collects service, wallpaper-plugin, tray, autostart, and D-Bus diagnostics, then guides visual checks for web rendering, icon/panel stacking, close-to-tray, quit/restore, and login startup. It does not read saved website URLs or page contents. Restart and stop controls are explicit; reports are saved with owner-only permissions under `$XDG_STATE_HOME/linux-live-wallpaper/qa/` (or `~/.local/state/`). Launch it from the application menu or run `linux-live-wallpaper-qa`; see the [QA guide](docs/QA_COMPANION.md).

## Websites and settings

Start with a URL, or manage the saved website list:

```sh
cargo run --release -- --url https://example.com --monitor 0
cargo run -- --add https://example.com
cargo run -- --add https://news.example --add https://status.example
cargo run -- --list
cargo run -- --remove https://news.example
```

The Websites page shows the saved website collection as selectable rows and provides Previous, Next, Random, Reload, Back, Forward, source add/remove/reorder, and browsing mode. Random selects a different website whenever there are alternatives. Keyboard shortcuts include Alt+Left/Right to switch, Alt+R for Random, Ctrl+R to reload, and Ctrl+B to toggle browsing mode. The Settings page saves zoom, opacity, automatic reload interval, color inversion, audio mute, transparent background, custom CSS, custom JavaScript, user agent, and display connector per website. HTTP and HTTPS links clicked on the wallpaper open in the desktop's default browser; turn off **Open external links in default browser** to keep them in the wallpaper view. `--invert-colors` and `--transparent-background` supply defaults for sites without saved settings; audio remains muted by default. The Power section saves a global battery-deactivation preference, with `--deactivate-on-battery` as the first-launch default. The controller stays available while the wallpaper is paused so the preference can be changed. Actual transparency depends on compositor support. The wallpaper is click through by default; browsing mode enables input and keyboard focus. In browsing mode, the context menu provides page navigation, reload, zoom, and WebKit inspector. Pinch adjusts page zoom while keeping the content under the pinch center anchored; touchpad and touchscreen behavior still needs validation on each compositor/device.

The controller can pause and resume the wallpaper while staying open; Ctrl+P toggles pause. Clicking the controller window's top-left close button hides the controller to the tray while the wallpaper keeps running. Use **Quit wallpaper** in the controller or the desktop launcher's **Quit Wallpaper** action to exit. Settings can hide the panel icon while leaving the wallpaper service running; use the desktop launcher action or `gapplication` to show it again. The running app exposes desktop actions through GApplication, so KDE shortcuts and scripts can control it without opening another wallpaper process. The installed desktop file uses the same application ID, allowing `gapplication` and desktop shortcut tools to discover the actions:

In **Settings → Keyboard shortcuts**, choose **Configure global shortcuts…** to assign desktop-wide Reload, Previous, Next, Random, Browsing Mode, and Pause/Resume bindings through the freedesktop GlobalShortcuts portal. Suggested defaults are Ctrl+Alt+R, Ctrl+Alt+Left/Right, Ctrl+Alt+Shift+R, Ctrl+Alt+B, and Ctrl+Alt+P. The desktop portal controls whether those suggested bindings are accepted or changed.

```sh
gapplication action io.github.pskeffington.LinuxLiveWallpaper next
gapplication action io.github.pskeffington.LinuxLiveWallpaper previous
gapplication action io.github.pskeffington.LinuxLiveWallpaper random
gapplication action io.github.pskeffington.LinuxLiveWallpaper reload
gapplication action io.github.pskeffington.LinuxLiveWallpaper toggle-browsing-mode
gapplication action io.github.pskeffington.LinuxLiveWallpaper toggle-pause
gapplication action io.github.pskeffington.LinuxLiveWallpaper show-controller
gapplication action io.github.pskeffington.LinuxLiveWallpaper toggle-tray-icon
gapplication action io.github.pskeffington.LinuxLiveWallpaper configure-global-shortcuts
```

The desktop launcher also exposes these actions in its context menu where supported. In a browser or file manager, use **Open With → Share with Linux Live Wallpaper** to send an HTTP(S) page URL to the running wallpaper app; it is added to the saved website list and selected. The share entry does not become the default handler for ordinary web links. Browser share-menu availability depends on desktop integration.

The desktop entry registers the `linux-live-wallpaper:` URI scheme for automation. Commands are forwarded to the existing app instance:

```sh
xdg-open 'linux-live-wallpaper:next'
xdg-open 'linux-live-wallpaper:reload'
xdg-open 'linux-live-wallpaper:toggle-browsing-mode'
xdg-open 'linux-live-wallpaper:toggle-pause'
xdg-open 'linux-live-wallpaper:add?url=https%3A%2F%2Fexample.com'
xdg-open 'linux-live-wallpaper:set-current-website?url=https%3A%2F%2Fexample.com'
```

The `add` command persists the URL and selects it. `set-current-website` selects a saved URL and does not add unknown URLs. Supported commands are `add`, `set-current-website`, `reload`, `next`, `previous`, `random`, `toggle-browsing-mode`, `toggle-pause`, `show-controller`, and `quit`.

Repeat `--url` to start with multiple websites and optionally rotate between them:

```sh
cargo run --release -- --url https://one.example --url https://two.example --rotate-seconds 300 --monitor 0
```

Other per run options include custom CSS/JavaScript files, color inversion, opacity, page zoom, custom user agent, host scoped self signed TLS exceptions, transparent background, and battery deactivation:

```sh
cargo run --release -- --url https://dashboard.example --css-file wallpaper.css --js-file wallpaper.js --invert-colors --opacity 0.85 --zoom 1.15 --user-agent 'Mozilla/5.0' --allow-self-signed dashboard.example --transparent-background --deactivate-on-battery
```

Only use JavaScript and websites you trust. JavaScript stays enabled for modern dashboards and optional custom scripts. The WebKit view checks every navigation against HTTP, HTTPS, and the active local file source, rejects popups, downloads and permission requests, and disables file-origin access to other local or network resources. A page can navigate only to its currently selected local file source, not arbitrary local paths. The TLS exception accepts only unknown certificate authority errors for the named host; hostname and expiry errors remain rejected. When an exception is enabled, the controller keeps a warning visible with the affected hostnames. Only `http://`, `https://`, and `file://` source URLs are supported. Website state is stored under `$XDG_CONFIG_HOME/linux-live-wallpaper/` (or `~/.config/linux-live-wallpaper/`): `sources.txt`, `settings.tsv`, and the active website resume state. App-managed config files are atomically replaced with owner-only permissions so saved URLs and custom scripts are not readable by other local users.

List connected displays with `cargo run --release -- --list-monitors`; select the zero based GDK index with `--monitor INDEX`. Display ordering can change when monitors are reconnected. Use `[[screenWidth]]` and `[[screenHeight]]` in a URL to substitute the selected display dimensions.

## Arch package

The repository includes an Arch Git package recipe and desktop launcher:

```sh
cd packaging/arch
makepkg -si
linux-live-wallpaper --add http://YOUR_FEEDER_HOST:8504/
```

The [Cargo SBOM and supply-chain notes](docs/SUPPLY_CHAIN.md) list locked Rust dependencies, checksums, declared license expressions, and remaining inventory gaps.

## Documentation

- [Garuda deployment](docs/GARUDA_DR460NIZED.md) — installation, startup, desktop placement, troubleshooting, and removal.
- [Architecture](docs/ARCHITECTURE.md) — desktop backends and component boundaries.
- [QA companion](docs/QA_COMPANION.md) — repeatable graphical-session acceptance checks.
- [Compatibility matrix](docs/COMPOSITOR_COMPATIBILITY.md) — platform-specific evidence.
- [Feature parity](docs/PLASH_PARITY.md) — implemented capabilities and gaps.
- [Roadmap](ROADMAP.md) and [release guide](docs/RELEASING.md) — remaining engineering and distribution gates.

## License

MIT. See [LICENSE](LICENSE).
