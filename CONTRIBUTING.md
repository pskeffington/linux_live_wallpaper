# Contributing

Linux Live Wallpaper is developed against current Arch Linux packages. Changes
to compositor behavior should include the desktop, compositor, session type,
and relevant package versions used for verification. Do not describe a
compositor or desktop as supported based only on compiling the project.

## Development setup

For a native build, install the dependencies listed in
[`scripts/install-arch-deps.sh`](scripts/install-arch-deps.sh). To run the
complete Arch CI check set in an isolated container, build and run the checked
in CI image (Docker or a compatible Docker CLI runtime):

```sh
docker build -f Dockerfile.arch-ci -t linux-live-wallpaper-arch-ci .
docker run --rm -v "$PWD:/src" -w /src linux-live-wallpaper-arch-ci \
  bash tests/arch-ci.sh
```

The container covers compilation and packaging checks; visual behavior still
requires a real Plasma session. For a native build, use the locked dependency
graph:

```sh
cargo fetch --locked
cargo build --release --locked
```

Run the same checks used by Arch CI before opening a pull request:

```sh
bash tests/arch-ci.sh
```

Desktop integration checks also include:

```sh
desktop-file-validate data/*.desktop
xmllint --noout data/icons/hicolor/scalable/apps/io.github.pskeffington.LinuxLiveWallpaper.svg
```

Run GUI checks in a real target desktop session; a successful build does not
verify layer ordering, tray behavior, or login startup. For Plasma lifecycle
changes, use the [KWin probe procedure](docs/decisions/0001-plasma-layer-lifecycle.md#read-only-kwin-probe)
and leave live behavior marked unverified until that session check is complete.
See the [Garuda deployment guide](docs/GARUDA_DR460NIZED.md) and
[parity matrix](docs/PLASH_PARITY.md) when reporting desktop-specific results.

## Pull requests

- Explain the user-visible change and any impact on configuration, startup, or
  package behavior.
- Add or update tests for changed behavior and update the roadmap or operator
  documentation when support claims change.
- Include exact commands and results for checks you ran. Mark unavailable
  compositor checks as unverified.
- Do not include saved website URLs, private credentials, personal logs, or
  generated build artifacts.

Changes to a public release, AUR package, or production deployment require
maintainer review and the project's release process.
