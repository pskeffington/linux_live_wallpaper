# Supply chain and dependency inventory

The checked-in [SPDX 2.3 document](../sbom/linux-live-wallpaper.spdx.json) inventories the root Cargo package and every package in `Cargo.lock`. It records locked versions, crate source locations, archive SHA-256 checksums, dependency edges, and each crate's declared license expression. Regeneration with the same `--created` timestamp produces identical output; CI fetches all locked targets and checks deterministic output and lockfile freshness.

The Arch CI workflow preserves a runtime package inventory artifact for its current dependency roots, including the optional Plasma desktop integration and Qt WebEngine backend. It also installs the native wallpaper package into an isolated package root with `kpackagetool6` and verifies that Plasma lists its plugin ID. The tagged Arch release workflow adds `native-runtime-packages.json` to its checksum manifest. After installing the built package, the release workflow records the package's required dependency closure plus the optional Plasma and Qt WebEngine runtime roots with `pactree`, resolving virtual capabilities through installed `Provides` metadata. Each record includes raw `pacman -Qi` license metadata and the paths and SHA-256 hashes of regular files found in that package's `/usr/share/licenses` directory, following package-level shared-license symlinks. These describe packages observed in those build environments; optional WebKit components and package metadata can vary between Arch snapshots. Arch license fields are not SPDX conclusions, and the inventory does not replace legal review of the license texts.

The native Plasma wallpaper plugin optionally uses Arch's `qt6-webengine` package, which is not part of the package's default required dependency closure. CI records it as a separate optional runtime root alongside the required dependencies, including available package license files such as `LICENSE.chromium`. When installed, the app automatically selects the native plugin in Plasma Wayland sessions. Arch's Qt license identifiers and installed license files do not establish legal compliance or prove that the full third-party Chromium notice set is present.

Regenerate the document after changing Cargo dependencies:

```sh
python scripts/generate-cargo-sbom.py
```

The Arch CI job runs the generator in verification mode and fails if the SPDX file no longer matches the lockfile and crate manifests. License expressions come from each locked crate's published Cargo manifest. Version-pinned upstream manifest references are maintained in [`sbom/license-overrides.toml`](../sbom/license-overrides.toml) for platform-specific crates that are not downloaded on Linux.

`licenseDeclared` records upstream metadata; `licenseConcluded` remains `NOASSERTION` because the project has not completed a legal review of every license text. The Cargo SBOM does not inventory optional WebKit/GStreamer components or build tools. The floating `archlinux:latest` CI container and VCS PKGBUILD are also not immutable release inputs. Those remain release-readiness work.
