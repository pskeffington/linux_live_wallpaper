# Security policy

## Supported versions

Security fixes are made on the latest development branch. For tagged releases,
use the latest published release and upgrade when a newer release is available.
Older releases may not receive backported fixes.

## Reporting a vulnerability

Please do not report exploitable security issues in a public issue. Use GitHub's
**Report a vulnerability** action on the repository's Security page when it is
available. If private vulnerability reporting is not enabled, contact the
maintainer through the GitHub profile and request a private reporting channel
before sending technical details.

Include the affected version or commit, the relevant desktop/backend, steps to
reproduce, and the impact you observed. Do not include real credentials,
private URLs, or other users' data. Reports are reviewed by maintainers; there
is no guaranteed response time or bounty program.

The application embeds WebKitGTK and can load remote content. Custom JavaScript
and CSS run in the context of the selected website. Only configure trusted
sources and scripts. See the [supply-chain notes](docs/SUPPLY_CHAIN.md) for
dependency inventory limits and the [parity matrix](docs/PLASH_PARITY.md) for
platform security boundaries.
