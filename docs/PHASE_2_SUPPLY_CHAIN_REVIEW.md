# Phase 2: Open-source and supply-chain review

## Findings from the current repository

- Cargo.toml declares five direct Rust dependencies. Cargo.lock captures 103 registry packages for the reviewed revision.
- The declared native runtime stack is GTK 4, WebKitGTK 6.0, and GTK4 Layer Shell. Their upstream projects are open source. WebKitGTK is a collection of components under multiple open-source licenses, so a redistributed bundle needs component notices.
- The Arch PKGBUILD is a VCS package that tracks the moving main branch and sets the source checksum to SKIP. It is not an immutable release recipe.
- CI pins actions/checkout by commit and disables persisted credentials. It uses an Arch latest image and current Arch package repositories, so the OS build environment can change over time.
- The workflow grants contents: read. It currently runs a release build. Unit test and frozen dependency checks are proposed in PR #10.
- This source review did not verify SPDX expressions for all 103 exact crate versions or enumerate all native transitive packages from a target installation. No proprietary dependency has been identified in the declared stack, but the complete transitive license audit is not yet proven.

## Work items

1. Generate an SPDX or CycloneDX SBOM from Cargo.lock and the exact native package set on a supported Arch installation. Include package versions, source, license expression, and direct/transitive status.
2. Check every crate's declared license expression against its published license files. Flag missing, ambiguous, or non-SPDX metadata for manual review.
3. Capture `pacman -Q` for a clean supported system and map installed runtime packages to upstream source and license. Record optional WebKit media/GStreamer plugins separately.
4. Replace VCS packaging with a versioned source archive and verified SHA-256 when a tagged release is available. Keep the development VCS recipe clearly identified as non-reproducible.
5. Pin the CI Arch container to a digest and define how native package versions are controlled or recorded. Preserve read-only token permissions and pinned actions.
6. Add CI checks for locked/frozen dependency resolution, tests, license policy, and vulnerability advisories. Store reports as workflow artifacts.
7. Produce release notices for all bundled components. For system-library packaging, document package-manager responsibility and the exact runtime dependency set.

## Evidence and completion gate

Attach the generated SBOM, license report, native package snapshot, build input record, and CI results to the review. Phase 2 is complete when every shipped component has a known source and license disposition, the build inputs are traceable, and any exceptions have a recorded owner and rationale.

## Status

The review has identified the major dependency sources and packaging reproducibility gaps. The complete SBOM, exact-version license verification, deployed native package snapshot, and immutable release build remain outstanding.
