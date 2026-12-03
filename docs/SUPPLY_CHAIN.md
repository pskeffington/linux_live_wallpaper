# Supply chain and dependency inventory

The checked-in [SPDX 2.3 document](../sbom/linux-live-wallpaper.spdx.json) inventories the root Cargo package and every package in `Cargo.lock`. It records locked versions, crate source locations, archive SHA-256 checksums, dependency edges, and each crate's declared license expression. Regeneration with the same `--created` timestamp produces identical output; CI fetches all locked targets and checks deterministic output and lockfile freshness.

The Arch CI workflow preserves a runtime package inventory artifact for its current dependency roots. The tagged Arch release workflow also adds `native-runtime-packages.json` to its checksum manifest. After installing the built package, the release workflow records its installed version and required dependency closure with `pactree`, resolving virtual capabilities through installed `Provides` metadata. Each record includes raw `pacman -Qi` license metadata. These describe packages observed in those build environments; optional WebKit components and package metadata can vary between Arch snapshots. Arch license fields are not SPDX conclusions, and the inventory does not replace review of the actual license texts.

Regenerate the document after changing Cargo dependencies:

```sh
python scripts/generate-cargo-sbom.py
```

The Arch CI job runs the generator in verification mode and fails if the SPDX file no longer matches the lockfile and crate manifests. License expressions come from each locked crate's published Cargo manifest. Version-pinned upstream manifest references are maintained in [`sbom/license-overrides.toml`](../sbom/license-overrides.toml) for platform-specific crates that are not downloaded on Linux.

`licenseDeclared` records upstream metadata; `licenseConcluded` remains `NOASSERTION` because the project has not completed a legal review of every license text. The Cargo SBOM does not inventory optional WebKit/GStreamer components or build tools. The floating `archlinux:latest` CI container and VCS PKGBUILD are also not immutable release inputs. Those remain release-readiness work.
