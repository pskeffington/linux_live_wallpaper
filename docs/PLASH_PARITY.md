# Plash feature parity

This project is an independent Linux implementation inspired by Plash. Plash's repository states that its app is no longer open source; this project does not copy its source code or macOS assets. The feature list below is based on Plash's public product page, accessed 2026-11-18: https://sindresorhus.com/plash

## Publicly documented Plash features

| Feature | Linux implementation target | Status |
|---|---|---|
| Remote or local website | WebKitGTK URL/file source | CLI supports http, https and file URLs |
| Screen-size URL placeholders | Substitute selected display dimensions in a URL | `[[screenWidth]]` and `[[screenHeight]]` resolve from selected monitor geometry multiplied by its GDK scale factor (default monitor index 0); fractional-scaling and runtime behavior need verification |
| Self-signed certificates | Host-scoped trust exception | Opt-in `--allow-self-signed HOST` accepts only unknown-CA errors for the named host during this run |
| Browsing mode | Temporarily enable pointer/keyboard input and navigation controls | Native controller toggles pointer input and on-demand keyboard focus, restores the browsing preference for saved-source launches, provides Back/Forward history buttons and a browsing-mode context menu with Back, Forward, Reload, and saved Zoom In/Out actions, and injects `is-plash-app` plus the live `plash-is-browsing-mode` class |
| Page zoom and pinch magnification | Zoom page contents and magnify around the pinch location | Controller and browsing-mode context menu provide persistent page zoom. Two-point pinch scales the page while adjusting scroll position to keep content beneath the gesture centroid anchored, then saves the zoom per source. `--zoom` supplies the default for sources without saved settings; touchpad/touchscreen behavior still needs runtime validation on the target compositor/device |
| Automatic reload interval | Per-source timer, pause while hidden or suspended | Controller saves a per-source interval; `--reload-seconds` supplies the default. Automatic reload pauses while the wallpaper surface is hidden; system suspend naturally stops the timer process. Controller status reports load start, response commit, completion, and failures |
| Multiple websites and switching | Visible source collection with an active website | Persistent CLI and native controller display selectable website rows, add/remove/reorder sources, timed rotation, Previous/Next controls, and a Random action that selects a different source when alternatives exist; saved-source launches resume the last selected URL from `active-source.txt`, while explicit `--url` sessions remain temporary |
| Choose display | Select output and save assignment per source | CLI display listing and launch-time `--monitor INDEX`; controller accepts a connected GDK output connector per source, persists it, and follows assignments across monitor removal/reconnection with fallback |
| Invert colors | Per-website appearance setting | Settings page persists an invert-colors toggle per website; `--invert-colors` supplies the default for sites without a saved setting |
| Custom CSS and JavaScript | Explicit per-source customization fields | Launch-time files supply defaults; controller editors save CSS and JavaScript per source and apply them on page switches |
| Custom user-agent | Per-source HTTP User-Agent override | Launch-time `--user-agent` supplies the default; the controller saves a per-source override and applies it on the next load |
| Opacity | Surface opacity where compositor supports it | Controller saves opacity per source; `--opacity` supplies the default for sources without saved settings |
| Transparent background | Web view transparency where supported | Settings page saves the transparency toggle per website; `--transparent-background` supplies the default for sources without a saved setting. Actual alpha rendering depends on compositor support |
| Deactivate on battery | Power state integration, with manual override | Opt-in `--deactivate-on-battery` polls Linux battery status every 30 seconds and hides the window while discharging |
| Mute audio | Per-website WebKit media policy | Settings page toggles mute per website; audio is muted by default |
| Aspect-fill single image | Image-source mode with crop-to-fill | CSS targets standalone image documents and fills the wallpaper viewport with `object-fit: cover`; not runtime-verified |
| Tray/menu icon and background service | Open and control the running wallpaper from the desktop shell | KDE StatusNotifierItem icon uses the project's custom SVG; primary activation opens the existing controller, secondary activation toggles its visibility. Garuda install verifies registration with the KDE watcher. Other desktop shell indicator protocols remain unimplemented |
| Shortcuts / automation | CLI, desktop actions, and URI scheme | Focused controller shortcuts, GApplication D-Bus actions, and a registered `linux-live-wallpaper:` URI handler forwarding to the existing app instance. Supports adding a URL with an optional saved title, selecting saved websites, previous, next, random, reload, toggling Browsing Mode, and opening the controller; see README examples. Broader shortcut-provider integrations remain unimplemented |
| Share extension | Linux browser share handler or URL import | Not implemented |
| Web inspector (Linux-specific) | WebKit Inspector with JavaScript debugger | `Inspect Page` action in browsing-mode context menu; Arch compile verified, window behavior not runtime-tested |

Plash documents that it shows only one website at a time; multiple simultaneous websites are out of scope. It describes multi-display support as choosing one display, with separate websites per display planned. This project should preserve those semantics by default rather than silently claiming broader parity.

Custom JavaScript is injected into every loaded page in the current run and executes with that page's privileges. Only supply trusted scripts. The Linux desktop cannot provide uniform wallpaper placement, input routing, power events, or tray behavior across all compositors. Each implementation must be marked against a tested compositor/backend matrix. This list tracks targets and known implementation state; it is not evidence of runtime support.
