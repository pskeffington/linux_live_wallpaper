# Phase 3: WebKit threat review

## Review scope

Reviewed `src/main.rs` on main. This is a static source review of the WebKit setup and URL handling. No runtime exploit testing was performed.

## Findings

### High priority: WebKit defaults are implicit

The app constructs a WebKit WebView and loads user-selected HTTP, HTTPS, or file URLs. The source does not explicitly set several security-sensitive WebKit settings, including JavaScript, file access from file URLs, or universal file URL access. Defaults therefore depend on the linked WebKit version and must be made explicit and tested.

**Action:** Explicitly configure and document required browser features. Add regression tests for file-origin access and remote-to-local navigation. Avoid enabling universal file access unless a demonstrated feature requires it.

### High priority: unrestricted navigation policy is not evident

The reviewed source loads accepted URLs using `load_uri`, but no WebKit navigation policy callback is present in this revision. A page can initiate navigation after initial URL validation. Initial scheme validation does not constrain redirects, frames, subresources, or later navigation.

**Action:** Implement a navigation and new-window policy. Define allowed schemes and handling for top-level navigation, redirects, frames, downloads, and external protocol handlers. Test HTTP-to-file and custom-scheme attempts.

### High priority: self-signed TLS exceptions

The default TLS policy is fail. An opt-in callback allows a certificate for an explicitly listed host when the error is UNKNOWN_CA. The user can configure hostnames through CLI. Review canonicalization, internationalized names, trailing dots, ports, redirects, and scope of trust granted by WebKit's host exception.

**Action:** Add focused unit and integration tests. Require exact canonical hostname matching and make the UI clearly show that trust exception. Do not use this option for ordinary browsing.

### Medium priority: user-supplied JavaScript executes in page context

The app supports custom JavaScript injected at document start. This is intentional functionality and grants that local script the page's origin privileges.

**Action:** Keep scripts opt-in per source, disclose the execution context, protect local script files with normal user ownership, and test that source changes cannot silently inherit another source's script.

### Medium priority: HTTP and file sources

HTTP permits network tampering. File URLs expose local HTML content to the web engine, with file origin permissions dependent on WebKit policy.

**Action:** Consider requiring HTTPS for remote sources and restricting local sources to an explicit user-selected directory. If these behaviors are retained, document the risk and implement narrow WebKit file-origin settings.

### Review gap: permissions and browser capabilities

The source does not show explicit handlers for permission requests, downloads, or new windows. Confirm default behavior against the supported WebKitGTK version and add explicit deny or user-consent policy.

## Phase 3 gate

Before closing this phase, document the required browser feature set and implement tests for navigation schemes, redirects, file-origin access, custom scripts, TLS host matching, permissions, downloads, and new windows. Re-review the resulting code and test output.
