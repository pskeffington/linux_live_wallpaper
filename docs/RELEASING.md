# Preparing a source release

The tagged source workflow creates a versioned `.tar.gz` archive and a SHA-256 sidecar, builds and tests that exact archive in the current Arch Linux container, then uploads both files as a GitHub Actions artifact for 90 days. It does not publish a GitHub Release, update the AUR, or create a signature for the source archive.

## Maintainer checklist

1. Merge the release candidate to `main`, ensure the Arch build workflow passes, and set the matching version in `Cargo.toml`.
2. Create and verify an annotated signed tag whose version matches `Cargo.toml`:

   ```sh
   git tag -s -a v0.1.0 -m "Linux Live Wallpaper 0.1.0"
   git verify-tag v0.1.0
   ```

3. Push the tag only after reviewing the tag target and signature. This starts **Tagged source release**; the workflow also rejects lightweight tags and version mismatches.
4. Download the workflow artifact and verify the archive before using it:

   ```sh
   sha256sum -c linux-live-wallpaper-0.1.0.tar.gz.sha256
   ```

5. For an AUR or GitHub Release publication, review the archive, checksum, SPDX inventory, and build result, then follow the repository's maintainer process. Those publication steps remain manual and require release-owner approval.

The current artifact is a source bundle, not a prebuilt binary package. It is checked by compiling and running the Rust tests from the extracted archive on Arch Linux. Native runtime dependencies still come from the distribution. Consult [the supply-chain notes](SUPPLY_CHAIN.md) and [the Garuda guide](GARUDA_DR460NIZED.md) for inventory limits, supported setup, and troubleshooting.
