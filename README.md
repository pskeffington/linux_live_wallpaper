# Linux Live Wallpaper

[![Arch build](https://github.com/pskeffington/linux_live_wallpaper/actions/workflows/arch-build.yml/badge.svg?branch=main)](https://github.com/pskeffington/linux_live_wallpaper/actions/workflows/arch-build.yml)

Linux Live Wallpaper is a Rust desktop application that turns web pages into interactive Linux desktop backgrounds. It provides a persistent display for live aviation maps, local dashboards, status pages, and other web content without requiring a conventional browser window.

Inspired by [Plash](https://github.com/sindresorhus/Plash), the application targets Arch Linux and Arch-derived distributions, including Garuda Dr460nized.

## Engineering status

- **Daily use (reported November 29, 2026):** Local tar1090 aircraft tracking and other websites are running as desktop backgrounds. Timestamped runtime records and continuous uptime measurements are not included in this status update.
- **Build:** [Successful Arch CI run 44292973475](https://github.com/pskeffington/linux_live_wallpaper/actions/runs/44292973475) at revision `ee51045`.
- **Startup:** A per-user systemd service is implemented for graphical login. Some systems may require additional session-specific configuration before automatic startup works reliably.
- **Compatibility:** The GTK 4, WebKitGTK 6 and GTK Layer Shell backend requires Wayland with `zwlr_layer_shell_v1`. X11 and compositors without layer-shell support are not supported.

## Build on Arch Linux

Install dependencies and build directly:


```sh
bash scripts/install-arch-deps.sh
cargo build --release --locked
```

For Garuda Dr460nized, start with the [Garuda setup guide](docs/GARUDA_DR460NIZED.md). It covers dependency installation, Wayland protocol checks, and the KDE user service. To display a local tar1090 instance, replace `FEEDER_HOST` with the reachable hostname or IP address and adjust the port to match the installation:

```sh
cargo run --release -- --url http://FEEDER_HOST:8504/ --monitor 0
```

After confirming foreground rendering, install for the current user and enable startup at graphical login:

```sh
bash scripts/garuda-deploy.sh install --url http://FEEDER_HOST:8504/ --monitor 0
```

If automatic startup fails after reboot or login, inspect the user service and session environment:

```sh
systemctl --user status linux-live-wallpaper.service
journalctl --user -u linux-live-wallpaper.service -b
systemctl --user show-environment
```

Verify that the Wayland session variables are available, the compositor supports layer shell, and the configured web endpoint is reachable. Automatic startup refers to graphical login, not a headless boot service.

## Web sources and controls

Add and inspect persistent sources:

```sh
cargo run -- --add https://example.com
cargo run -- --add https://news.example --add https://status.example
cargo run -- --list
cargo run -- --remove https://news.example
```

Add at least one source before starting from saved sources, or provide temporary sources directly. Repeat `--url` for each source:

```sh
cargo run --release
cargo run --release -- --url https://one.example --url https://two.example --rotate-seconds 300 --reload-seconds 900 --monitor 0
```

A native controller window opens with Previous, Next, Reload, browsing-mode, browser history, and persistent source controls. Add, remove, and reorder sources there; changes are saved to the source list. The controller also saves zoom, opacity, automatic reload interval, custom CSS, custom JavaScript, user-agent, and GDK output connector for each page. While browsing mode is enabled, right-click for Back, Forward, Reload, and Zoom In/Out, pinch with two touch points to magnify, or choose Inspect Page to open WebKit’s inspector; zoom changes save automatically. Use the connector shown by `--list-monitors`; assignments follow the output across source switches, with fallback when it is disconnected. The wallpaper surface is click-through by default; browsing mode enables pointer input and on-demand keyboard focus; Back and Forward navigate the active page’s WebKit history. Pages receive Plash-compatible `is-plash-app` and `plash-is-browsing-mode` classes on the root HTML element. With the controller focused, use Alt+Left/Right to switch sources, Ctrl+R to reload, and Ctrl+B to toggle browsing mode. Closing the controller exits the wallpaper.

Per-run page options include custom CSS and JavaScript, color inversion, surface opacity, page zoom, a custom user-agent, and a host-scoped exception for self-signed TLS certificates:

```sh
cargo run --release -- --url https://dashboard.example --css-file wallpaper.css --js-file wallpaper.js --invert-colors --opacity 0.85 --zoom 1.15 --user-agent 'Mozilla/5.0' --allow-self-signed dashboard.example --transparent-background --deactivate-on-battery
```

Custom JavaScript executes in each loaded page at document start. Only use scripts you trust. Web audio is muted by default. `--allow-self-signed HOST` is opt-in and accepts only unknown-certificate-authority errors for that host; hostname mismatches, expired certificates, and other TLS errors still fail. Standalone image URLs are styled to fill the wallpaper viewport while preserving aspect ratio. Opacity must be between 0.0 and 1.0.

Sources are stored at `$XDG_CONFIG_HOME/linux-live-wallpaper/sources.txt`, or `~/.config/linux-live-wallpaper/sources.txt` when `XDG_CONFIG_HOME` is unset. Per-source zoom, opacity, reload, CSS, JavaScript, user-agent, and output connector settings are stored alongside them in `settings.tsv`; `active-source.txt` remembers the last selected URL when starting from saved sources. Use `--config PATH` to select another file. Only `http://`, `https://`, and `file://` URLs are accepted. Rotation is disabled unless `--rotate-seconds` is greater than zero.

List displays with `cargo run --release -- --list-monitors`, then select one by its zero-based GDK index with `--monitor INDEX`. Monitor ordering can change when displays are reconnected.

Use `[[screenWidth]]` and `[[screenHeight]]` in a URL to substitute the selected monitor’s dimensions. With no `--monitor`, output index `0` is selected. For example:

```sh
cargo run --release -- --url 'https://picsum.photos/[[screenWidth]]/[[screenHeight]]' --monitor 0
```

## Build and install the Arch package

The repository includes a Git-tracking Arch package recipe and a desktop launcher:

```sh
cd packaging/arch
makepkg -si
```

This builds the current `main` branch as `linux-live-wallpaper-git`, installs its native dependencies, and adds a desktop menu entry. Add a saved source before launching it from the menu:

```sh
linux-live-wallpaper --add http://FEEDER_HOST:8504/
```

## Further development

- Improve graphical-login startup reliability across supported desktop environments.
- Validate reboot, session restoration, display reconnection and sleep/wake behavior on additional systems.
- Record dated runtime acceptance evidence for daily-use deployments.

See [ROADMAP.md](ROADMAP.md), [docs/PLASH_PARITY.md](docs/PLASH_PARITY.md), and the [Garuda Dr460nized deployment guide](docs/GARUDA_DR460NIZED.md) for feature scope and platform constraints.

## License

MIT. See [LICENSE](LICENSE).
