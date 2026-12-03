# OpenSSF dependency review

Reviewed revision `e30271f04808890d18304cdf8171981dfc409b4a` against the [OpenSSF Scorecard check definitions](https://github.com/ossf/scorecard/blob/main/docs/checks.md). This is a manual source and workflow review. An automated score and vulnerability scan remain outstanding.

| Area | Evidence and finding |
| --- | --- |
| Cargo | Five direct dependencies in Cargo.toml. Cargo.lock contains 103 registry package entries. A clean build needs a populated cache or registry access. |
| Desktop | Arch packaging requires GTK 4, WebKitGTK 6.0 and GTK4 Layer Shell. WebKit renders the wallpaper and layer shell places it on the Wayland desktop. |
| Install | The Arch helper invokes pacman. The VCS PKGBUILD follows main with checksum SKIP. A reproducible release needs an immutable source archive and verified digest. |
| CI | Checkout is pinned by commit, credentials persistence is disabled and token permissions are read-only. The Arch image tag and pacman repository contents float. |
| Governance | GitHub reports main protected with a required build check. The reviewed tree contains a license and lacks a SECURITY.md reporting policy. |
| Testing | The reviewed workflow builds the release binary. The source contains unit tests. Run cargo test --release --frozen after the locked build to reuse the fetched inputs. |

A disconnected build needs a local Rust crate source and the complete native development environment. An offline wallpaper also needs local page assets. Removing the browser engine and compositor integration requires a replacement renderer and desktop backend.
