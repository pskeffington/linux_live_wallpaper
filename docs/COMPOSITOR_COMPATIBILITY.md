# Desktop and compositor compatibility

Linux Live Wallpaper currently targets Arch Linux and Arch based distributions.
Compatibility is recorded per window system and compositor because a successful
build or protocol advertisement does not prove correct wallpaper stacking,
input, lifecycle, or recovery behavior.

## Compatibility matrix

| Desktop/session | Backend | Evidence | Status |
|---|---|---|---|
| KDE Plasma Wayland on Garuda Dr460nized | Native Plasma WebEngine wallpaper; GTK Layer Shell `Background` layer with transparent Plasma plugin fallback | A single display Tar1090 deployment was observed on 2026-11-18; KWin advertised `zwlr_layer_shell_v1` version 5. A later host snapshot on 2026-12-03 reported Plasma 6.8.3, KWin 6.8.3, GTK 4.24.2, WebKitGTK 2.54.4, and gtk4-layer-shell 1.3.0. | Primary target; basic single-display workflow exercised. December 10 launch, startup-message, page loading, icon stacking, opening/closing, and return-to-menu report recorded in [deployment ledger](DEPLOYMENTS.md); exact runtime revision/backend and QA export outstanding. Browsing mode requires refinement; detailed tray-path checks and prior-wallpaper restoration remain separate release checks. |
| KDE Plasma on X11/XWayland | X11 EWMH desktop window | Desktop type, stacking state, and monitor geometry were checked through KWin/XWayland. | Partial validation; standalone X11 window managers and input behavior remain unverified. |
| Other Wayland compositors advertising `zwlr_layer_shell_v1` | GTK Layer Shell | The deployment preflight detects the protocol. No other compositor has a recorded end-to-end runtime session. | Build may work; runtime compatibility is unverified per compositor. |
| GNOME Shell/Mutter | Wayland or X11 | The project does not establish that the required layer-shell protocol or equivalent desktop integration is available by default. | Unsupported unless a specific compatible extension and configuration are separately tested. |

The Plasma host package versions above are a point-in-time development-host
snapshot, not a minimum-version promise or a claim that every listed desktop
feature passed on those versions. Update this table with package versions,
compositor/session details, and observed behavior whenever new runtime evidence
is collected.

## Automated build environment

The `Arch build` GitHub Actions workflow runs formatting, shell and desktop
metadata checks, contract tests, Rust tests, Clippy, a release build, SBOM
verification, and native runtime dependency inventory generation in the
floating `archlinux:latest` container. This keeps the build aligned with current
Arch packages; it does not pin a reproducible Arch snapshot and it does not run
a graphical compositor. A green workflow therefore establishes build and
headless contract coverage only. It cannot promote a compositor to runtime
supported status.

Release acceptance requires a clean Arch Wayland session on the primary target
and at least one additional compositor, with wallpaper stacking, desktop
interaction, tray behavior, login startup, pause/quit/crash recovery, and
package install/removal recorded separately. See the [roadmap](../ROADMAP.md),
[Garuda deployment guide](GARUDA_DR460NIZED.md), and [Plasma lifecycle decision](decisions/0001-plasma-layer-lifecycle.md).
