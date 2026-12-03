# Phase 1: Scope and inventory

Reviewed `main` source at the time of this pass. This is an initial inventory, not a penetration test.

## Product and privilege boundary

The application is a Rust GTK 4 desktop program using WebKitGTK 6 and GTK4 Layer Shell to display user-selected pages as Wayland wallpapers. The Arch package declares GTK4, WebKitGTK 6.0, and GTK4 Layer Shell runtime packages. The program is intended to run as the logged-in desktop user. The deployment script can install a user binary and systemd user service.

## Inputs and trust boundaries

- Command-line URLs and saved source-list entries select content rendered by WebKit.
- The accepted URL schemes are HTTP, HTTPS, and file. HTTP permits unencrypted remote content.
- A user may provide CSS and JavaScript files. JavaScript is injected at document start, giving that file code execution in each loaded page context.
- The application enables an explicit per-host option to trust self-signed TLS certificates. The normal TLS policy is fail.
- Web page content and its subresources are untrusted. They execute in the WebKit process and communicate with native desktop libraries.
- Configuration and active-source state are read from user configuration paths. The app reads user-selected CSS/JS files.
- A custom User-Agent is configurable. Display selection is based on compositor-provided monitor information.

## Dependency sources

- Rust dependencies and versions are recorded in Cargo.toml and Cargo.lock. The lockfile contains 103 registry packages in this reviewed revision.
- Native dependency names are declared by packaging/arch/PKGBUILD.
- CI checks out source at a pinned action commit, then builds in a floating Arch Linux latest container and installs current packages.
- The Arch VCS package follows the main branch and skips source checksumming.

## Initial security questions for Phase 3

1. Should HTTP and file URLs remain supported, and should file URLs be restricted to a configured directory?
2. Should navigation be limited to the configured origin, with deliberate handling for redirects and subresources?
3. Which WebKit capabilities are enabled by default, including JavaScript, local storage, cookies, downloads, popups, and external protocols?
4. Does the self-signed certificate exception match exact hostnames safely across ports, subdomains, and redirects?
5. Can a remote page navigate to local files or invoke external handlers?

## Phase 1 disposition

The primary trust boundary is remote or local web content rendered by WebKit. URL parsing alone does not define a navigation policy. User-provided JavaScript is an intentional high-trust input. Record these as Phase 3 review targets before making policy changes.

The inventory does not establish the complete transitive native package tree or optional WebKit media plugins on a deployed machine. Those require a target-system package snapshot in Phase 2.
