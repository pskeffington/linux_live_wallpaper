# Preparing a source release

The tagged source workflow requires an annotated GPG-signed version tag. It creates a versioned source archive and SHA-256 checksum, renders the stable Arch `PKGBUILD` and `.SRCINFO`, then runs the shared `tests/arch-ci.sh` checks and builds the package from that exact archive in an Arch container. The container verifies the archive checksum and tests package install/removal. The workflow uploads the source archive, checksum, package, package metadata, SPDX file, and native runtime package inventory as a GitHub Actions artifact for 90 days. Its `package/SHA256SUMS` manifest covers the package, SPDX file, runtime inventory, `PKGBUILD`, and `.SRCINFO`. It does not publish a GitHub Release, update the AUR, or sign the source archive or binary package.

## Maintainer checklist

1. Configure the repository variable `RELEASE_SIGNING_PUBLIC_KEY` with the ASCII-armored public key that release maintainers use to sign tags. The private key stays with the maintainer and is never stored in GitHub.
2. Merge the release candidate to `main`, ensure the Arch build workflow passes, and set the matching version in `Cargo.toml`.
3. Create and verify an annotated signed tag whose version matches `Cargo.toml`:

   ```sh
   git tag -s -a v0.1.0 -m "Linux Live Wallpaper 0.1.0"
   git verify-tag v0.1.0
   ```

4. Push the tag only after reviewing the tag target and signature. This starts **Tagged source release**; the workflow imports the configured public key and verifies the signature, and rejects lightweight tags and version mismatches.
5. Download and extract the workflow artifact, then verify the source archive and package evidence checksums:

   ```sh
   sha256sum -c linux-live-wallpaper-0.1.0.tar.gz.sha256
   sha256sum -c linux-live-wallpaper-oneclick.tar.gz.sha256
   (cd package && sha256sum -c SHA256SUMS)
   ```

6. After review and release-owner approval, publish a GitHub Release with the source archive and its checksum at the URL recorded in the generated `PKGBUILD`.
7. Configure the GitHub `aur-publish` environment with required reviewers, add an AUR-account SSH key as the environment secret `AUR_SSH_PRIVATE_KEY`, and add a verified `aur.archlinux.org` known-hosts entry as the repository variable `AUR_KNOWN_HOSTS`. Verify the host key against Arch's published information; do not trust an unverified `ssh-keyscan` result. The publish workflow uses SSH to clone the package base, so its first approved push can initialize the empty AUR repository and later runs update it. See the [AUR submission guidance](https://wiki.archlinux.org/title/AUR_submission_guidelines#Creating_package_repositories) for the new-package flow.
8. Run **Publish stable package to AUR** manually with the published tag. The workflow rechecks the signed tag and source checksum, regenerates `.SRCINFO`, and pushes only the two package metadata files after the environment approval. It does not run automatically on tag creation.

After publication, install the package with `makepkg -si` from the AUR checkout or open `install-oneclick.sh` from the one-click bundle. Pacman installs the package and declared runtime dependencies, then setup prompts for the wallpaper URL and configures KDE session startup. The installed **Deploy Linux Live Wallpaper** application-menu icon runs setup again for repair. Upgrade from AUR with the system's normal AUR helper update command, or install the new package artifact with `pacman -U`. Before removing it, run `linux-live-wallpaper-setup --remove-session` from the active KDE Wayland session. This stops the service, confirms the previous wallpaper was restored, and removes the session startup files while preserving saved wallpaper settings. Then remove the package with `sudo pacman -Rns linux-live-wallpaper`. See [the Garuda guide](GARUDA_DR460NIZED.md) for service diagnostics, supported compositor requirements, and troubleshooting; other compositors remain unverified. See [supply-chain notes](SUPPLY_CHAIN.md) for inventory limits.
