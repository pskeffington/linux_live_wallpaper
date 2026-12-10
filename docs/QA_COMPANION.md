# QA companion

The Linux Live Wallpaper QA Companion is a separate GTK application for
investigating desktop integration in the user's live graphical session. It is
available as `linux-live-wallpaper-qa` from the application menu or a
terminal. Run `linux-live-wallpaper-qa --diagnose` for a read-only, text-only
diagnostic pass that does not open a window; this is useful when Plasma cannot
draw the desktop normally.

## Run a QA pass

1. Open **Linux Live Wallpaper QA Companion** from the application menu.
2. Choose **Run read-only diagnostics**. The companion checks the Plasma
   session, each desktop's wallpaper plugin, installed native plugin files,
   Qt WebEngine QML, the user service and its session-target ordering, login
   autostart, tray registration, Plasma scripting access, pending wallpaper
   restoration, and whether a previous logout recorded a restore failure.
   It reports the controller's saved pause state, including when a black pause
   overlay is requested. If that pause is unintended, the report provides a
   GApplication command to resume without opening the controller.
   It also compares the installed QML runtime marker with Plasma's journal
   entries since that QML file was updated, so an old in-memory plugin can be
   distinguished from the package currently on disk. The marker check reports
   only a match/stale/missing status; it does not export journal lines.
3. If the service is stopped, choose **Restart wallpaper service** and rerun
   diagnostics. This action changes the active wallpaper state.
4. To test failure recovery, choose **Test crash recovery…** and confirm. The
   companion sends SIGKILL only to the wallpaper service's main process, then
   waits up to 15 seconds for systemd to restart it. Confirm that the page
   renders again and mark the crash recovery check only after observing it.
5. Confirm that the configured web page renders, desktop icons and panels are
   visible and respond above it, and right-click menus remain usable. Mark each
   visual check only after observing it.
   Record the startup message during a fresh login. Test browsing mode both enabled and disabled: page input when enabled, desktop icon and menu access when disabled, and repeated transitions without losing expected focus or stacking. Record the active backend and specific failure behavior.
6. Pause the wallpaper and confirm it shows a black frame while desktop icons,
   panels, and menus stay visible and usable. Resume it and confirm the web page
   returns without leaving a white or black screen. Repeat once and record each
   result in the QA report; a successful resume must be observed on screen.
7. Open the controller from the menu and the tray. Close the controller and
   confirm it returns to the tray while the live page continues to render and
   the wallpaper service remains active. Reopen it from the tray, then use its
   **Quit wallpaper** action. Confirm the previous desktop wallpaper is restored
   and the service stops. Record each result separately.
8. After a fresh Plasma login, confirm the wallpaper starts automatically.
9. Add notes about failures, then choose **Export QA report**.

Reports are written under `$XDG_STATE_HOME/linux-live-wallpaper/qa/` or
`~/.local/state/linux-live-wallpaper/qa/`. Automated diagnostics do not read
saved website settings, page content, or screenshots. They inspect warning-level
Plasma logs in memory and export only aggregate QML, plugin, and WebEngine
warning counts; raw log lines are never shown or saved. The report contains
session and service state, plugin IDs, registered tray item names, warning
counts, manual checkmarks, and tester notes. Avoid adding private URLs or
credentials to notes.

The native wallpaper plugin is expected to keep Plasma's icons, panels, and
menus in front because Plasma owns the wallpaper surface. While the native
page is waiting for settings or loading, it displays a short status message. If
WebEngine reports a page-load failure, it displays a failure message; use the
diagnostic output to separate session-bus, WebEngine, service, and plugin
loading problems. A black or empty background without either message can mean
the Plasma plugin itself failed before its QML page started. A screenshot is
useful for visual QA but is not captured or included automatically, since it
may contain private desktop content.

## Recover a blank or stale native wallpaper

Upgrading the per-user Plasma wallpaper package updates files on disk but does
not guarantee that an already-running Plasma desktop reloads its QML. If the
wallpaper stays white or logs errors from an older QML line after an upgrade,
open **Configure Desktop and Wallpaper**, select a built-in image wallpaper,
apply it, then select **Linux Live Wallpaper** again. This reloads the plugin
without restarting the Plasma shell. Run the QA diagnostics again. A
`matches installed QML` runtime marker means Plasma loaded the installed
renderer since its last update; `stale revision` or `not observed` means the
live wallpaper component still needs refreshing. If the marker is current
and the page is still white, inspect the fresh WebEngine errors and the
reported pause state. Verify that the configured page renders and desktop
icons, panels, and menus are visible and interactive above it. Do not count a
successful package install as proof that the live wallpaper reloaded or
rendered.
