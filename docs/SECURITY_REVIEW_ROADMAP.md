# Security review roadmap

This roadmap scopes security review for linux-live-wallpaper. Each phase produces reviewable evidence before the next gate. The project renders user-selected web content through WebKitGTK and runs as a Wayland wallpaper.

## Phase 1: Scope and inventory

**Work**
- Record supported distributions, desktop/compositor combinations, installation methods, and runtime behavior.
- Inventory direct and transitive Rust crates from Cargo.lock, native packages from Arch packaging, and optional runtime plugins.
- Identify network access, URL handling, local file access, JavaScript evaluation, persistence, and privilege boundaries.

**Evidence**
- Dependency inventory with versions, source, license expression, maintenance status, and runtime/build classification.
- Data-flow and trust-boundary notes for URL entry, WebKit navigation, injected scripts, and wallpaper source content.

**Gate**
- Every dependency and externally reachable input has an owner and documented purpose.

## Phase 2: Open-source and supply-chain review

**Work**
- Generate a reproducible SPDX or CycloneDX SBOM for Rust and native dependencies.
- Verify license expressions and ship required notices for every distributed component.
- Replace floating source references and checksum skips with immutable releases and verified hashes where feasible.
- Pin CI actions and build images, restrict workflow token permissions, and record build provenance.

**Evidence**
- Versioned SBOM and license report attached to release artifacts.
- Reproducible build instructions and dependency update process.

**Gate**
- No unknown or prohibited license remains without an explicit disposition. Release inputs are traceable to immutable versions.

## Phase 3: Application threat review

**Work**
- Define the attacker model for remote wallpaper pages and locally supplied files.
- Review URL parsing, schemes, redirects, navigation, popup/window creation, downloads, permissions, JavaScript injection, and WebKit process behavior.
- Set explicit policy for allowed origins, local files, TLS errors, cookies, storage, and external protocol handlers.
- Confirm the app runs unprivileged and document filesystem and network access.

**Evidence**
- Threat model and security requirements linked to relevant code paths.
- Tests covering malformed URLs, unsupported schemes, redirects, local-file boundaries, and unwanted browser capabilities.

**Gate**
- Web content cannot obtain broader host access than the documented product behavior requires.

## Phase 4: Automated and manual verification

**Work**
- Run OpenSSF Scorecard and review actionable checks, including branch protection, dangerous workflows, pinned dependencies, token permissions, and code review.
- Run Rust formatting, linting, tests, dependency vulnerability scanning, secret scanning, and static analysis in CI.
- Review native boundary and unsafe usage, error paths, and update behavior manually.
- Test on supported Wayland compositors and verify failure behavior when layer-shell support is unavailable.

**Evidence**
- CI results, findings register with severity and disposition, and manual review notes.

**Gate**
- No unresolved critical or high-severity issue. Accepted exceptions have rationale, owner, and review date.

## Phase 5: Release readiness and maintenance

**Work**
- Publish security contact and vulnerability handling policy.
- Produce release notes, SBOM, notices, source hashes, and build provenance.
- Define supported versions, dependency update cadence, and response targets.
- Re-run the review when WebKit, GTK, URL policy, packaging, or build workflows change materially.

**Evidence**
- Release checklist and documented vulnerability response process.

**Gate**
- A release can be independently rebuilt and its contents and reporting route can be verified.

## Current status

- Initial source and workflow review completed and recorded in `docs/OPENSSF_REVIEW.md`.
- Open-source dependency review drafted in `docs/OPEN_SOURCE_DEPENDENCY_REVIEW.md`.
- CI test and dependency-review changes are proposed in PR #10 and PR #11.
- Full license inventory, threat model, security contact policy, automated scanning, and release provenance remain outstanding.
